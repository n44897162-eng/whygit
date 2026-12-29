'use strict';

const vscode = require('vscode');
const { execFile } = require('child_process');
const path = require('path');
const os = require('os');

const BLAME_CACHE_TTL_MS = 15000;
const SAVE_CHECK_DEBOUNCE_MS = 300;
const MAX_HOVER_INTENTS = 5;

let diagnostics;
let outputChannel;
let blamePanel;
let graphPanel;
let saveCheckTimer;
let checkGeneration = 0;
let lastHoverErrorAt = 0;
const blameCache = new Map();

function activate(context) {
  outputChannel = vscode.window.createOutputChannel('whygit');
  diagnostics = vscode.languages.createDiagnosticCollection('whygit');
  context.subscriptions.push(outputChannel, diagnostics);

  context.subscriptions.push(
    vscode.commands.registerCommand('whygit.checkWorkspace', runCheckCommand),
    vscode.commands.registerCommand('whygit.blameFile', showBlameForActiveFile),
    vscode.commands.registerCommand('whygit.openGraph', openIntentGraph),
    vscode.commands.registerCommand('whygit.status', showStatus),
    vscode.languages.registerHoverProvider({ scheme: 'file' }, { provideHover }),
    vscode.workspace.onDidSaveTextDocument(handleDocumentSaved),
    vscode.workspace.onDidChangeConfiguration(handleConfigurationChanged)
  );
}

function deactivate() {
  if (saveCheckTimer) {
    clearTimeout(saveCheckTimer);
    saveCheckTimer = undefined;
  }
  blameCache.clear();
  if (blamePanel) {
    blamePanel.dispose();
    blamePanel = undefined;
  }
  if (graphPanel) {
    graphPanel.dispose();
    graphPanel = undefined;
  }
  if (diagnostics) {
    diagnostics.clear();
    diagnostics = undefined;
  }
  outputChannel = undefined;
}

function getBinaryPath() {
  const configured = vscode.workspace.getConfiguration('whygit').get('binaryPath', 'whygit');
  const value = typeof configured === 'string' ? configured.trim() : '';
  return value || 'whygit';
}

function getWorkspaceFolders() {
  return vscode.workspace.workspaceFolders || [];
}

function getRootForUri(uri) {
  const folder = vscode.workspace.getWorkspaceFolder(uri);
  return folder ? folder.uri.fsPath : undefined;
}

function toRepoRelativePath(root, filePath) {
  const rel = path.relative(root, filePath);
  if (!rel || rel === '..' || rel.startsWith(`..${path.sep}`) || path.isAbsolute(rel)) {
    return '';
  }
  return rel.split(path.sep).join('/');
}

function stripBom(text) {
  return String(text == null ? '' : text).replace(/^\uFEFF/, '');
}

function runWhygit(binaryPath, args, options = {}) {
  const acceptCodes = Array.isArray(options.acceptCodes) ? options.acceptCodes : [0];
  const timeout = typeof options.timeout === 'number' ? options.timeout : 30000;
  const execOptions = {
    cwd: options.cwd,
    timeout,
    maxBuffer: 32 * 1024 * 1024,
    windowsHide: true,
  };
  return new Promise((resolve, reject) => {
    execFile(binaryPath, args, execOptions, (error, stdout, stderr) => {
      const out = stdout == null ? '' : String(stdout);
      const err = stderr == null ? '' : String(stderr);
      if (!error) {
        resolve({ code: 0, stdout: out, stderr: err });
        return;
      }
      const exitCode = typeof error.code === 'number' ? error.code : null;
      if (exitCode !== null && acceptCodes.includes(exitCode)) {
        resolve({ code: exitCode, stdout: out, stderr: err });
        return;
      }
      const failure = new Error(buildProcessErrorMessage(binaryPath, args, error, err, out));
      failure.code = error.code;
      failure.stdout = out;
      failure.stderr = err;
      failure.killed = Boolean(error.killed);
      reject(failure);
    });
  });
}

function buildProcessErrorMessage(binaryPath, args, error, stderr, stdout) {
  if (error && error.code === 'ENOENT') {
    return `whygit executable not found ("${binaryPath}"). Install whygit or set "whygit.binaryPath" to the executable.`;
  }
  if (error && error.killed) {
    return `whygit ${args[0] || 'command'} timed out before completing.`;
  }
  const detail = (stderr || '').trim() || (stdout || '').trim() || (error && error.message ? error.message : 'unknown error');
  const code = error && error.code != null ? ` (exit code ${error.code})` : '';
  return `whygit ${args[0] || 'command'} failed${code}: ${detail}`;
}

