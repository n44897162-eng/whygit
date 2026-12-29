use crate::{Symbol, SymbolExtractor, SymbolKind};

/// Pure-Rust symbol extractor supporting functions, structs, enums, traits,
/// impl blocks with qualified methods (`Type::method`), type aliases, consts, and modules.
#[derive(Debug, Default)]
pub struct RustExtractor;

impl SymbolExtractor for RustExtractor {
    fn extensions(&self) -> &'static [&'static str] {
        &["rs"]
    }

    fn extract(&self, source: &str) -> Vec<Symbol> {
        let lines: Vec<&str> = source.lines().collect();
        let cleaned = strip_comments_and_strings(&lines);
        let mut symbols = Vec::new();
        let mut impl_stack: Vec<(String, usize)> = Vec::new();
        let mut depth: usize = 0;

        let mut i = 0;
        while i < lines.len() {
            // Pop any impl block whose closing brace was passed on a previous line.
            while let Some(&(_, target_depth)) = impl_stack.last() {
                if depth < target_depth {
                    impl_stack.pop();
                } else {
                    break;
                }
            }

            let trimmed = cleaned[i].trim();
            if !trimmed.is_empty() && !trimmed.starts_with('#') {
                // Collect multi-line header until `{` or `;`
                let (header, header_end_idx, has_brace) = collect_header(&cleaned, i);
                let header_trim = header.trim();

                if let Some((kind, raw_name, is_public)) = parse_rust_decl(header_trim) {
                    let start_line = i + 1;
                    let end_line = if has_brace {
                        find_block_end(&cleaned, i, depth)
                    } else {
                        header_end_idx + 1
                    };

                    let in_impl_type = impl_stack.last().map(|(t, _)| t.as_str());
                    let (final_kind, final_name) = match (kind, in_impl_type) {
                        (SymbolKind::Function, Some(ty)) => {
                            (SymbolKind::Method, format!("{ty}::{raw_name}"))
                        }
                        _ => (kind, raw_name.clone()),
                    };

                    let signature = normalize_signature(&collect_raw_header(&lines, i, header_end_idx));

                    symbols.push(Symbol {
                        name: final_name,
                        kind: final_kind,
                        start_line,
                        end_line,
                        signature,
                        is_public,
                    });

                    if kind == SymbolKind::Impl && has_brace {
                        impl_stack.push((raw_name, depth + 1));
                    }
                }
            }

            depth = apply_braces(depth, &cleaned[i]);
            i += 1;
        }

        symbols
    }
}

fn strip_comments_and_strings(lines: &[&str]) -> Vec<String> {
    let mut out = Vec::with_capacity(lines.len());
    let mut in_block_comment = 0usize;

    for line in lines {
        let chars: Vec<char> = line.chars().collect();
        let mut buf = String::with_capacity(line.len());
        let mut idx = 0;
        while idx < chars.len() {
            let c = chars[idx];
            let next = chars.get(idx + 1).copied();

            if in_block_comment > 0 {
                if c == '/' && next == Some('*') {
                    in_block_comment += 1;
                    idx += 2;
                    continue;
                }
                if c == '*' && next == Some('/') {
                    in_block_comment -= 1;
                    idx += 2;
                    continue;
                }
                idx += 1;
                continue;
            }

            if c == '/' && next == Some('/') {
                break;
            }
            if c == '/' && next == Some('*') {
                in_block_comment += 1;
                idx += 2;
                continue;
            }
            if c == '"' {
                buf.push('"');
                idx += 1;
                while idx < chars.len() {
                    if chars[idx] == '\\' {
                        idx += 2;
                        continue;
                    }
                    if chars[idx] == '"' {
                        buf.push('"');
                        idx += 1;
                        break;
                    }
                    idx += 1;
                }
                continue;
            }
            // Char literal like `'{'` or `'\''` (distinguish from lifetime `'a`)
            if c == '\'' {
                if next == Some('\\') && chars.get(idx + 3) == Some(&'\'') {
                    buf.push_str("' '");
                    idx += 4;
                    continue;
                }
                if chars.get(idx + 2) == Some(&'\'') {
                    buf.push_str("' '");
                    idx += 3;
                    continue;
                }
            }
            buf.push(c);
            idx += 1;
        }
        out.push(buf);
    }

    out
}

