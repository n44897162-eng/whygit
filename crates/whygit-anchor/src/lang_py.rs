use crate::{Symbol, SymbolExtractor, SymbolKind};

/// Pure-Rust indentation-aware symbol extractor for Python source files.
#[derive(Debug, Default)]
pub struct PyExtractor;

impl SymbolExtractor for PyExtractor {
    fn extensions(&self) -> &'static [&'static str] {
        &["py"]
    }

    fn extract(&self, source: &str) -> Vec<Symbol> {
        let lines: Vec<&str> = source.lines().collect();
        let in_docstring = mark_docstring_lines(&lines);
        let mut symbols: Vec<Symbol> = Vec::new();
        let mut class_stack: Vec<(String, usize)> = Vec::new();

        for i in 0..lines.len() {
            if in_docstring[i] {
                continue;
            }
            let raw = lines[i];
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('@') {
                continue;
            }

            let indent = leading_indent(raw);
            while let Some(&(_, class_indent)) = class_stack.last() {
                if indent <= class_indent {
                    class_stack.pop();
                } else {
                    break;
                }
            }

            if let Some(class_name) = parse_py_class(trimmed) {
                let header_end = find_py_header_end(&lines, i);
                let end_line = find_py_block_end(&lines, &in_docstring, header_end, indent);
                let is_public = !class_name.starts_with('_');
                symbols.push(Symbol {
                    name: class_name.clone(),
                    kind: SymbolKind::Class,
                    start_line: i + 1,
                    end_line,
                    signature: normalize_py_sig(&lines[i..=header_end]),
                    is_public,
                });
                class_stack.push((class_name, indent));
            } else if let Some(fn_name) = parse_py_def(trimmed) {
                let header_end = find_py_header_end(&lines, i);
                let end_line = find_py_block_end(&lines, &in_docstring, header_end, indent);
                let is_public = !fn_name.starts_with('_');
                let (kind, full_name) = match class_stack.last() {
                    Some((cls, cls_indent)) if indent > *cls_indent => {
                        (SymbolKind::Method, format!("{cls}.{fn_name}"))
                    }
                    _ => (SymbolKind::Function, fn_name),
                };
                symbols.push(Symbol {
                    name: full_name,
                    kind,
                    start_line: i + 1,
                    end_line,
                    signature: normalize_py_sig(&lines[i..=header_end]),
                    is_public,
                });
            }
        }

        symbols
    }
}

fn leading_indent(line: &str) -> usize {
    line.chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum()
}

fn mark_docstring_lines(lines: &[&str]) -> Vec<bool> {
    let mut masked = vec![false; lines.len()];
    let mut active_delim: Option<&'static str> = None;

    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if let Some(delim) = active_delim {
            masked[idx] = true;
            if trimmed.contains(delim) {
                active_delim = None;
            }
            continue;
        }

        for delim in ["\"\"\"", "'''"] {
            if let Some(pos) = trimmed.find(delim) {
                // Ignore if preceded by `#`
                if let Some(hash) = trimmed.find('#')
                    && hash < pos
                {
                    continue;
                }
                let after = &trimmed[pos + 3..];
                if !after.contains(delim) {
                    masked[idx] = true;
                    active_delim = Some(delim);
                }
                break;
            }
        }
    }

    masked
}

fn first_ident(s: &str) -> Option<String> {
    let s = s.trim_start();
    let ident: String = s
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if ident.is_empty() { None } else { Some(ident) }
}

fn parse_py_class(trimmed: &str) -> Option<String> {
    let rest = trimmed
        .strip_prefix("class")
        .filter(|r| r.starts_with(char::is_whitespace))?;
    first_ident(rest)
}

fn parse_py_def(trimmed: &str) -> Option<String> {
    let rest = if let Some(r) = trimmed
        .strip_prefix("async")
        .filter(|r| r.starts_with(char::is_whitespace))
    {
        r.trim_start()
    } else {
        trimmed
    };
    let rest = rest
        .strip_prefix("def")
        .filter(|r| r.starts_with(char::is_whitespace))?;
    first_ident(rest)
}

fn find_py_header_end(lines: &[&str], start: usize) -> usize {
    let mut paren_depth: i32 = 0;
    for (idx, line) in lines.iter().enumerate().skip(start) {
        let mut in_single = false;
        let mut in_double = false;
        let mut escaped = false;
        let mut last_non_ws = None;

        for ch in line.chars() {
            if escaped {
                escaped = false;
                continue;
            }
            if in_single {
                if ch == '\\' {
                    escaped = true;
                } else if ch == '\'' {
                    in_single = false;
                }
                continue;
            }
            if in_double {
                if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    in_double = false;
                }
                continue;
            }
            match ch {
                '#' => break,
                '\'' => {
                    in_single = true;
                    last_non_ws = Some(ch);
                }
                '"' => {
                    in_double = true;
                    last_non_ws = Some(ch);
                }
                '(' | '[' | '{' => {
                    paren_depth += 1;
                    last_non_ws = Some(ch);
                }
                ')' | ']' | '}' => {
                    paren_depth -= 1;
                    last_non_ws = Some(ch);
                }
                c if !c.is_whitespace() => {
                    last_non_ws = Some(c);
                }
                _ => {}
            }
        }

        if paren_depth <= 0 && last_non_ws == Some(':') {
            return idx;
        }
    }
    start
}