function formatError(error) {
  if (!error) return 'unknown error';
  if (typeof error.message === 'string' && error.message.trim()) return error.message.trim();
  return String(error);
}

function parseCheckReport(stdout) {
  const text = stripBom(stdout).trim();
  if (!text) throw new Error('whygit check returned no JSON output.');
  let report;
  try {
    report = JSON.parse(text);
  } catch (error) {
    throw new Error(`whygit check returned invalid JSON: ${error.message}`);
  }
  if (!report || typeof report !== 'object' || Array.isArray(report)) {
    throw new Error('whygit check returned an unexpected JSON payload.');
  }
  return report;
}

function toSeverity(value) {
  switch (String(value || '').toLowerCase()) {
    case 'error':
    case 'critical':
    case 'fatal':
      return vscode.DiagnosticSeverity.Error;
    case 'warning':
    case 'warn':
      return vscode.DiagnosticSeverity.Warning;
    case 'info':
    case 'information':
      return vscode.DiagnosticSeverity.Information;
    case 'hint':
    case 'note':
      return vscode.DiagnosticSeverity.Hint;
    default:
      return vscode.DiagnosticSeverity.Warning;
  }
}

function rangeFromIndex(text, index, length) {
  const before = text.slice(0, index);
  const line = before.split(/\r\n|\r|\n/).length - 1;
  const lineStart = Math.max(before.lastIndexOf('\n'), before.lastIndexOf('\r')) + 1;
  const character = index - lineStart;
  return new vscode.Range(line, character, line, character + Math.max(0, length));
}

async function locateSymbolRange(uri, symbol) {
  const start = new vscode.Range(0, 0, 0, 0);
  if (typeof symbol !== 'string' || !symbol.trim()) return start;
  const needle = symbol.trim();
  const openDocument = vscode.workspace.textDocuments.find((doc) => doc.uri.toString() === uri.toString());
  let text;
  if (openDocument) {
    text = openDocument.getText();
  } else {
    try {
      const bytes = await vscode.workspace.fs.readFile(uri);
      text = Buffer.from(bytes).toString('utf8');
    } catch (error) {
      return start;
    }
  }
  const index = text.indexOf(needle);
  if (index < 0) return start;
  return rangeFromIndex(text, index, needle.length);
}

function buildDiagnostic(finding, range) {
  const intentId = String(finding.intent_id || 'INT-?');
  const intentTitle = String(finding.intent_title || '');
  const invariantId = String(finding.invariant_id || '');
  const lines = [String(finding.message || 'whygit invariant violation')];
  const context = [intentId, intentTitle, invariantId].filter(Boolean).join(' · ');
  if (context) lines.push(context);
  if (finding.why) lines.push(`Why: ${finding.why}`);
  const diagnostic = new vscode.Diagnostic(range, lines.join('\n'), toSeverity(finding.severity));
  diagnostic.source = 'whygit';
  if (invariantId) diagnostic.code = invariantId;
  return diagnostic;
}

