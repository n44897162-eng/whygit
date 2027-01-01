use crate::{Symbol, SymbolExtractor, SymbolKind};

/// Pure-Rust symbol extractor for Kotlin source files (`.kt`, `.kts`).
#[derive(Debug, Default)]
pub struct KotlinExtractor;

impl SymbolExtractor for KotlinExtractor {
    fn extensions(&self) -> &'static [&'static str] {
        &["kt", "kts"]
    }

    fn extract(&self, source: &str) -> Vec<Symbol> {
        let lines: Vec<&str> = source.lines().collect();
        let cleaned = strip_kt_comments_and_strings(&lines);
        let mut symbols = Vec::new();
        let mut type_stack: Vec<(String, usize, usize)> = Vec::new();
        let mut depth: usize = 0;

        for i in 0..lines.len() {
            while let Some(&(_, _, end_line)) = type_stack.last() {
                if i + 1 > end_line {
                    type_stack.pop();
                } else {
                    break;
                }
            }

            let trimmed = cleaned[i].trim();
            if !trimmed.is_empty()
                && !trimmed.starts_with("package ")
                && !trimmed.starts_with("import ")
                && !trimmed.starts_with('@')
            {
                let (header, header_end, has_brace) = collect_header(&cleaned, i);
                let h = header.trim();

                if let Some((kind, name, is_pub)) = parse_kt_type(h) {
                    let end_line = if has_brace {
                        find_block_end(&cleaned, i, depth)
                    } else {
                        header_end + 1
                    };
                    symbols.push(Symbol {
                        name: name.clone(),
                        kind,
                        start_line: i + 1,
                        end_line,
                        signature: normalize_sig(&collect_raw(&lines, i, header_end)),
                        is_public: is_pub,
                    });
                    if has_brace {
                        type_stack.push((name, depth + 1, end_line));
                    }
                } else if let Some((fn_name, is_pub)) = parse_kt_fun(h) {
                    let end_line = if has_brace {
                        find_block_end(&cleaned, i, depth)
                    } else {
                        header_end + 1
                    };
                    let (kind, full_name) = match type_stack.last() {
                        Some((owner, owner_depth, _)) if depth == *owner_depth => {
                            (SymbolKind::Method, format!("{owner}.{fn_name}"))
                        }
                        _ => (SymbolKind::Function, fn_name),
                    };
                    symbols.push(Symbol {
                        name: full_name,
                        kind,
                        start_line: i + 1,
                        end_line,
                        signature: normalize_sig(&collect_raw(&lines, i, header_end)),
                        is_public: is_pub,
                    });
                }
            }

            depth = apply_braces(depth, &cleaned[i]);
        }

        symbols
    }
}

