# vscode-whygit

Intent-native version control integration for VS Code. `vscode-whygit` surfaces the `whygit` CLI directly inside your editor: intent drift diagnostics, hover blame, an interactive intent graph, and the repository health dashboard.

## Features

### Diagnostics

`whygit check --json --repo <workspace>` runs against every workspace folder and publishes findings to the Problems panel through a dedicated `whygit` diagnostic collection. Exit code `1` is treated as a normal drift result because `whygit` still writes a valid `CheckReport` JSON document to stdout. Each diagnostic carries the finding message, the owning `INT-XXXX` intent, the invariant id, and the recorded `why`, and is anchored to the reported symbol when it can be located in the file.

- Run manually with **whygit: Check Workspace for Intent Drift**.
- Run automatically on save when `whygit.checkOnSave` is enabled (debounced, with a quiet status bar summary).

### Hover Blame

Hovering over a file queries `whygit blame <relative-file> --json --repo <workspace>` and renders a rich Markdown hover with the active intents anchored to that file: `INT-XXXX`, the title and status, **Why**, invariants, and rejected decisions. Results are cached per file for 15 seconds and the cache entry for a file is invalidated as soon as that file is saved.

### Intent Graph

**whygit: Open Interactive Intent Graph** runs `whygit graph --repo <workspace> --out <html>` and opens the generated single-file HTML inside a VS Code Webview panel with scripts enabled. If the Webview cannot read the generated file, the extension falls back to opening it in the system browser.

### Status

**whygit: Show Repository Intent Status** runs `whygit status --repo <workspace>` and prints the health dashboard to the `whygit` Output channel.

## Commands

| Command | Palette title |
| --- | --- |
| `whygit.checkWorkspace` | whygit: Check Workspace for Intent Drift |
| `whygit.blameFile` | whygit: Show Intent Blame for Current File |
| `whygit.openGraph` | whygit: Open Interactive Intent Graph |
| `whygit.status` | whygit: Show Repository Intent Status |

## Settings

| Setting | Type | Default | Description |
| --- | --- | --- | --- |
| `whygit.binaryPath` | string | `whygit` | Path or command name of the `whygit` executable. Use an absolute path when the binary is not on `PATH`. |
| `whygit.checkOnSave` | boolean | `true` | Run `whygit check` automatically whenever a file in the workspace is saved. |

## Requirements

- VS Code `1.85.0` or newer.
- A `whygit` executable available on `PATH`, or `whygit.binaryPath` pointing at it.
- A workspace folder initialized as a `whygit` repository.

The extension has zero npm runtime dependencies. `extension.js` requires only `vscode`, `child_process`, `path`, and `os`.

## Local Development

```bash
# Syntax-check the extension entry point
node --check extension.js

# Install packaging-only dev dependencies (no runtime dependencies are added)
npm install

# Build a VSIX package
npm run package
# or directly:
npx vsce package
```

`package.json` declares `./src/extension.js` as the entry point (`main`). Before running `vsce package` or launching an Extension Development Host, place `extension.js` at `src/extension.js` next to `package.json`; this staging folder keeps the source file flat alongside the manifest for review.

To try the extension without packaging, open the folder in VS Code and press `F5` to launch an Extension Development Host, or install the built package:

```bash
code --install-extension vscode-whygit-0.6.0.vsix
```

## CLI Contracts

The extension shells out to four `whygit` commands:

- `whygit check --json --repo <root>` — returns `{ checked_intents, checked_invariants, findings }`; exit code `1` still carries valid JSON.
- `whygit blame <rel-file> --json --repo <root>` — returns an array of active `IntentRecord` objects (`id`, `title`, `why`, `status`, `anchors`, `invariants`, `decisions`).
- `whygit graph --repo <root> --out <html>` — writes a single-file interactive HTML graph.
- `whygit status --repo <root>` — prints the health dashboard text.

## License

MIT