async function checkWorkspace(options = {}) {
  const silent = Boolean(options.silent);
  const folders = getWorkspaceFolders();
  if (folders.length === 0) {
    if (!silent) vscode.window.showWarningMessage('whygit: open a folder containing a whygit repository first.');
    return undefined;
  }
  const generation = ++checkGeneration;
  const binaryPath = getBinaryPath();
  const byFile = new Map();
  const errors = [];
  let succeeded = 0;
  let totalFindings = 0;
  let totalIntents = 0;
  let totalInvariants = 0;

  for (const folder of folders) {
    const root = folder.uri.fsPath;
    try {
      const { stdout } = await runWhygit(binaryPath, ['check', '--json', '--repo', root], {
        cwd: root,
        acceptCodes: [0, 1],
        timeout: 60000,
      });
      const report = parseCheckReport(stdout);
      succeeded += 1;
      totalIntents += Number(report.checked_intents) || 0;
      totalInvariants += Number(report.checked_invariants) || 0;
      const findings = Array.isArray(report.findings) ? report.findings : [];
      totalFindings += findings.length;
      const resolved = await Promise.all(findings.map(async (finding) => {
        if (!finding || typeof finding !== 'object') return undefined;
        const file = typeof finding.file === 'string' ? finding.file.trim() : '';
        if (!file) return undefined;
        const absolute = path.isAbsolute(file) ? file : path.resolve(root, file);
        const uri = vscode.Uri.file(absolute);
        const range = await locateSymbolRange(uri, finding.symbol);
        return { uri, diagnostic: buildDiagnostic(finding, range) };
      }));
      for (const item of resolved) {
        if (!item) continue;
        const key = item.uri.toString();
        if (!byFile.has(key)) byFile.set(key, { uri: item.uri, list: [] });
        byFile.get(key).list.push(item.diagnostic);
      }
    } catch (error) {
      errors.push({ root, error });
    }
  }

  if (generation !== checkGeneration) return undefined;
  if (!diagnostics || !outputChannel) return undefined;

  if (succeeded > 0) {
    diagnostics.clear();
    for (const entry of byFile.values()) diagnostics.set(entry.uri, entry.list);
    blameCache.clear();
  }

  for (const failure of errors) {
    outputChannel.appendLine(`[check] ${failure.root}: ${formatError(failure.error)}`);
  }
  if (errors.length > 0 && !silent) {
    vscode.window.showErrorMessage(`whygit: ${formatError(errors[0].error)}`);
  }
  if (succeeded === 0 && errors.length > 0 && silent) {
    vscode.window.setStatusBarMessage('$(error) whygit: check failed', 4000);
  }

  if (succeeded > 0) {
    if (silent) {
      const icon = totalFindings > 0 ? '$(warning)' : '$(check)';
      const label = totalFindings > 0
        ? `${totalFindings} finding${totalFindings === 1 ? '' : 's'}`
        : 'no intent drift';
      vscode.window.setStatusBarMessage(`${icon} whygit: ${label}`, 4000);
    } else if (totalFindings === 0) {
      vscode.window.showInformationMessage(
        `whygit: no intent drift detected (${totalIntents} intent${totalIntents === 1 ? '' : 's'}, ${totalInvariants} invariant${totalInvariants === 1 ? '' : 's'} checked).`
      );
    } else {
      vscode.window.showWarningMessage(
        `whygit: ${totalFindings} finding${totalFindings === 1 ? '' : 's'} across ${totalIntents} intent${totalIntents === 1 ? '' : 's'} and ${totalInvariants} invariant${totalInvariants === 1 ? '' : 's'}. See the Problems panel for details.`
      );
    }
  }

  return { findings: totalFindings, intents: totalIntents, invariants: totalInvariants, errors: errors.length };
}

async function runCheckCommand() {
  if (getWorkspaceFolders().length === 0) {
    vscode.window.showWarningMessage('whygit: open a folder containing a whygit repository first.');
    return;
  }
  try {
    await vscode.window.withProgress(
      { location: vscode.ProgressLocation.Window, title: 'whygit: checking intents…' },
      () => checkWorkspace({ silent: false })
    );
  } catch (error) {
    const message = formatError(error);
    if (outputChannel) outputChannel.appendLine(`[check] ${message}`);
    vscode.window.showErrorMessage(`whygit: ${message}`);
  }
}

function handleDocumentSaved(document) {
  if (!document || !document.uri || document.uri.scheme !== 'file') return;
  invalidateBlameForUri(document.uri);
  const config = vscode.workspace.getConfiguration('whygit');
  if (!config.get('checkOnSave', true)) return;
  if (!getRootForUri(document.uri)) return;
  scheduleSilentCheck();
}

function handleConfigurationChanged(event) {
  if (!event.affectsConfiguration('whygit')) return;
  blameCache.clear();
  if (event.affectsConfiguration('whygit.binaryPath') && getWorkspaceFolders().length > 0) {
    scheduleSilentCheck();
  }
}

function scheduleSilentCheck() {
  if (saveCheckTimer) clearTimeout(saveCheckTimer);
  saveCheckTimer = setTimeout(() => {
    saveCheckTimer = undefined;
    checkWorkspace({ silent: true }).catch((error) => {
      if (outputChannel) outputChannel.appendLine(`[auto-check] ${formatError(error)}`);
    });
  }, SAVE_CHECK_DEBOUNCE_MS);
}

