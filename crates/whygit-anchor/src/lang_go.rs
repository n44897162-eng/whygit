use crate::{Symbol, SymbolExtractor, SymbolKind};

/// Pure-Rust symbol extractor for Go source files (`.go`).
#[derive(Debug, Default)]
pub struct GoExtractor;

impl SymbolExtractor for GoExtractor {
    fn extensions(&self) -> &'static [&'static str] {
        &["go"]
    }

    fn extract(&self, source: &str) -> Vec<Symbol> {
        let lines: Vec<&str> = source.lines().collect();
        let cleaned = strip_go_comments_and_strings(&lines);
        let mut symbols = Vec::new();
        let mut depth: usize = 0;

        for i in 0..lines.len() {
            let trimmed = cleaned[i].trim();
            if depth == 0 && !trimmed.is_empty() {
                let (header, header_end, has_brace) = collect_go_header(&cleaned, i);
                if let Some((kind, name, is_pub)) = parse_go_decl(header.trim()) {
                    let end_line = if has_brace {
                        find_block_end(&cleaned, i, depth)
                    } else {
                        header_end + 1
                    };
                    symbols.push(Symbol {
                        name,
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

fn strip_go_comments_and_strings(lines: &[&str]) -> Vec<String> {
    let mut out = Vec::with_capacity(lines.len());
    let mut in_block = false;
    let mut in_raw = false;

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
            if in_raw {
                if c == '`' {
                    in_raw = false;
                    buf.push('`');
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
            if c == '`' {
                in_raw = true;
                buf.push('`');
                i += 1;
                continue;
            }
            if c == '"' || c == '\'' {
                let q = c;
                buf.push(q);
                i += 1;
                while i < chars.len() {
                    if chars[i] == '\\' {
                        i += 2;
                        continue;
                    }
                    if chars[i] == q {
                        buf.push(q);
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

fn collect_go_header(cleaned: &[String], start: usize) -> (String, usize, bool) {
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
        if offset > 0 && (t.is_empty() || t.starts_with("func ") || t.starts_with("type ")) {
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

fn is_go_exported(name: &str) -> bool {
    name.chars().next().is_some_and(|c| c.is_ascii_uppercase())
}

fn parse_go_decl(header: &str) -> Option<(SymbolKind, String, bool)> {
    let rest = header.trim_start();
    if let Some(r) = rest
        .strip_prefix("func")
        .filter(|r| r.starts_with(char::is_whitespace) || r.starts_with('('))
    {
        let r = r.trim_start();
        // Method receiver: `func (s *Store) Save(...)`
        if let Some(after_open) = r.strip_prefix('(')
            && let Some(close) = after_open.find(')')
        {
            let recv = after_open[..close].trim();
            let recv_type = recv
                .split_whitespace()
                .last()
                .unwrap_or("")
                .trim_start_matches('*');
            let recv_clean = recv_type.split('[').next().unwrap_or(recv_type);
            let method = first_ident(&after_open[close + 1..])?;
            let is_pub = is_go_exported(&method);
            let name = if recv_clean.is_empty() {
                method
            } else {
                format!("{recv_clean}.{method}")
            };
            return Some((SymbolKind::Method, name, is_pub));
        }
        let name = first_ident(r)?;
        let is_pub = is_go_exported(&name);
        return Some((SymbolKind::Function, name, is_pub));
    }

    if let Some(r) = rest
        .strip_prefix("type")
        .filter(|r| r.starts_with(char::is_whitespace))
    {
        let name = first_ident(r)?;
        let after = r.trim_start()[name.len()..].trim_start();
        let is_pub = is_go_exported(&name);
        if after.starts_with("struct") {
            return Some((SymbolKind::Struct, name, is_pub));
        }
        if after.starts_with("interface") {
            return Some((SymbolKind::Interface, name, is_pub));
        }
        if !after.is_empty() {
            return Some((SymbolKind::TypeAlias, name, is_pub));
        }
    }

    if let Some(r) = rest
        .strip_prefix("const")
        .filter(|r| r.starts_with(char::is_whitespace))
        && !r.trim_start().starts_with('(')
    {
        let name = first_ident(r)?;
        let is_pub = is_go_exported(&name);
        return Some((SymbolKind::Const, name, is_pub));
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_go_funcs_methods_structs_and_interfaces() {
        let src = r#"package billing

const MaxRetries = 3

type Store interface {
    Claim(key string) (bool, error)
}

type Ledger struct {
    db string
}

func (l *Ledger) RecordEntry(id string) error {
    return nil
}

func helperCheck(x int) bool {
    return x > 0
}
"#;
        let syms = GoExtractor.extract(src);
        assert!(
            syms.iter()
                .any(|s| s.name == "MaxRetries" && s.kind == SymbolKind::Const && s.is_public)
        );
        assert!(
            syms.iter()
                .any(|s| s.name == "Store" && s.kind == SymbolKind::Interface && s.is_public)
        );
        assert!(
            syms.iter()
                .any(|s| s.name == "Ledger" && s.kind == SymbolKind::Struct && s.is_public)
        );
        assert!(syms.iter().any(|s| s.name == "Ledger.RecordEntry"
            && s.kind == SymbolKind::Method
            && s.is_public));
        assert!(
            syms.iter()
                .any(|s| s.name == "helperCheck" && s.kind == SymbolKind::Function && !s.is_public)
        );
    }
}
