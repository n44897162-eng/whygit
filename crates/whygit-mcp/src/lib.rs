use std::io::{BufRead, Write};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use whygit_anchor::AnchorRegistry;
use whygit_check::DriftEngine;
use whygit_core::{
    IntentQuery, IntentRecord, IntentStatus, IntentStore, Invariant, InvariantRule, PatternScope,
    Severity, SymbolAnchor, filter_records, lint_records, normalize_rel_path, now_utc_iso8601,
};
use whygit_git::GitRepo;

const PROTOCOL_VERSION: &str = "2024-11-05";

#[derive(Debug, Deserialize)]
struct JsonRpcRequest {
    #[allow(dead_code)]
    jsonrpc: Option<String>,
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Debug, Serialize)]
struct JsonRpcResponse {
    jsonrpc: &'static str,
    id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<JsonRpcError>,
}

#[derive(Debug, Serialize)]
struct JsonRpcError {
    code: i64,
    message: String,
}

/// Model Context Protocol (MCP) stdio JSON-RPC 2.0 server exposing `whygit` to AI coding agents.
pub struct McpServer {
    repo_root: PathBuf,
    engine: DriftEngine,
}

impl McpServer {
    pub fn new(repo_root: impl Into<PathBuf>, registry: AnchorRegistry) -> Self {
        Self {
            repo_root: repo_root.into(),
            engine: DriftEngine::new(registry),
        }
    }

    pub fn serve<R: BufRead, W: Write>(&self, reader: R, mut writer: W) -> std::io::Result<()> {
        for line in reader.lines() {
            let line = line?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(resp) = self.handle_raw_line(trimmed) {
                let encoded = serde_json::to_string(&resp).unwrap_or_else(|_| "{}".to_string());
                writeln!(writer, "{encoded}")?;
                writer.flush()?;
            }
        }
        Ok(())
    }