fn normalize_py_sig(header_lines: &[&str]) -> String {
    header_lines
        .iter()
        .map(|l| l.trim())
        .collect::<Vec<_>>()
        .join(" ")
        .trim_end_matches(':')
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn find_py_block_end(
    lines: &[&str],
    in_docstring: &[bool],
    header_end: usize,
    base_indent: usize,
) -> usize {
    let mut last_body = header_end + 1;
    for idx in (header_end + 1)..lines.len() {
        let trimmed = lines[idx].trim();
        if trimmed.is_empty() {
            continue;
        }
        if in_docstring[idx] {
            last_body = idx + 1;
            continue;
        }
        if trimmed.starts_with('#') {
            if leading_indent(lines[idx]) > base_indent {
                last_body = idx + 1;
            }
            continue;
        }
        let ind = leading_indent(lines[idx]);
        if ind > base_indent {
            last_body = idx + 1;
        } else {
            break;
        }
    }
    last_body
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_top_level_def_and_async_def() {
        let src = r#"
def find_user(email: str):
    return email.lower()

async def fetch_profile(user_id: int):
    return {"id": user_id}
"#;
        let syms = PyExtractor.extract(src);
        assert_eq!(syms.len(), 2);
        assert_eq!(syms[0].name, "find_user");
        assert_eq!(syms[0].kind, SymbolKind::Function);
        assert!(syms[0].is_public);
        assert_eq!(syms[1].name, "fetch_profile");
        assert_eq!(syms[1].kind, SymbolKind::Function);
    }

    #[test]
    fn extracts_class_and_methods_with_visibility() {
        let src = r#"
class UserRepo:
    def get(self, uid: int):
        return uid

    def _internal(self):
        return None
"#;
        let syms = PyExtractor.extract(src);
        assert!(
            syms.iter()
                .any(|s| s.name == "UserRepo" && s.kind == SymbolKind::Class && s.is_public)
        );
        assert!(
            syms.iter()
                .any(|s| s.name == "UserRepo.get" && s.kind == SymbolKind::Method && s.is_public)
        );
        assert!(syms.iter().any(|s| s.name == "UserRepo._internal"
            && s.kind == SymbolKind::Method
            && !s.is_public));
    }

    #[test]
    fn computes_accurate_indentation_end_lines() {
        let src = r#"def first():
    x = 1
    if x > 0:
        return x

def second():
    return 2
"#;
        let syms = PyExtractor.extract(src);
        assert_eq!(syms.len(), 2);
        assert_eq!(syms[0].start_line, 1);
        assert_eq!(syms[0].end_line, 4);
        assert_eq!(syms[1].start_line, 6);
        assert_eq!(syms[1].end_line, 7);
    }

    #[test]
    fn handles_decorators() {
        let src = r#"
class Factory:
    @staticmethod
    def build():
        return Factory()
"#;
        let syms = PyExtractor.extract(src);
        assert!(
            syms.iter()
                .any(|s| s.name == "Factory.build" && s.kind == SymbolKind::Method)
        );
    }

    #[test]
    fn ignores_def_inside_triple_quoted_docstrings() {
        let src = r#"
def real_func():
    """
    Example:
    def fake_func():
        pass
    """
    return True
"#;
        let syms = PyExtractor.extract(src);
        assert_eq!(syms.len(), 1);
        assert_eq!(syms[0].name, "real_func");
        assert_eq!(syms[0].end_line, 8);
    }

    #[test]
    fn handles_multiline_def_signature_and_body() {
        let src = r#"class LedgerService:
    @classmethod
    def post_entry(
        cls,
        ledger_id: str,
        amount_cents: int,
    ) -> str:
        """Docstring with def fake(): pass"""
        return f"{ledger_id}:{amount_cents}"

    @staticmethod
    def debug_entry() -> None:
        print("decoy")
"#;
        let syms = PyExtractor.extract(src);
        let post = syms
            .iter()
            .find(|s| s.name == "LedgerService.post_entry")
            .expect("LedgerService.post_entry should be extracted");
        assert_eq!(post.start_line, 3);
        assert_eq!(post.end_line, 9);
    }
}