fn collect_header(cleaned: &[String], start: usize) -> (String, usize, bool) {
    let mut combined = String::new();
    let max_look = (start + 12).min(cleaned.len());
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

fn collect_raw_header(lines: &[&str], start: usize, end: usize) -> String {
    let mut combined = String::new();
    for line in &lines[start..=end.min(lines.len().saturating_sub(1))] {
        let t = line.trim();
        if !combined.is_empty() {
            combined.push(' ');
        }
        combined.push_str(t);
    }
    combined
}

fn normalize_signature(raw: &str) -> String {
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

fn strip_visibility(s: &str) -> (&str, bool) {
    let s = s.trim_start();
    if let Some(rest) = s.strip_prefix("pub") {
        if rest.starts_with('(') {
            if let Some(close) = rest.find(')') {
                return (rest[close + 1..].trim_start(), true);
            }
        } else if rest.is_empty() || rest.starts_with(char::is_whitespace) {
            return (rest.trim_start(), true);
        }
    }
    (s, false)
}

fn strip_generics(s: &str) -> String {
    let mut out = String::new();
    let mut angle = 0usize;
    for ch in s.chars() {
        match ch {
            '<' => angle += 1,
            '>' => angle = angle.saturating_sub(1),
            _ if angle == 0 => out.push(ch),
            _ => {}
        }
    }
    out
}

fn first_ident(s: &str) -> Option<String> {
    let s = s.trim_start();
    let ident: String = s
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if ident.is_empty() { None } else { Some(ident) }
}

fn parse_rust_decl(header: &str) -> Option<(SymbolKind, String, bool)> {
    let (mut rest, is_pub) = strip_visibility(header);

    // Strip leading qualifiers on functions/traits/impls
    loop {
        if let Some(r) = rest.strip_prefix("async").filter(|r| r.starts_with(char::is_whitespace)) {
            rest = r.trim_start();
        } else if let Some(r) = rest.strip_prefix("unsafe").filter(|r| r.starts_with(char::is_whitespace)) {
            rest = r.trim_start();
        } else if let Some(r) = rest.strip_prefix("const").filter(|r| r.starts_with(char::is_whitespace)) {
            // Distinguish `const fn` vs `const FOO: ...`
            if r.trim_start().starts_with("fn")
                && r.trim_start()
                    .strip_prefix("fn")
                    .is_some_and(|x| x.starts_with(char::is_whitespace))
            {
                rest = r.trim_start();
            } else {
                break;
            }
        } else if let Some(r) = rest.strip_prefix("default").filter(|r| r.starts_with(char::is_whitespace)) {
            rest = r.trim_start();
        } else {
            break;
        }
    }

    if let Some(r) = rest.strip_prefix("fn").filter(|r| r.starts_with(char::is_whitespace)) {
        return first_ident(r).map(|n| (SymbolKind::Function, n, is_pub));
    }
    if let Some(r) = rest.strip_prefix("struct").filter(|r| r.starts_with(char::is_whitespace)) {
        return first_ident(r).map(|n| (SymbolKind::Struct, n, is_pub));
    }
    if let Some(r) = rest.strip_prefix("enum").filter(|r| r.starts_with(char::is_whitespace)) {
        return first_ident(r).map(|n| (SymbolKind::Enum, n, is_pub));
    }
    if let Some(r) = rest.strip_prefix("trait").filter(|r| r.starts_with(char::is_whitespace)) {
        return first_ident(r).map(|n| (SymbolKind::Trait, n, is_pub));
    }
    if let Some(r) = rest.strip_prefix("type").filter(|r| r.starts_with(char::is_whitespace)) {
        return first_ident(r).map(|n| (SymbolKind::TypeAlias, n, is_pub));
    }
    if let Some(r) = rest.strip_prefix("const").filter(|r| r.starts_with(char::is_whitespace)) {
        return first_ident(r).map(|n| (SymbolKind::Const, n, is_pub));
    }
    if let Some(r) = rest.strip_prefix("mod").filter(|r| r.starts_with(char::is_whitespace)) {
        return first_ident(r).map(|n| (SymbolKind::Module, n, is_pub));
    }
    if let Some(r) = rest.strip_prefix("impl").filter(|r| r.starts_with(char::is_whitespace) || r.starts_with('<')) {
        let head = r.split('{').next().unwrap_or(r);
        let head = head.split(" where ").next().unwrap_or(head);
        let no_gen = strip_generics(head);
        let target_part = if let Some((_, after_for)) = no_gen.rsplit_once(" for ") {
            after_for
        } else {
            &no_gen
        };
        let clean = target_part.trim().rsplit("::").next().unwrap_or(target_part.trim());
        return first_ident(clean).map(|n| (SymbolKind::Impl, n, false));
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_free_functions_and_visibility() {
        let src = r#"
pub fn public_fn(a: i32) -> i32 {
    a + 1
}

pub(crate) async fn crate_async() {
    println!("hi");
}

fn private_helper() -> bool {
    true
}
"#;
        let syms = RustExtractor.extract(src);
        assert_eq!(syms.len(), 3);
        assert_eq!(syms[0].name, "public_fn");
        assert_eq!(syms[0].kind, SymbolKind::Function);
        assert!(syms[0].is_public);
        assert_eq!(syms[0].start_line, 2);
        assert_eq!(syms[0].end_line, 4);

        assert_eq!(syms[1].name, "crate_async");
        assert!(syms[1].is_public);

        assert_eq!(syms[2].name, "private_helper");
        assert!(!syms[2].is_public);
    }

    #[test]
    fn extracts_structs_enums_traits_types_consts_mods() {
        let src = r#"
pub mod sub;
pub const MAX_SIZE: usize = 64;
pub type RecordId = String;
pub struct Unit;
pub enum Mode {
    Fast,
    Safe,
}
pub trait Guard {
    fn check(&self) -> bool;
}
"#;
        let syms = RustExtractor.extract(src);
        let names: Vec<(&str, SymbolKind)> = syms.iter().map(|s| (s.name.as_str(), s.kind)).collect();
        assert!(names.contains(&("sub", SymbolKind::Module)));
        assert!(names.contains(&("MAX_SIZE", SymbolKind::Const)));
        assert!(names.contains(&("RecordId", SymbolKind::TypeAlias)));
        assert!(names.contains(&("Unit", SymbolKind::Struct)));
        assert!(names.contains(&("Mode", SymbolKind::Enum)));
        assert!(names.contains(&("Guard", SymbolKind::Trait)));
    }

    #[test]
    fn extracts_impl_and_qualified_methods() {
        let src = r#"
pub struct IntentStore {
    root: String,
}

impl IntentStore {
    pub fn new(root: String) -> Self {
        Self { root }
    }

    fn save(&self) -> bool {
        !self.root.is_empty()
    }
}
"#;
        let syms = RustExtractor.extract(src);
        assert!(syms.iter().any(|s| s.name == "IntentStore" && s.kind == SymbolKind::Impl));
        assert!(syms.iter().any(|s| s.name == "IntentStore::new" && s.kind == SymbolKind::Method && s.is_public));
        assert!(syms.iter().any(|s| s.name == "IntentStore::save" && s.kind == SymbolKind::Method && !s.is_public));
    }

    #[test]
    fn extracts_generic_trait_impl() {
        let src = r#"
impl<T: Clone> Display for Wrapper<T> {
    fn fmt(&self) -> String {
        String::new()
    }
}
"#;
        let syms = RustExtractor.extract(src);
        assert!(syms.iter().any(|s| s.name == "Wrapper" && s.kind == SymbolKind::Impl));
        assert!(syms.iter().any(|s| s.name == "Wrapper::fmt" && s.kind == SymbolKind::Method));
    }

    #[test]
    fn ignores_braces_in_comments_and_strings() {
        let src = r#"
pub fn parser_safe() -> &'static str {
    // stray closing brace } in comment
    let ch = '}';
    let txt = "unbalanced {{{ string";
    /* block comment with } } } */
    let _ = ch;
    txt
}

pub fn after_fn() {}
"#;
        let syms = RustExtractor.extract(src);
        assert_eq!(syms.len(), 2);
        assert_eq!(syms[0].name, "parser_safe");
        assert_eq!(syms[0].start_line, 2);
        assert_eq!(syms[0].end_line, 9);
        assert_eq!(syms[1].name, "after_fn");
        assert_eq!(syms[1].start_line, 11);
    }

    #[test]
    fn handles_empty_and_comment_only_files() {
        assert!(RustExtractor.extract("").is_empty());
        assert!(RustExtractor.extract("// just a comment\n/* block */\n").is_empty());
    }
}
