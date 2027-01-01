use crate::{Symbol, SymbolExtractor, SymbolKind};

/// Pure-Rust symbol extractor for TypeScript and JavaScript source files.
#[derive(Debug, Default)]
pub struct TsExtractor;

impl SymbolExtractor for TsExtractor {
    fn extensions(&self) -> &'static [&'static str] {
        &["ts", "tsx", "js", "jsx", "mjs"]
    }

    fn extract(&self, source: &str) -> Vec<Symbol> {
        let lines: Vec<&str> = source.lines().collect();
        let cleaned = strip_ts_comments_and_strings(&lines);
        let mut symbols = Vec::new();
        let mut class_stack: Vec<(String, usize)> = Vec::new();
        let mut depth: usize = 0;

        for i in 0..lines.len() {
            while let Some(&(_, target_depth)) = class_stack.last() {
                if depth < target_depth {
                    class_stack.pop();
                } else {
                    break;
                }
            }

            let trimmed = cleaned[i].trim();
            if !trimmed.is_empty() {
                let (header, header_end, has_brace) = collect_ts_header(&cleaned, i);
                let header_trim = header.trim();

                if let Some((class_name, class_depth)) = class_stack.last().cloned() {
                    if depth == class_depth
                        && let Some((method_name, is_pub)) = parse_class_method(header_trim)
                    {
                        let end_line = if has_brace {
                            find_block_end(&cleaned, i, depth)
                        } else {
                            header_end + 1
                        };
                        symbols.push(Symbol {
                            name: format!("{class_name}.{method_name}"),
                            kind: SymbolKind::Method,
                            start_line: i + 1,
                            end_line,
                            signature: normalize_sig(&collect_raw(&lines, i, header_end)),
                            is_public: is_pub,
                        });
                    }
                } else if depth == 0
                    && let Some((kind, name, is_pub)) = parse_top_level_ts(header_trim)
                {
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
                    if kind == SymbolKind::Class && has_brace {
                        class_stack.push((name, depth + 1));
                    }
                }
            }

            depth = apply_braces(depth, &cleaned[i]);
        }

        symbols
    }
}