function invalidateBlameForUri(uri) {
  const root = getRootForUri(uri);
  if (!root) return;
  const relPath = toRepoRelativePath(root, uri.fsPath);
  if (relPath) blameCache.delete(`${root}::${relPath}`);
}

async function getBlameIntents(uri) {
  const root = getRootForUri(uri);
  if (!root) return [];
  const relPath = toRepoRelativePath(root, uri.fsPath);
  if (!relPath) return [];
  const cacheKey = `${root}::${relPath}`;
  const cached = blameCache.get(cacheKey);
  if (cached && Date.now() - cached.at < BLAME_CACHE_TTL_MS) return cached.intents;
  const result = await runWhygit(getBinaryPath(), ['blame', relPath, '--json', '--repo', root], {
    cwd: root,
    acceptCodes: [0, 1],
    timeout: 15000,
  });
  const text = stripBom(result.stdout).trim();
  let intents = [];
  if (!text) {
    if (result.code !== 0 && result.stderr && result.stderr.trim()) {
      throw new Error(`whygit blame failed (exit code ${result.code}): ${result.stderr.trim()}`);
    }
  } else {
    let parsed;
    try {
      parsed = JSON.parse(text);
    } catch (error) {
      throw new Error(`whygit blame returned invalid JSON: ${error.message}`);
    }
    if (!Array.isArray(parsed)) throw new Error('whygit blame returned an unexpected JSON payload.');
    intents = parsed.filter((item) => item && typeof item === 'object');
  }
  blameCache.set(cacheKey, { at: Date.now(), intents });
  return intents;
}

async function provideHover(document, position) {
  try {
    const intents = await getBlameIntents(document.uri);
    if (intents.length === 0) return undefined;
    const root = getRootForUri(document.uri);
    const relPath = root ? toRepoRelativePath(root, document.uri.fsPath) : document.uri.fsPath;
    const markdown = buildHoverMarkdown(relPath, intents);
    const wordRange = document.getWordRangeAtPosition(position) || new vscode.Range(position, position);
    return new vscode.Hover(markdown, wordRange);
  } catch (error) {
    const now = Date.now();
    if (now - lastHoverErrorAt > 10000) {
      lastHoverErrorAt = now;
      if (outputChannel) outputChannel.appendLine(`[hover] ${formatError(error)}`);
    }
    return undefined;
  }
}

function toArray(value) {
  if (Array.isArray(value)) return value;
  if (value == null) return [];
  return [value];
}

function normalizeInvariant(invariant) {
  if (invariant == null) return { id: '', text: '' };
  if (typeof invariant === 'string') return { id: '', text: invariant };
  if (typeof invariant !== 'object') return { id: '', text: String(invariant) };
  const id = invariant.id || invariant.invariant_id || invariant.code || '';
  const text = invariant.statement || invariant.description || invariant.rule || invariant.text || invariant.title || invariant.message || invariant.summary || '';
  return {
    id: String(id || ''),
    text: String(text || (Object.keys(invariant).length > 0 ? JSON.stringify(invariant) : '')),
  };
}

function normalizeDecision(decision) {
  if (decision == null) return { text: '', reason: '', rejected: false };
  if (typeof decision === 'string') {
    return { text: decision, reason: '', rejected: /^\s*reject(ed)?\b/i.test(decision) };
  }
  if (typeof decision !== 'object') return { text: String(decision), reason: '', rejected: false };
  const text = decision.decision || decision.choice || decision.title || decision.summary || decision.text || decision.description || decision.statement || '';
  const rejectionReason = decision.rejected_reason || decision.rejection_reason || decision.rejectedReason || '';
  const reason = decision.rationale || decision.reason || decision.why || decision.consequence || decision.notes || decision.details || rejectionReason || '';
  const status = String(decision.status || decision.outcome || decision.state || decision.decision_status || '').toLowerCase();
  const rejectedFlag = decision.rejected === true || (typeof decision.rejected === 'string' && decision.rejected.trim().length > 0);
  const rejected = rejectedFlag || Boolean(rejectionReason) || decision.accepted === false || decision.chosen === false || /reject/.test(status);
  const finalReason = reason || (typeof decision.rejected === 'string' ? decision.rejected : '');
  return {
    text: String(text || JSON.stringify(decision)),
    reason: String(finalReason || ''),
    rejected,
  };
}