    pub fn handle_raw_line(&self, raw: &str) -> Option<Value> {
        let req: JsonRpcRequest = match serde_json::from_str(raw) {
            Ok(r) => r,
            Err(err) => {
                return Some(
                    serde_json::to_value(JsonRpcResponse {
                        jsonrpc: "2.0",
                        id: Value::Null,
                        result: None,
                        error: Some(JsonRpcError {
                            code: -32700,
                            message: format!("Parse error: {err}"),
                        }),
                    })
                    .unwrap(),
                );
            }
        };

        // Notifications have no `id` and expect no response.
        let id = req.id?;

        let response = match req.method.as_str() {
            "initialize" => JsonRpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(json!({
                    "protocolVersion": PROTOCOL_VERSION,
                    "capabilities": { "tools": {} },
                    "serverInfo": {
                        "name": "whygit-mcp",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                })),
                error: None,
            },
            "ping" => JsonRpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(json!({})),
                error: None,
            },
            "tools/list" => JsonRpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(json!({ "tools": Self::tool_definitions() })),
                error: None,
            },
            "tools/call" => self.handle_tool_call(id, &req.params),
            other => JsonRpcResponse {
                jsonrpc: "2.0",
                id,
                result: None,
                error: Some(JsonRpcError {
                    code: -32601,
                    message: format!("Method not found: {other}"),
                }),
            },
        };

        Some(serde_json::to_value(response).unwrap())
    }

    fn tool_definitions() -> Value {
        json!([
            {
                "name": "why_lookup",
                "description": "Look up active engineering intents, invariants, and rejected alternatives for a repository file or symbol BEFORE editing code.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "file": { "type": "string", "description": "Repo-relative POSIX file path" },
                        "symbol": { "type": "string", "description": "Optional symbol name (function/struct/class/method)" }
                    },
                    "required": ["file"]
                }
            },
            {
                "name": "why_list_invariants",
                "description": "List all active invariants recorded in .intent/records/.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "tag": { "type": "string", "description": "Optional tag filter" }
                    }
                }
            },
            {
                "name": "why_check_diff",
                "description": "Run the whygit drift engine against the repository and current Git working tree or staged diff.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "staged": { "type": "boolean", "description": "Check only staged changes (default: false)" }
                    }
                }
            },
            {
                "name": "why_record_intent",
                "description": "Create a new versioned intent record in .intent/records/.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "title": { "type": "string" },
                        "why": { "type": "string" },
                        "file": { "type": "string" },
                        "symbol": { "type": "string" },
                        "tags": { "type": "array", "items": { "type": "string" } },
                        "invariant_description": { "type": "string" },
                        "required_pattern": { "type": "string" },
                        "forbidden_pattern": { "type": "string" }
                    },
                    "required": ["title", "why", "file"]
                }
            },
            {
                "name": "why_blame_impact",
                "description": "Analyze a multi-file refactor plan: given a list of repo-relative file paths, returns all active intents, invariants, and rejected decisions impacted across those files.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "files": { "type": "array", "items": { "type": "string" } }
                    },
                    "required": ["files"]
                }
            },
            {
                "name": "why_reanchor_check",
                "description": "Audit all active symbol anchors across the repository and report missing files, missing symbols, or drifted/renamed symbol candidates.",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
                }
            },
            {
                "name": "why_lint",
                "description": "Lint the entire .intent/ ledger for schema errors, supersession DAG cycles, dangling references, duplicate invariant IDs, and conflicting rules.",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
                }
            }
        ])
    }

    fn handle_tool_call(&self, id: Value, params: &Value) -> JsonRpcResponse {
        let name = params
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        let args = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));

        let store = IntentStore::new(&self.repo_root);
        let outcome: Result<Value, String> = match name {
            "why_lookup" => self.tool_why_lookup(&store, &args),
            "why_list_invariants" => self.tool_list_invariants(&store, &args),
            "why_check_diff" => self.tool_check_diff(&store, &args),
            "why_record_intent" => self.tool_record_intent(&store, &args),
            "why_blame_impact" => self.tool_blame_impact(&store, &args),
            "why_reanchor_check" => self.tool_reanchor_check(&store),
            "why_lint" => self.tool_lint(&store),
            other => Err(format!("Unknown tool: {other}")),
        };

        match outcome {
            Ok(payload) => JsonRpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(json!({
                    "content": [{
                        "type": "text",
                        "text": serde_json::to_string_pretty(&payload).unwrap_or_default()
                    }],
                    "isError": false
                })),
                error: None,
            },
            Err(msg) => JsonRpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(json!({
                    "content": [{ "type": "text", "text": msg }],
                    "isError": true
                })),
                error: None,
            },
        }
    }

    fn tool_why_lookup(&self, store: &IntentStore, args: &Value) -> Result<Value, String> {
        let file = args
            .get("file")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "missing required argument `file`".to_string())?;
        let symbol = args
            .get("symbol")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        let records = store.list_records().map_err(|e| e.to_string())?;
        let matches = filter_records(
            &records,
            &IntentQuery {
                file: Some(file.to_string()),
                symbol,
                status: Some(IntentStatus::Active),
                ..Default::default()
            },
        );
        Ok(json!({ "matches": matches }))
    }

    fn tool_list_invariants(&self, store: &IntentStore, args: &Value) -> Result<Value, String> {
        let tag = args
            .get("tag")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let records = store.list_records().map_err(|e| e.to_string())?;
        let matches = filter_records(
            &records,
            &IntentQuery {
                tag,
                status: Some(IntentStatus::Active),
                ..Default::default()
            },
        );
        let items: Vec<Value> = matches
            .into_iter()
            .flat_map(|rec| {
                rec.invariants.iter().map(move |inv| {
                    json!({
                        "intent_id": rec.id,
                        "intent_title": rec.title,
                        "invariant": inv
                    })
                })
            })
            .collect();
        Ok(json!({ "invariants": items }))
    }

    fn tool_check_diff(&self, store: &IntentStore, args: &Value) -> Result<Value, String> {
        let staged = args
            .get("staged")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let records = store.list_records().map_err(|e| e.to_string())?;
        let git = GitRepo::open(&self.repo_root);
        let changed = git.changed_files(staged).ok();
        let report = self
            .engine
            .check(&self.repo_root, &records, changed.as_deref());
        serde_json::to_value(report).map_err(|e| e.to_string())
    }

    fn tool_record_intent(&self, store: &IntentStore, args: &Value) -> Result<Value, String> {
        if !store.is_initialized() {
            store.init().map_err(|e| e.to_string())?;
        }
        let title = args
            .get("title")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "missing `title`".to_string())?
            .to_string();
        let why = args
            .get("why")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "missing `why`".to_string())?
            .to_string();
        let file = args
            .get("file")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "missing `file`".to_string())?;
        let symbol = args
            .get("symbol")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let tags = args
            .get("tags")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();

        let mut invariants = Vec::new();
        let inv_desc = args
            .get("invariant_description")
            .and_then(|v| v.as_str())
            .unwrap_or("Preserve recorded engineering invariant")
            .to_string();
        if let Some(pat) = args.get("required_pattern").and_then(|v| v.as_str()) {
            invariants.push(Invariant {
                id: "INV-01".to_string(),
                description: inv_desc.clone(),
                severity: Severity::Error,
                rule: InvariantRule::RequiredPattern {
                    pattern: pat.to_string(),
                    scope: PatternScope::File,
                },
            });
        }
        if let Some(pat) = args.get("forbidden_pattern").and_then(|v| v.as_str()) {
            invariants.push(Invariant {
                id: format!("INV-{:02}", invariants.len() + 1),
                description: inv_desc,
                severity: Severity::Error,
                rule: InvariantRule::ForbiddenPattern {
                    pattern: pat.to_string(),
                    scope: PatternScope::File,
                },
            });
        }

        let id = store.next_id().map_err(|e| e.to_string())?;
        let now = now_utc_iso8601();
        let git = GitRepo::open(&self.repo_root);
        let record = IntentRecord {
            id: id.clone(),
            title,
            status: IntentStatus::Active,
            created_at: now.clone(),
            updated_at: now,
            author: git.user_name().unwrap_or_else(|| "mcp-agent".to_string()),
            tags,
            why,
            context: String::new(),
            anchors: vec![SymbolAnchor {
                file: normalize_rel_path(file),
                symbol,
                kind: None,
                fingerprint: None,
                body_fingerprint: None,
            }],
            invariants,
            decisions: vec![],
            supersedes: vec![],
            commits: git.head_commit().into_iter().collect(),
        };

        let path = store.save_record(&record).map_err(|e| e.to_string())?;
        Ok(json!({ "id": id, "path": path.to_string_lossy() }))
    }

    fn tool_blame_impact(&self, store: &IntentStore, args: &Value) -> Result<Value, String> {
        let files: Vec<String> = args
            .get("files")
            .and_then(|v| v.as_array())
            .ok_or_else(|| "missing required array argument `files`".to_string())?
            .iter()
            .filter_map(|v| v.as_str().map(normalize_rel_path))
            .collect();
        let records = store.list_records().map_err(|e| e.to_string())?;
        let mut seen = std::collections::HashSet::new();
        let mut impacted = Vec::new();
        for f in &files {
            for rec in filter_records(
                &records,
                &IntentQuery {
                    file: Some(f.clone()),
                    status: Some(IntentStatus::Active),
                    ..Default::default()
                },
            ) {
                if seen.insert(rec.id.clone()) {
                    impacted.push(rec);
                }
            }
        }
        Ok(json!({ "files": files, "impacted_intents": impacted }))
    }

    fn tool_reanchor_check(&self, store: &IntentStore) -> Result<Value, String> {
        let records = store.list_records().map_err(|e| e.to_string())?;
        let mut issues = Vec::new();
        for rec in records.iter().filter(|r| r.status == IntentStatus::Active) {
            for anchor in &rec.anchors {
                let res = self
                    .engine
                    .registry()
                    .verify_anchor(&self.repo_root, anchor);
                if !matches!(
                    res.health,
                    whygit_anchor::AnchorHealth::Valid
                        | whygit_anchor::AnchorHealth::UnsupportedLanguage
                ) {
                    issues.push(json!({
                        "intent_id": rec.id,
                        "title": rec.title,
                        "anchor": anchor,
                        "health": res.health
                    }));
                }
            }
        }
        Ok(
            json!({ "checked_active_intents": records.iter().filter(|r| r.status == IntentStatus::Active).count(), "issues": issues }),
        )
    }

    fn tool_lint(&self, store: &IntentStore) -> Result<Value, String> {
        let records = store.list_records().map_err(|e| e.to_string())?;
        let report = lint_records(&records);
        serde_json::to_value(report).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_repo(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("whygit-mcp-{label}-{nanos}"));
        fs::create_dir_all(dir.join("src")).unwrap();
        dir
    }

    #[test]
    fn mcp_initialize_list_record_lookup_and_check() {
        let dir = temp_repo("e2e");
        fs::write(
            dir.join("src/auth.rs"),
            "pub fn verify_token(t: &str) -> bool {\n    constant_time_eq(t)\n}\n",
        )
        .unwrap();

        let server = McpServer::new(&dir, AnchorRegistry::default());

        let init = server
            .handle_raw_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#)
            .unwrap();
        assert_eq!(init["result"]["protocolVersion"], PROTOCOL_VERSION);

        let list = server
            .handle_raw_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#)
            .unwrap();
        assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 7);

        let rec = server
            .handle_raw_line(
                r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"why_record_intent","arguments":{"title":"Constant-time auth","why":"Prevent timing leaks","file":"src/auth.rs","symbol":"verify_token","required_pattern":"constant_time_eq"}}}"#,
            )
            .unwrap();
        assert_eq!(rec["result"]["isError"], false);

        let lookup = server
            .handle_raw_line(
                r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"why_lookup","arguments":{"file":"src/auth.rs","symbol":"verify_token"}}}"#,
            )
            .unwrap();
        assert!(
            lookup["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("INT-0001")
        );

        let check_ok = server
            .handle_raw_line(
                r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"why_check_diff","arguments":{}}}"#,
            )
            .unwrap();
        assert!(
            check_ok["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("\"findings\": []")
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