fn strip_ts_comments_and_strings(lines: &[&str]) -> Vec<String> {
    let mut out = Vec::with_capacity(lines.len());
    let mut in_block = false;
    let mut in_template = false;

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
            if in_template {
                if c == '\\' {
                    i += 2;
                    continue;
                }
                if c == '`' {
                    in_template = false;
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
            if c == '"' || c == '\'' {
                let quote = c;
                buf.push(quote);
                i += 1;
                while i < chars.len() {
                    if chars[i] == '\\' {
                        i += 2;
                        continue;
                    }
                    if chars[i] == quote {
                        buf.push(quote);
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
            if c == '`' {
                in_template = true;
                buf.push('`');
                i += 1;
                continue;
            }
            buf.push(c);
            i += 1;
        }
        out.push(buf);
    }
    out
}

fn collect_ts_header(cleaned: &[String], start: usize) -> (String, usize, bool) {
    let mut combined = String::new();
    let max_look = (start + 10).min(cleaned.len());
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
    let cut = raw
        .split('{')
        .next()
        .unwrap_or(raw)
        .trim_end_matches(';')
        .trim();
    cut.split_whitespace().collect::<Vec<_>>().join(" ")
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

fn parse_top_level_ts(header: &str) -> Option<(SymbolKind, String, bool)> {
    let mut rest = header.trim_start();
    let mut is_pub = false;

    if let Some(r) = rest
        .strip_prefix("export")
        .filter(|r| r.starts_with(char::is_whitespace))
    {
        is_pub = true;
        rest = r.trim_start();
    }
    if let Some(r) = rest
        .strip_prefix("default")
        .filter(|r| r.starts_with(char::is_whitespace))
    {
        rest = r.trim_start();
    }
    if let Some(r) = rest
        .strip_prefix("declare")
        .filter(|r| r.starts_with(char::is_whitespace))
    {
        rest = r.trim_start();
    }
    if let Some(r) = rest
        .strip_prefix("abstract")
        .filter(|r| r.starts_with(char::is_whitespace))
    {
        rest = r.trim_start();
    }
    if let Some(r) = rest
        .strip_prefix("async")
        .filter(|r| r.starts_with(char::is_whitespace))
    {
        rest = r.trim_start();
    }

    if let Some(r) = rest
        .strip_prefix("function")
        .filter(|r| r.starts_with(char::is_whitespace))
    {
        return first_ident(r).map(|n| (SymbolKind::Function, n, is_pub));
    }
    if let Some(r) = rest
        .strip_prefix("class")
        .filter(|r| r.starts_with(char::is_whitespace))
    {
        return first_ident(r).map(|n| (SymbolKind::Class, n, is_pub));
    }
    if let Some(r) = rest
        .strip_prefix("interface")
        .filter(|r| r.starts_with(char::is_whitespace))
    {
        return first_ident(r).map(|n| (SymbolKind::Interface, n, is_pub));
    }
    if let Some(r) = rest
        .strip_prefix("type")
        .filter(|r| r.starts_with(char::is_whitespace))
    {
        return first_ident(r).map(|n| (SymbolKind::TypeAlias, n, is_pub));
    }
    if let Some(r) = rest
        .strip_prefix("const enum")
        .filter(|r| r.starts_with(char::is_whitespace))
    {
        return first_ident(r).map(|n| (SymbolKind::Enum, n, is_pub));
    }
    if let Some(r) = rest
        .strip_prefix("enum")
        .filter(|r| r.starts_with(char::is_whitespace))
    {
        return first_ident(r).map(|n| (SymbolKind::Enum, n, is_pub));
    }
    if let Some(r) = rest
        .strip_prefix("const")
        .filter(|r| r.starts_with(char::is_whitespace))
        && header.contains("=>")
    {
        return first_ident(r).map(|n| (SymbolKind::Function, n, is_pub));
    }

    None
}

fn parse_class_method(header: &str) -> Option<(String, bool)> {
    const KEYWORDS: &[&str] = &[
        "if", "for", "while", "switch", "catch", "return", "throw", "else", "try", "new",
    ];
    let mut rest = header.trim_start();
    let mut is_pub = true;

    loop {
        if let Some(r) = rest
            .strip_prefix("public")
            .filter(|r| r.starts_with(char::is_whitespace))
        {
            rest = r.trim_start();
        } else if let Some(r) = rest
            .strip_prefix("private")
            .filter(|r| r.starts_with(char::is_whitespace))
        {
            is_pub = false;
            rest = r.trim_start();
        } else if let Some(r) = rest
            .strip_prefix("protected")
            .filter(|r| r.starts_with(char::is_whitespace))
        {
            is_pub = false;
            rest = r.trim_start();
        } else if let Some(r) = rest
            .strip_prefix("static")
            .filter(|r| r.starts_with(char::is_whitespace))
        {
            rest = r.trim_start();
        } else if let Some(r) = rest
            .strip_prefix("async")
            .filter(|r| r.starts_with(char::is_whitespace))
        {
            rest = r.trim_start();
        } else if let Some(r) = rest
            .strip_prefix("readonly")
            .filter(|r| r.starts_with(char::is_whitespace))
        {
            rest = r.trim_start();
        } else if let Some(r) = rest
            .strip_prefix("override")
            .filter(|r| r.starts_with(char::is_whitespace))
        {
            rest = r.trim_start();
        } else {
            break;
        }
    }

    if let Some(r) = rest.strip_prefix('#') {
        is_pub = false;
        rest = r;
    }

    let name = first_ident(rest)?;
    if KEYWORDS.contains(&name.as_str()) {
        return None;
    }
    let after_name = rest[name.len()..].trim_start();
    if after_name.starts_with('(') || after_name.starts_with('<') {
        Some((name, is_pub))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_exported_and_private_functions() {
        let src = r#"
export async function verifySession(token: string): Promise<boolean> {
  return token.length > 0;
}

function internalHelper(x: number) {
  return x * 2;
}
"#;
        let syms = TsExtractor.extract(src);
        assert_eq!(syms.len(), 2);
        assert_eq!(syms[0].name, "verifySession");
        assert_eq!(syms[0].kind, SymbolKind::Function);
        assert!(syms[0].is_public);
        assert_eq!(syms[1].name, "internalHelper");
        assert!(!syms[1].is_public);
    }

    #[test]
    fn extracts_arrow_functions() {
        let src = r#"
export const computeHash = async (input: string): Promise<string> => {
  return input;
};
"#;
        let syms = TsExtractor.extract(src);
        assert_eq!(syms.len(), 1);
        assert_eq!(syms[0].name, "computeHash");
        assert_eq!(syms[0].kind, SymbolKind::Function);
        assert!(syms[0].is_public);
    }

    #[test]
    fn extracts_interfaces_types_and_enums() {
        let src = r#"
export interface Session {
  userId: string;
}
export type Role = "admin" | "member";
export enum Status {
  Active,
  Closed,
}
"#;
        let syms = TsExtractor.extract(src);
        assert!(
            syms.iter()
                .any(|s| s.name == "Session" && s.kind == SymbolKind::Interface)
        );
        assert!(
            syms.iter()
                .any(|s| s.name == "Role" && s.kind == SymbolKind::TypeAlias)
        );
        assert!(
            syms.iter()
                .any(|s| s.name == "Status" && s.kind == SymbolKind::Enum)
        );
    }

    #[test]
    fn extracts_classes_and_qualified_methods() {
        let src = r#"
export class AuthService {
  async verify(token: string): Promise<boolean> {
    if (!token) {
      return false;
    }
    return true;
  }

  private sign(payload: string): string {
    return payload;
  }
}
"#;
        let syms = TsExtractor.extract(src);
        assert!(
            syms.iter()
                .any(|s| s.name == "AuthService" && s.kind == SymbolKind::Class && s.is_public)
        );
        assert!(syms.iter().any(|s| s.name == "AuthService.verify"
            && s.kind == SymbolKind::Method
            && s.is_public));
        assert!(
            syms.iter().any(|s| s.name == "AuthService.sign"
                && s.kind == SymbolKind::Method
                && !s.is_public)
        );
    }

    #[test]
    fn handles_comments_and_template_strings() {
        let src = r#"
export function render() {
  // comment with }
  const s = `template { with } braces`;
  return s;
}

export function second() {
  return 1;
}
"#;
        let syms = TsExtractor.extract(src);
        assert_eq!(syms.len(), 2);
        assert_eq!(syms[0].name, "render");
        assert_eq!(syms[0].end_line, 6);
        assert_eq!(syms[1].name, "second");
        assert_eq!(syms[1].start_line, 8);
    }
}