fn strip_kt_comments_and_strings(lines: &[&str]) -> Vec<String> {
    let mut out = Vec::with_capacity(lines.len());
    let mut in_block = false;
    for line in lines {
        let chars: Vec<char> = line.chars().collect();
        let mut buf = String::with_capacity(line.len());
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            let next = chars.get(i + 1).copied();
            if in_block {
                if c == '*' && next == Some('/') {
                    in_block = false;
                    i += 2;
                    continue;
                }
                i += 1;
                continue;
            }
            if c == '/' && next == Some('/') {
                break;
            }
            if c == '/' && next == Some('*') {
                in_block = true;
                i += 2;
                continue;
            }
            if c == '"' {
                buf.push('"');
                i += 1;
                while i < chars.len() {
                    if chars[i] == '\\' {
                        i += 2;
                        continue;
                    }
                    if chars[i] == '"' {
                        buf.push('"');
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
            buf.push(c);
            i += 1;
        }
        out.push(buf);
    }
    out
}

fn collect_header(cleaned: &[String], start: usize) -> (String, usize, bool) {
    let mut combined = String::new();
    let max_look = (start + 8).min(cleaned.len());
    for (offset, line) in cleaned[start..max_look].iter().enumerate() {
        let t = line.trim();
        if !combined.is_empty() {
            combined.push(' ');
        }
        combined.push_str(t);
        if t.contains('{') {
            return (combined, start + offset, true);
        }
        if offset > 0 && (t.is_empty() || t.starts_with("fun ") || t.starts_with("class ")) {
            break;
        }
    }
    (combined, start, false)
}

fn collect_raw(lines: &[&str], start: usize, end: usize) -> String {
    lines[start..=end.min(lines.len().saturating_sub(1))]
        .iter()
        .map(|l| l.trim())
        .collect::<Vec<_>>()
        .join(" ")
}

fn normalize_sig(raw: &str) -> String {
    raw.split('{')
        .next()
        .unwrap_or(raw)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn apply_braces(mut depth: usize, line: &str) -> usize {
    for ch in line.chars() {
        match ch {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    depth
}

fn find_block_end(cleaned: &[String], start: usize, initial_depth: usize) -> usize {
    let mut depth = initial_depth;
    let mut opened = false;
    for (idx, line) in cleaned.iter().enumerate().skip(start) {
        for ch in line.chars() {
            match ch {
                '{' => {
                    depth += 1;
                    opened = true;
                }
                '}' => {
                    depth = depth.saturating_sub(1);
                    if opened && depth == initial_depth {
                        return idx + 1;
                    }
                }
                _ => {}
            }
        }
    }
    cleaned.len()
}

fn first_ident(s: &str) -> Option<String> {
    let s = s.trim_start();
    let ident: String = s
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if ident.is_empty() { None } else { Some(ident) }
}

fn parse_kt_type(header: &str) -> Option<(SymbolKind, String, bool)> {
    let before_brace = header.split('{').next().unwrap_or(header);
    let tokens: Vec<&str> = before_brace.split_whitespace().collect();
    let is_pub = !tokens.contains(&"private") && !tokens.contains(&"protected");
    for (idx, &tok) in tokens.iter().enumerate() {
        let kind = match tok {
            "class" | "object" => Some(SymbolKind::Class),
            "interface" => Some(SymbolKind::Interface),
            _ => None,
        };
        if let Some(k) = kind
            && let Some(&next) = tokens.get(idx + 1)
            && let Some(name) = first_ident(next)
        {
            let final_kind = if idx > 0 && tokens[idx - 1] == "enum" {
                SymbolKind::Enum
            } else {
                k
            };
            return Some((final_kind, name, is_pub));
        }
    }
    None
}

fn parse_kt_fun(header: &str) -> Option<(String, bool)> {
    let before_brace = header.split('{').next().unwrap_or(header);
    let tokens: Vec<&str> = before_brace.split_whitespace().collect();
    let fun_idx = tokens.iter().position(|&t| t == "fun")?;
    let is_pub =
        !tokens[..fun_idx].contains(&"private") && !tokens[..fun_idx].contains(&"protected");
    let mut target = *tokens.get(fun_idx + 1)?;
    if target.starts_with('<') {
        target = *tokens.get(fun_idx + 2)?;
    }
    // Support extension functions `Receiver.funcName(`
    let bare = target.split('(').next().unwrap_or(target);
    let bare = bare.rsplit('.').next().unwrap_or(bare);
    first_ident(bare).map(|n| (n, is_pub))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_kotlin_classes_interfaces_and_suspend_funs() {
        let src = r#"package com.acme.sync

interface SyncClient {
    suspend fun pushBatch(items: List<String>)
}

class SyncService(private val scope: CoroutineScope) {
    suspend fun syncAccount(accountId: String): Boolean {
        return accountId.isNotEmpty()
    }

    private fun formatKey(id: String): String = "acct:$id"
}

fun topLevelCheck(raw: String?): Boolean {
    return raw != null
}
"#;
        let syms = KotlinExtractor.extract(src);
        assert!(
            syms.iter()
                .any(|s| s.name == "SyncClient" && s.kind == SymbolKind::Interface)
        );
        assert!(
            syms.iter()
                .any(|s| s.name == "SyncService" && s.kind == SymbolKind::Class)
        );
        assert!(syms.iter().any(|s| s.name == "SyncService.syncAccount"
            && s.kind == SymbolKind::Method
            && s.is_public));
        assert!(syms.iter().any(|s| s.name == "SyncService.formatKey"
            && s.kind == SymbolKind::Method
            && !s.is_public));
        assert!(
            syms.iter().any(|s| s.name == "topLevelCheck"
                && s.kind == SymbolKind::Function
                && s.is_public)
        );
    }
}
