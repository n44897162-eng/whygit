use crate::{Symbol, SymbolExtractor, SymbolKind};

/// Pure-Rust symbol extractor for Java source files (`.java`).
#[derive(Debug, Default)]
pub struct JavaExtractor;

impl SymbolExtractor for JavaExtractor {
    fn extensions(&self) -> &'static [&'static str] {
        &["java"]
    }

    fn extract(&self, source: &str) -> Vec<Symbol> {
        let lines: Vec<&str> = source.lines().collect();
        let cleaned = strip_c_style(&lines);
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
                && !trimmed.starts_with('@')
                && !trimmed.starts_with("package ")
                && !trimmed.starts_with("import ")
            {
                let (header, header_end, has_brace) = collect_header(&cleaned, i);
                let h = header.trim();

                if let Some((kind, name, is_pub)) = parse_java_type(h) {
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
                } else if let Some((owner, owner_depth, _)) = type_stack.last().cloned()
                    && depth == owner_depth
                    && let Some((method_name, is_pub)) = parse_java_method(h)
                {
                    let end_line = if has_brace {
                        find_block_end(&cleaned, i, depth)
                    } else {
                        header_end + 1
                    };
                    symbols.push(Symbol {
                        name: format!("{owner}.{method_name}"),
                        kind: SymbolKind::Method,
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

fn strip_c_style(lines: &[&str]) -> Vec<String> {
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
        if t.ends_with(';') {
            return (combined, start + offset, false);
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
        .trim_end_matches(';')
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
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '$')
        .collect();
    if ident.is_empty() { None } else { Some(ident) }
}

fn parse_java_type(header: &str) -> Option<(SymbolKind, String, bool)> {
    let tokens: Vec<&str> = header.split_whitespace().collect();
    let is_pub = tokens.contains(&"public");
    for (idx, &tok) in tokens.iter().enumerate() {
        let kind = match tok {
            "class" | "record" => Some(SymbolKind::Class),
            "interface" => Some(SymbolKind::Interface),
            "enum" => Some(SymbolKind::Enum),
            _ => None,
        };
        if let Some(k) = kind
            && let Some(&next) = tokens.get(idx + 1)
            && let Some(name) = first_ident(next)
        {
            return Some((k, name, is_pub));
        }
    }
    None
}

fn parse_java_method(header: &str) -> Option<(String, bool)> {
    const KEYWORDS: &[&str] = &[
        "if",
        "for",
        "while",
        "switch",
        "catch",
        "return",
        "throw",
        "new",
        "synchronized",
    ];
    let before_brace = header.split('{').next()?.trim();
    if before_brace.contains('=') {
        return None;
    }
    let open_paren = before_brace.find('(')?;
    let prefix = before_brace[..open_paren].trim();
    let method_name = prefix.split_whitespace().last()?;
    let clean_name = first_ident(method_name)?;
    if KEYWORDS.contains(&clean_name.as_str()) {
        return None;
    }
    // Must have at least a return type or visibility modifier before method name (or constructor)
    let is_pub = prefix.split_whitespace().any(|t| t == "public");
    Some((clean_name, is_pub))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_java_classes_interfaces_and_methods() {
        let src = r#"package com.acme.ledger;

public interface PaymentGateway {
    boolean charge(String token);
}

public class LedgerService {
    @Transactional
    public void transferFunds(String from, String to, long cents) {
        if (cents <= 0) {
            throw new IllegalArgumentException("invalid");
        }
    }

    private void auditLog(String entry) {
        System.out.println(entry);
    }
}
"#;
        let syms = JavaExtractor.extract(src);
        assert!(
            syms.iter()
                .any(|s| s.name == "PaymentGateway" && s.kind == SymbolKind::Interface)
        );
        assert!(
            syms.iter()
                .any(|s| s.name == "LedgerService" && s.kind == SymbolKind::Class)
        );
        assert!(syms.iter().any(|s| s.name == "LedgerService.transferFunds"
            && s.kind == SymbolKind::Method
            && s.is_public));
        assert!(syms.iter().any(|s| s.name == "LedgerService.auditLog"
            && s.kind == SymbolKind::Method
            && !s.is_public));
    }
}
