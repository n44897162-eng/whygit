use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use whygit_core::{IntentRecord, IntentStore};

use super::resolve_repo_root;

pub(crate) fn cmd_graph(repo: Option<PathBuf>, out: PathBuf) -> Result<ExitCode, String> {
    let root = resolve_repo_root(repo, true)?;
    let store = IntentStore::new(&root);
    let records = store.list_records().map_err(|e| e.to_string())?;
    let html = render_graph_html(&records)?;
    fs::write(&out, html).map_err(|e| e.to_string())?;
    println!(
        "Exported interactive intent graph ({} records) to {}",
        records.len(),
        out.display()
    );
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn render_graph_html(records: &[IntentRecord]) -> Result<String, String> {
    let data_json = serde_json::to_string(records)
        .map_err(|e| e.to_string())?
        .replace("</", "<\\/");
    Ok(format!(
        r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8"/>
<meta name="viewport" content="width=device-width,initial-scale=1"/>
<title>whygit — Intent-Code Evolution Graph</title>
<style>
  :root {{ --bg:#0d1117; --card:#161b22; --border:#30363d; --fg:#e6edf3; --muted:#8b949e; --accent:#58a6ff; --ok:#3fb950; --warn:#d29922; --err:#f85149; }}
  * {{ box-sizing:border-box; }}
  body {{ margin:0; font-family:ui-sans-serif,system-ui,-apple-system,Segoe UI,Roboto,sans-serif; background:var(--bg); color:var(--fg); display:grid; grid-template-columns:340px 1fr; height:100vh; }}
  aside {{ border-right:1px solid var(--border); padding:16px; overflow:auto; background:#0b0f14; }}
  main {{ padding:20px; overflow:auto; }}
  h1 {{ font-size:18px; margin:0 0 8px; display:flex; align-items:center; gap:8px; }}
  .pill {{ font-size:11px; padding:2px 8px; border-radius:999px; border:1px solid var(--border); color:var(--muted); }}
  .pill.active {{ border-color:var(--ok); color:var(--ok); }}
  .pill.draft {{ border-color:var(--warn); color:var(--warn); }}
  input {{ width:100%; padding:8px 10px; border-radius:6px; border:1px solid var(--border); background:var(--card); color:var(--fg); margin:8px 0 12px; }}
  .item {{ padding:10px; border:1px solid var(--border); border-radius:8px; margin-bottom:8px; cursor:pointer; background:var(--card); }}
  .item:hover, .item.sel {{ border-color:var(--accent); }}
  .card {{ background:var(--card); border:1px solid var(--border); border-radius:10px; padding:16px; margin-bottom:16px; }}
  code {{ background:#21262d; padding:2px 6px; border-radius:4px; font-size:12px; }}
  svg {{ width:100%; min-height:280px; background:#0b0f14; border:1px solid var(--border); border-radius:10px; }}
  .muted {{ color:var(--muted); font-size:13px; }}
</style>
</head>
<body>
<aside>
  <h1>whygit <span class="pill">Intent Graph</span></h1>
  <div class="muted" id="stats"></div>
  <input id="search" placeholder="Filter by ID, tag, file, symbol, or rationale..."/>
  <div id="list"></div>
</aside>
<main>
  <svg id="graph" viewBox="0 0 900 320"></svg>
  <div id="detail" style="margin-top:16px"></div>
</main>
<script>
const RECORDS = {data_json};
let selected = RECORDS[0]?.id || null;
const listEl = document.getElementById('list');
const detailEl = document.getElementById('detail');
const svgEl = document.getElementById('graph');
const searchEl = document.getElementById('search');
const statsEl = document.getElementById('stats');

function esc(s) {{ return String(s||'').replace(/[&<>"]/g, c => ({{'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}}[c])); }}

function filtered() {{
  const q = searchEl.value.trim().toLowerCase();
  if (!q) return RECORDS;
  return RECORDS.filter(r => JSON.stringify(r).toLowerCase().includes(q));
}}

function renderGraph(items) {{
  const files = [...new Set(items.flatMap(r => (r.anchors||[]).map(a => a.file)))];
  const h = Math.max(280, Math.max(items.length, files.length) * 56 + 40);
  svgEl.setAttribute('viewBox', `0 0 900 ${{h}}`);
  let out = '';
  const intentPos = new Map();
  const filePos = new Map();
  items.forEach((r, i) => intentPos.set(r.id, {{ x: 180, y: 40 + i * 54 }}));
  files.forEach((f, i) => filePos.set(f, {{ x: 660, y: 40 + i * 54 }}));

  items.forEach(r => {{
    const p1 = intentPos.get(r.id);
    (r.anchors||[]).forEach(a => {{
      const p2 = filePos.get(a.file);
      if (!p2) return;
      const hi = r.id === selected;
      out += `<path d="M ${{p1.x+110}} ${{p1.y}} C ${{p1.x+240}} ${{p1.y}}, ${{p2.x-200}} ${{p2.y}}, ${{p2.x-130}} ${{p2.y}}" fill="none" stroke="${{hi ? '#58a6ff' : '#30363d'}}" stroke-width="${{hi ? 2.5 : 1.4}}"/>`;
    }});
  }});

  items.forEach(r => {{
    const p = intentPos.get(r.id);
    const hi = r.id === selected;
    out += `<g style="cursor:pointer" onclick="selectRecord('${{esc(r.id)}}')">
      <rect x="${{p.x-130}}" y="${{p.y-18}}" width="240" height="36" rx="8" fill="#161b22" stroke="${{hi ? '#58a6ff' : '#3fb950'}}" stroke-width="${{hi ? 2 : 1}}"/>
      <text x="${{p.x-118}}" y="${{p.y+4}}" fill="#e6edf3" font-size="12" font-family="monospace">${{esc(r.id)}}: ${{esc(r.title.slice(0,22))}}</text>
    </g>`;
  }});

  files.forEach(f => {{
    const p = filePos.get(f);
    out += `<g>
      <rect x="${{p.x-130}}" y="${{p.y-18}}" width="340" height="36" rx="8" fill="#161b22" stroke="#30363d"/>
      <text x="${{p.x-118}}" y="${{p.y+4}}" fill="#8b949e" font-size="11" font-family="monospace">${{esc(f.slice(-40))}}</text>
    </g>`;
  }});
  svgEl.innerHTML = out;
}}

function renderDetail(r) {{
  if (!r) {{ detailEl.innerHTML = '<div class="card muted">No intent records selected.</div>'; return; }}
  const anchors = (r.anchors||[]).map(a => `<li><code>${{esc(a.file)}}${{a.symbol ? '::'+esc(a.symbol) : ''}}</code> ${{a.fingerprint ? `<span class="pill">${{esc(a.fingerprint)}}</span>` : ''}}</li>`).join('') || '<li class="muted">None</li>';
  const invs = (r.invariants||[]).map(v => `<li><span class="pill">${{esc(v.severity)}}</span> <b>${{esc(v.id)}}</b>: ${{esc(v.description)}} <code>${{esc(v.rule?.type)}}</code></li>`).join('') || '<li class="muted">None</li>';
  const decs = (r.decisions||[]).map(d => `<li>Chose <b>${{esc(d.chosen)}}</b> over <b>${{esc(d.rejected)}}</b> — ${{esc(d.rationale)}}</li>`).join('') || '<li class="muted">None</li>';
  detailEl.innerHTML = `
    <div class="card">
      <h2>${{esc(r.id)}} — ${{esc(r.title)}} <span class="pill ${{esc(r.status)}}">${{esc(r.status)}}</span></h2>
      <p><b>Why:</b> ${{esc(r.why)}}</p>
      ${{r.context ? `<p class="muted"><b>Context:</b> ${{esc(r.context)}}</p>` : ''}}
      <p class="muted">Author: ${{esc(r.author)}} · Updated: ${{esc(r.updated_at)}} · Tags: ${{(r.tags||[]).map(t => `<span class="pill">${{esc(t)}}</span>`).join(' ') || 'none'}}</p>
      <h3>Anchors</h3><ul>${{anchors}}</ul>
      <h3>Invariants</h3><ul>${{invs}}</ul>
      <h3>Decisions</h3><ul>${{decs}}</ul>
    </div>`;
}}

function selectRecord(id) {{ selected = id; render(); }}

function render() {{
  const items = filtered();
  statsEl.textContent = `${{items.length}} / ${{RECORDS.length}} intent records`;
  listEl.innerHTML = items.map(r => `
    <div class="item ${{r.id === selected ? 'sel' : ''}}" onclick="selectRecord('${{esc(r.id)}}')">
      <div><b>${{esc(r.id)}}</b> <span class="pill ${{esc(r.status)}}">${{esc(r.status)}}</span></div>
      <div style="margin-top:4px;font-size:13px">${{esc(r.title)}}</div>
    </div>`).join('');
  renderGraph(items);
  renderDetail(items.find(r => r.id === selected) || items[0]);
}}
searchEl.addEventListener('input', render);
render();
</script>
</body>
</html>"##
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use whygit_core::IntentStatus;

    #[test]
    fn render_graph_html_escapes_closing_script_tags() {
        let rec = IntentRecord {
            id: "INT-0001".to_string(),
            title: "Escape </script> safely".to_string(),
            status: IntentStatus::Active,
            created_at: "2026-12-29T10:00:00Z".to_string(),
            updated_at: "2026-12-29T10:00:00Z".to_string(),
            author: "tester".to_string(),
            tags: vec![],
            why: "Prevent HTML script tag breakout".to_string(),
            context: String::new(),
            anchors: vec![],
            invariants: vec![],
            decisions: vec![],
            supersedes: vec![],
            commits: vec![],
        };
        let html = render_graph_html(&[rec]).expect("graph html should render");
        assert!(html.contains(r"<\/script>"));
        assert!(!html.contains("Escape </script> safely"));
    }
}
