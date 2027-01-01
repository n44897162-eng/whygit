use crate::{Symbol, SymbolExtractor, SymbolKind};

/// Pure-Rust symbol extractor for C# source files (`.cs`).
#[derive(Debug, Default)]
pub struct CSharpExtractor;

impl SymbolExtractor for CSharpExtractor {
    fn extensions(&self) -> &'static [&'static str] {
        &["cs"]
    }

    fn extract(&self, source: &str) -> Vec<Symbol> {
        let lines: Vec<&str> = source.lines().collect();
        let cleaned = strip_cs_comments(&lines);
        let mut symbols = Vec::new();
        // (type_name, body_depth, end_line_1based)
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
                && !trimmed.starts_with('[')
                && !trimmed.starts_with("using ")
                && !trimmed.starts_with("namespace ")
            {
                let (header, header_end, has_brace) = collect_header(&cleaned, i);
                let h = header.trim();

                if let Some((kind, name, is_pub)) = parse_cs_type(h) {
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
                    && let Some((method_name, is_pub)) = parse_cs_method(h)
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

fn strip_cs_comments(lines: &[&str]) -> Vec<String> {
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
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if ident.is_empty() { None } else { Some(ident) }
}

fn parse_cs_type(header: &str) -> Option<(SymbolKind, String, bool)> {
    let tokens: Vec<&str> = header.split_whitespace().collect();
    let is_pub = tokens.contains(&"public");
    for (idx, &tok) in tokens.iter().enumerate() {
        let kind = match tok {
            "class" | "record" => Some(SymbolKind::Class),
            "struct" => Some(SymbolKind::Struct),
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

fn parse_cs_method(header: &str) -> Option<(String, bool)> {
    const KEYWORDS: &[&str] = &[
        "if", "for", "foreach", "while", "switch", "catch", "return", "throw", "new", "using",
        "lock",
    ];
    let before_brace = header.split('{').next()?.trim();
    if before_brace.contains("=>") && !before_brace.contains('(') {
        return None;
    }
    let open_paren = before_brace.find('(')?;
    let prefix = before_brace[..open_paren].trim();
    if prefix.contains('=') {
        return None;
    }
    let raw_name = prefix.split_whitespace().last()?;
    let clean_name = first_ident(raw_name.split('<').next().unwrap_or(raw_name))?;
    if KEYWORDS.contains(&clean_name.as_str()) {
        return None;
    }
    let is_pub = prefix.split_whitespace().any(|t| t == "public");
    Some((clean_name, is_pub))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_csharp_classes_interfaces_and_methods() {
        let src = r#"using System.Threading;
using System.Threading.Tasks;

namespace Acme.Billing;

public interface IOrderRepository {
    Task SaveAsync(string id, CancellationToken ct);
}

public class CheckoutService {
    public async Task ProcessOrderAsync(string id, CancellationToken ct) {
        await Task.Yield();
    }

    private void RecordAudit(string id) {
    }
}
"#;
        let syms = CSharpExtractor.extract(src);
        assert!(
            syms.iter()
                .any(|s| s.name == "IOrderRepository" && s.kind == SymbolKind::Interface)
        );
        assert!(
            syms.iter()
                .any(|s| s.name == "CheckoutService" && s.kind == SymbolKind::Class)
        );
        assert!(
            syms.iter()
                .any(|s| s.name == "CheckoutService.ProcessOrderAsync"
                    && s.kind == SymbolKind::Method
                    && s.is_public)
        );
        assert!(syms.iter().any(|s| s.name == "CheckoutService.RecordAudit"
            && s.kind == SymbolKind::Method
            && !s.is_public));
    }

    #[test]
    fn extracts_allman_brace_csharp_methods() {
        let src = r#"namespace Acme.Ordering;

public class OrderService
{
    public async Task<int> PlaceOrderAsync(int id)
    {
        return id;
    }
}
"#;
        let syms = CSharpExtractor.extract(src);
        assert!(
            syms.iter()
                .any(|s| s.name == "OrderService" && s.kind == SymbolKind::Class)
        );
        assert!(
            syms.iter()
                .any(|s| s.name == "OrderService.PlaceOrderAsync" && s.kind == SymbolKind::Method)
        );
    }
}