function splitDecisions(decisions) {
  const list = toArray(decisions).map(normalizeDecision).filter((item) => item.text);
  return {
    rejected: list.filter((item) => item.rejected),
    other: list.filter((item) => !item.rejected),
  };
}

function escapeMarkdown(value) {
  return String(value == null ? '' : value)
    .replace(/\\/g, '\\\\')
    .replace(/([`*_{}\[\]<>#|~])/g, '\\$1')
    .replace(/\r?\n/g, ' ');
}

function escapeCode(value) {
  return String(value == null ? '' : value).replace(/`/g, "'").replace(/\r?\n/g, ' ');
}

function buildHoverMarkdown(relPath, intents) {
  const markdown = new vscode.MarkdownString();
  markdown.isTrusted = { enabledCommands: ['whygit.checkWorkspace', 'whygit.openGraph'] };
  markdown.supportHtml = false;
  const lines = [];
  lines.push(`**whygit intent blame** · \`${escapeCode(relPath)}\``);
  const shown = intents.slice(0, MAX_HOVER_INTENTS);
  for (const intent of shown) {
    const id = escapeCode(intent.id || 'INT-?');
    const title = escapeMarkdown(intent.title || 'Untitled intent');
    const status = intent.status ? ` · _${escapeMarkdown(intent.status)}_` : '';
    lines.push('', '---', '', `### \`${id}\` — ${title}${status}`);
    if (intent.why) lines.push('', `**Why:** ${escapeMarkdown(intent.why)}`);
    const invariants = toArray(intent.invariants).map(normalizeInvariant).filter((item) => item.id || item.text);
    if (invariants.length > 0) {
      lines.push('', '**Invariants**');
      for (const invariant of invariants) {
        const label = invariant.id ? `\`${escapeCode(invariant.id)}\` ` : '';
        lines.push(`- ${label}${escapeMarkdown(invariant.text)}`);
      }
    }
    const { rejected, other } = splitDecisions(intent.decisions);
    const decisions = rejected.length > 0 ? rejected : other;
    if (decisions.length > 0) {
      lines.push('', rejected.length > 0 ? '**Rejected decisions**' : '**Decisions**');
      for (const decision of decisions) {
        const reason = decision.reason ? ` — ${escapeMarkdown(decision.reason)}` : '';
        if (decision.rejected) {
          lines.push(`- ~~${escapeMarkdown(decision.text)}~~${reason}`);
        } else {
          lines.push(`- ${escapeMarkdown(decision.text)}${reason}`);
        }
      }
    }
  }
  if (intents.length > shown.length) {
    const remaining = intents.length - shown.length;
    lines.push('', `_+${remaining} more active intent${remaining === 1 ? '' : 's'} in this file._`);
  }
  lines.push('', '[Check workspace](command:whygit.checkWorkspace) · [Open intent graph](command:whygit.openGraph)');
  markdown.appendMarkdown(lines.join('\n'));
  return markdown;
}

function escapeHtml(value) {
  return String(value == null ? '' : value)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

function renderBlamePanelHtml(relPath, intents) {
  const cards = intents.map((intent) => {
    const id = escapeHtml(intent.id || 'INT-?');
    const title = escapeHtml(intent.title || 'Untitled intent');
    const status = escapeHtml(intent.status || 'active');
    const why = intent.why ? `<p class="why"><strong>Why:</strong> ${escapeHtml(intent.why)}</p>` : '';
    const invariants = toArray(intent.invariants).map(normalizeInvariant).filter((item) => item.id || item.text);
    const invariantsHtml = invariants.length > 0
      ? `<h3>Invariants</h3><ul class="invariants">${invariants.map((invariant) => `<li>${invariant.id ? `<code>${escapeHtml(invariant.id)}</code> ` : ''}${escapeHtml(invariant.text)}</li>`).join('')}</ul>`
      : '';
    const { rejected, other } = splitDecisions(intent.decisions);
    const renderDecisions = (items, rejectedStyle) => `<ul class="decisions">${items.map((decision) => {
      const reason = decision.reason ? `<span class="reason">${escapeHtml(decision.reason)}</span>` : '';
      return `<li class="${rejectedStyle ? 'rejected' : 'kept'}"><span class="decision-text">${escapeHtml(decision.text)}</span>${reason}</li>`;
    }).join('')}</ul>`;
    const rejectedHtml = rejected.length > 0 ? `<h3>Rejected decisions</h3>${renderDecisions(rejected, true)}` : '';
    const otherHtml = other.length > 0 ? `<h3>${rejected.length > 0 ? 'Other decisions' : 'Decisions'}</h3>${renderDecisions(other, false)}` : '';
    return `<article class="intent">
      <header><span class="badge">${id}</span><h2>${title}</h2><span class="status">${status}</span></header>
      ${why}
      ${invariantsHtml}
      ${rejectedHtml}
      ${otherHtml}
    </article>`;
  }).join('\n');

  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline';">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>whygit Intent Blame</title>
<style>
  :root { color-scheme: light dark; }
  body { margin: 0; padding: 24px 28px 40px; font-family: var(--vscode-font-family, sans-serif); font-size: var(--vscode-font-size, 13px); line-height: 1.55; color: var(--vscode-editor-foreground, #cccccc); background: var(--vscode-editor-background, #1e1e1e); }
  .page-header { margin-bottom: 20px; }
  .page-header h1 { margin: 0 0 4px; font-size: 1.35rem; font-weight: 600; }
  .page-header p { margin: 0; opacity: 0.8; }
  code { font-family: var(--vscode-editor-font-family, monospace); font-size: 0.92em; padding: 1px 5px; border-radius: 4px; background: var(--vscode-textCodeBlock-background, rgba(128, 128, 128, 0.18)); }
  .intent { border: 1px solid var(--vscode-panel-border, rgba(128, 128, 128, 0.35)); border-radius: 8px; padding: 16px 18px; margin-bottom: 16px; background: var(--vscode-editorWidget-background, transparent); }
  .intent header { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .intent h2 { margin: 0; font-size: 1.05rem; font-weight: 600; flex: 1 1 auto; }
  .badge { font-family: var(--vscode-editor-font-family, monospace); font-size: 0.85em; padding: 2px 8px; border-radius: 999px; color: var(--vscode-badge-foreground, #ffffff); background: var(--vscode-badge-background, #4d4d4d); }
  .status { font-size: 0.8em; text-transform: uppercase; letter-spacing: 0.04em; opacity: 0.75; }
  .why { margin: 12px 0 0; }
  .intent h3 { margin: 14px 0 6px; font-size: 0.82rem; text-transform: uppercase; letter-spacing: 0.05em; opacity: 0.75; }
  ul { margin: 0; padding-left: 20px; }
  li { margin: 4px 0; }
  .decisions .rejected .decision-text { text-decoration: line-through; opacity: 0.8; }
  .decisions .reason { display: block; opacity: 0.8; font-size: 0.92em; }
  .empty { opacity: 0.75; }
</style>
</head>
<body>
  <div class="page-header">
    <h1>whygit Intent Blame</h1>
    <p><code>${escapeHtml(relPath)}</code> · ${intents.length} active intent${intents.length === 1 ? '' : 's'}</p>
  </div>
  ${cards || '<p class="empty">No active intents are anchored to this file.</p>'}
</body>
</html>`;
}

function showBlamePanel(relPath, intents) {
  const title = `whygit Blame — ${path.basename(relPath)}`;
  const html = renderBlamePanelHtml(relPath, intents);
  if (blamePanel) {
    blamePanel.title = title;
    blamePanel.webview.html = html;
    blamePanel.reveal(vscode.ViewColumn.Beside, true);
    return;
  }
  blamePanel = vscode.window.createWebviewPanel(
    'whygit.blame',
    title,
    { viewColumn: vscode.ViewColumn.Beside, preserveFocus: true },
    { enableScripts: false }
  );
  blamePanel.webview.html = html;
  blamePanel.onDidDispose(() => { blamePanel = undefined; });
}

async function showBlameForActiveFile() {
  const editor = vscode.window.activeTextEditor;
  if (!editor || editor.document.uri.scheme !== 'file') {
    vscode.window.showWarningMessage('whygit: open a file in the workspace to inspect intent blame.');
    return;
  }
  const uri = editor.document.uri;
  const root = getRootForUri(uri);
  if (!root) {
    vscode.window.showWarningMessage('whygit: the active file is not inside an open workspace folder.');
    return;
  }
  const relPath = toRepoRelativePath(root, uri.fsPath);
  if (!relPath) {
    vscode.window.showWarningMessage('whygit: the active file is outside the workspace folder.');
    return;
  }
  try {
    const intents = await getBlameIntents(uri);
    if (intents.length === 0) {
      vscode.window.showInformationMessage(`whygit: no active intents are anchored to ${relPath}.`);
      return;
    }
    showBlamePanel(relPath, intents);
  } catch (error) {
    const message = formatError(error);
    if (outputChannel) outputChannel.appendLine(`[blame] ${message}`);
    vscode.window.showErrorMessage(`whygit: ${message}`);
  }
}

async function pickWorkspaceRoot() {
  const folders = getWorkspaceFolders();
  if (folders.length === 0) return undefined;
  const editor = vscode.window.activeTextEditor;
  if (editor && editor.document.uri.scheme === 'file') {
    const folder = vscode.workspace.getWorkspaceFolder(editor.document.uri);
    if (folder) return folder.uri.fsPath;
  }
  if (folders.length === 1) return folders[0].uri.fsPath;
  const picked = await vscode.window.showWorkspaceFolderPick();
  return picked ? picked.uri.fsPath : undefined;
}

function warnIfNoWorkspace() {
  if (getWorkspaceFolders().length === 0) {
    vscode.window.showWarningMessage('whygit: open a folder containing a whygit repository first.');
  }
}

function showGraphPanel(root, html) {
  const title = `whygit Intent Graph — ${path.basename(root) || 'workspace'}`;
  if (graphPanel) {
    graphPanel.title = title;
    graphPanel.webview.html = html;
    graphPanel.reveal(undefined, true);
    return;
  }
  graphPanel = vscode.window.createWebviewPanel('whygit.graph', title, vscode.ViewColumn.Active, {
    enableScripts: true,
    retainContextWhenHidden: true,
  });
  graphPanel.webview.html = html;
  graphPanel.onDidDispose(() => { graphPanel = undefined; });
}

async function openIntentGraph() {
  const root = await pickWorkspaceRoot();
  if (!root) {
    warnIfNoWorkspace();
    return;
  }
  const binaryPath = getBinaryPath();
  const folderName = (path.basename(root) || 'workspace').replace(/[^a-zA-Z0-9._-]+/g, '_');
  const htmlPath = path.join(os.tmpdir(), `whygit-graph-${folderName}.html`);
  try {
    await vscode.window.withProgress(
      { location: vscode.ProgressLocation.Notification, title: 'whygit: generating intent graph…' },
      () => runWhygit(binaryPath, ['graph', '--repo', root, '--out', htmlPath], {
        cwd: root,
        acceptCodes: [0],
        timeout: 60000,
      })
    );
    try {
      const bytes = await vscode.workspace.fs.readFile(vscode.Uri.file(htmlPath));
      showGraphPanel(root, Buffer.from(bytes).toString('utf8'));
    } catch (readError) {
      if (outputChannel) outputChannel.appendLine(`[graph] webview unavailable, opening externally: ${formatError(readError)}`);
      const opened = await vscode.env.openExternal(vscode.Uri.file(htmlPath));
      if (!opened) {
        vscode.window.showWarningMessage(`whygit: graph written to ${htmlPath}, but it could not be opened automatically.`);
      }
    }
  } catch (error) {
    const message = formatError(error);
    if (outputChannel) outputChannel.appendLine(`[graph] ${message}`);
    vscode.window.showErrorMessage(`whygit: ${message}`);
  }
}

async function showStatus() {
  const root = await pickWorkspaceRoot();
  if (!root) {
    warnIfNoWorkspace();
    return;
  }
  const binaryPath = getBinaryPath();
  try {
    const { stdout, stderr } = await runWhygit(binaryPath, ['status', '--repo', root], {
      cwd: root,
      acceptCodes: [0],
      timeout: 30000,
    });
    if (!outputChannel) return;
    outputChannel.show(true);
    outputChannel.appendLine(`--- whygit status: ${root} ---`);
    if (stdout.trim()) outputChannel.appendLine(stdout.trimEnd());
    if (stderr.trim()) outputChannel.appendLine(stderr.trimEnd());
    outputChannel.appendLine('');
  } catch (error) {
    const message = formatError(error);
    if (outputChannel) {
      outputChannel.show(true);
      outputChannel.appendLine(`[status] ${message}`);
    }
    vscode.window.showErrorMessage(`whygit: ${message}`);
  }
}

module.exports = { activate, deactivate };
