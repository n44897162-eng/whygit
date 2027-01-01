use tree_sitter::{Language, Node, Parser};

use crate::{Symbol, SymbolExtractor, SymbolKind};

fn node_text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    source.get(node.byte_range()).unwrap_or("")
}

fn normalized_header(node: Node<'_>, source: &str) -> String {
    let raw = node_text(node, source);
    let head = raw
        .split('{')
        .next()
        .unwrap_or(raw)
        .lines()
        .next()
        .unwrap_or("")
        .trim_end_matches([':', ';'])
        .trim();
    head.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn strip_generics(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0usize;
    for ch in s.chars() {
        match ch {
            '<' => depth += 1,
            '>' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out
}

fn parse_tree(lang: Language, source: &str) -> Option<tree_sitter::Tree> {
    let mut parser = Parser::new();
    parser.set_language(&lang).ok()?;
    parser.parse(source, None)
}

/// Tree-sitter AST backed symbol extractor for Rust (`.rs`).
#[derive(Debug, Default)]
pub struct TreeSitterRustExtractor;

impl SymbolExtractor for TreeSitterRustExtractor {
    fn extensions(&self) -> &'static [&'static str] {
        &["rs"]
    }

    fn extract(&self, source: &str) -> Vec<Symbol> {
        let Some(tree) = parse_tree(tree_sitter_rust::LANGUAGE.into(), source) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        walk_rust(tree.root_node(), source, None, &mut out);
        out
    }
}

fn rust_is_public(node: Node<'_>, source: &str) -> bool {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "visibility_modifier" {
            return node_text(child, source).starts_with("pub");
        }
    }
    false
}

fn walk_rust(node: Node<'_>, source: &str, impl_owner: Option<&str>, out: &mut Vec<Symbol>) {
    let kind = node.kind();
    let start_line = node.start_position().row + 1;
    let end_line = node.end_position().row + 1;

    match kind {
        "function_item" => {
            if let Some(name_node) = node.child_by_field_name("name") {
                let bare = node_text(name_node, source).trim().to_string();
                if !bare.is_empty() {
                    let (sym_kind, full_name) = match impl_owner {
                        Some(owner) => (SymbolKind::Method, format!("{owner}::{bare}")),
                        None => (SymbolKind::Function, bare),
                    };
                    out.push(Symbol {
                        name: full_name,
                        kind: sym_kind,
                        start_line,
                        end_line,
                        signature: normalized_header(node, source),
                        is_public: rust_is_public(node, source),
                    });
                }
            }
            return;
        }
        "struct_item" | "enum_item" | "trait_item" | "type_item" | "const_item" | "mod_item" => {
            if let Some(name_node) = node.child_by_field_name("name") {
                let name = node_text(name_node, source).trim().to_string();
                let sym_kind = match kind {
                    "struct_item" => SymbolKind::Struct,
                    "enum_item" => SymbolKind::Enum,
                    "trait_item" => SymbolKind::Trait,
                    "type_item" => SymbolKind::TypeAlias,
                    "const_item" => SymbolKind::Const,
                    _ => SymbolKind::Module,
                };
                out.push(Symbol {
                    name,
                    kind: sym_kind,
                    start_line,
                    end_line,
                    signature: normalized_header(node, source),
                    is_public: rust_is_public(node, source),
                });
            }
            if kind == "mod_item" {
                let mut cursor = node.walk();
                for child in node.children(&mut cursor) {
                    walk_rust(child, source, None, out);
                }
            }
            return;
        }
        "impl_item" => {
            let owner = node
                .child_by_field_name("type")
                .map(|n| {
                    let raw = strip_generics(node_text(n, source));
                    raw.trim()
                        .rsplit("::")
                        .next()
                        .unwrap_or(raw.trim())
                        .to_string()
                })
                .filter(|s| !s.is_empty());
            if let Some(ref ty) = owner {
                out.push(Symbol {
                    name: ty.clone(),
                    kind: SymbolKind::Impl,
                    start_line,
                    end_line,
                    signature: normalized_header(node, source),
                    is_public: false,
                });
            }
            if let Some(body) = node.child_by_field_name("body") {
                let mut cursor = body.walk();
                for child in body.children(&mut cursor) {
                    walk_rust(child, source, owner.as_deref(), out);
                }
            }
            return;
        }
        _ => {}
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk_rust(child, source, impl_owner, out);
    }
}

/// Tree-sitter AST backed symbol extractor for TypeScript & JavaScript.
#[derive(Debug, Default)]
pub struct TreeSitterTsExtractor;

impl SymbolExtractor for TreeSitterTsExtractor {
    fn extensions(&self) -> &'static [&'static str] {
        &["ts", "tsx", "js", "jsx", "mjs"]
    }

    fn extract(&self, source: &str) -> Vec<Symbol> {
        let Some(tree) = parse_tree(tree_sitter_typescript::LANGUAGE_TSX.into(), source) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        walk_ts(tree.root_node(), source, None, false, &mut out);
        out
    }
}

fn walk_ts(
    node: Node<'_>,
    source: &str,
    class_owner: Option<&str>,
    exported: bool,
    out: &mut Vec<Symbol>,
) {
    let kind = node.kind();
    let start_line = node.start_position().row + 1;
    let end_line = node.end_position().row + 1;

    match kind {
        "export_statement" => {
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                walk_ts(child, source, class_owner, true, out);
            }
            return;
        }
        "function_declaration" => {
            if let Some(name_node) = node.child_by_field_name("name") {
                let name = node_text(name_node, source).trim().to_string();
                if !name.is_empty() {
                    out.push(Symbol {
                        name,
                        kind: SymbolKind::Function,
                        start_line,
                        end_line,
                        signature: normalized_header(node, source),
                        is_public: exported,
                    });
                }
            }
            return;
        }
        "lexical_declaration" | "variable_declaration" => {
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if child.kind() == "variable_declarator"
                    && let (Some(name_node), Some(val_node)) = (
                        child.child_by_field_name("name"),
                        child.child_by_field_name("value"),
                    )
                    && matches!(val_node.kind(), "arrow_function" | "function_expression")
                {
                    let name = node_text(name_node, source).trim().to_string();
                    if !name.is_empty() {
                        out.push(Symbol {
                            name,
                            kind: SymbolKind::Function,
                            start_line,
                            end_line,
                            signature: normalized_header(node, source),
                            is_public: exported,
                        });
                    }
                }
            }
            return;
        }
        "interface_declaration" | "type_alias_declaration" | "enum_declaration" => {
            if let Some(name_node) = node.child_by_field_name("name") {
                let name = node_text(name_node, source).trim().to_string();
                let sym_kind = match kind {
                    "interface_declaration" => SymbolKind::Interface,
                    "type_alias_declaration" => SymbolKind::TypeAlias,
                    _ => SymbolKind::Enum,
                };
                out.push(Symbol {
                    name,
                    kind: sym_kind,
                    start_line,
                    end_line,
                    signature: normalized_header(node, source),
                    is_public: exported,
                });
            }
            return;
        }
        "class_declaration" | "abstract_class_declaration" => {
            let cls = node
                .child_by_field_name("name")
                .map(|n| node_text(n, source).trim().to_string())
                .filter(|s| !s.is_empty());
            if let Some(ref cls_name) = cls {
                out.push(Symbol {
                    name: cls_name.clone(),
                    kind: SymbolKind::Class,
                    start_line,
                    end_line,
                    signature: normalized_header(node, source),
                    is_public: exported,
                });
            }
            if let Some(body) = node.child_by_field_name("body") {
                let mut cursor = body.walk();
                for child in body.children(&mut cursor) {
                    walk_ts(child, source, cls.as_deref(), false, out);
                }
            }
            return;
        }
        "method_definition" => {
            if let (Some(owner), Some(name_node)) = (class_owner, node.child_by_field_name("name"))
            {
                let raw_name = node_text(name_node, source).trim().to_string();
                let txt = node_text(node, source);
                let is_pub = !txt.starts_with("private ")
                    && !txt.starts_with("protected ")
                    && !raw_name.starts_with('#');
                let clean = raw_name.trim_start_matches('#');
                if !clean.is_empty() {
                    out.push(Symbol {
                        name: format!("{owner}.{clean}"),
                        kind: SymbolKind::Method,
                        start_line,
                        end_line,
                        signature: normalized_header(node, source),
                        is_public: is_pub,
                    });
                }
            }
            return;
        }
        _ => {}
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk_ts(child, source, class_owner, false, out);
    }
}

/// Tree-sitter AST backed symbol extractor for Python (`.py`).
#[derive(Debug, Default)]
pub struct TreeSitterPyExtractor;

impl SymbolExtractor for TreeSitterPyExtractor {
    fn extensions(&self) -> &'static [&'static str] {
        &["py"]
    }

    fn extract(&self, source: &str) -> Vec<Symbol> {
        let Some(tree) = parse_tree(tree_sitter_python::LANGUAGE.into(), source) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        walk_py(tree.root_node(), source, None, &mut out);
        out
    }
}

fn walk_py(node: Node<'_>, source: &str, class_owner: Option<&str>, out: &mut Vec<Symbol>) {
    let kind = node.kind();
    let start_line = node.start_position().row + 1;
    let end_line = node.end_position().row + 1;

    match kind {
        "decorated_definition" => {
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if matches!(child.kind(), "function_definition" | "class_definition") {
                    walk_py(child, source, class_owner, out);
                }
            }
            return;
        }
        "class_definition" => {
            let cls = node
                .child_by_field_name("name")
                .map(|n| node_text(n, source).trim().to_string())
                .filter(|s| !s.is_empty());
            if let Some(ref cls_name) = cls {
                out.push(Symbol {
                    name: cls_name.clone(),
                    kind: SymbolKind::Class,
                    start_line,
                    end_line,
                    signature: normalized_header(node, source),
                    is_public: !cls_name.starts_with('_'),
                });
            }
            if let Some(body) = node.child_by_field_name("body") {
                let mut cursor = body.walk();
                for child in body.children(&mut cursor) {
                    walk_py(child, source, cls.as_deref(), out);
                }
            }
            return;
        }
        "function_definition" => {
            if let Some(name_node) = node.child_by_field_name("name") {
                let bare = node_text(name_node, source).trim().to_string();
                if !bare.is_empty() {
                    let is_pub = !bare.starts_with('_');
                    let (sym_kind, full_name) = match class_owner {
                        Some(owner) => (SymbolKind::Method, format!("{owner}.{bare}")),
                        None => (SymbolKind::Function, bare),
                    };
                    out.push(Symbol {
                        name: full_name,
                        kind: sym_kind,
                        start_line,
                        end_line,
                        signature: normalized_header(node, source),
                        is_public: is_pub,
                    });
                }
            }
            return;
        }
        _ => {}
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk_py(child, source, class_owner, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_sitter_rust_handles_raw_strings_and_impl_methods() {
        let src = r####"
pub struct Vault;

impl Vault {
    pub fn store(&self) -> &'static str {
        let decoy = r#"
            pub fn fake_inside_raw_string() {}
        "#;
        decoy
    }
}
"####;
        let syms = TreeSitterRustExtractor.extract(src);
        assert!(
            syms.iter()
                .any(|s| s.name == "Vault" && s.kind == SymbolKind::Struct)
        );
        assert!(
            syms.iter()
                .any(|s| s.name == "Vault::store" && s.kind == SymbolKind::Method)
        );
        assert!(
            !syms.iter().any(|s| s.name == "fake_inside_raw_string"),
            "Tree-sitter AST must never extract fake symbols inside raw string literals"
        );
    }

    #[test]
    fn tree_sitter_ts_and_py_extract_cleanly() {
        let ts = "export class Api {\n  async fetchUser(id: string) { return id; }\n}\nexport const helper = (x: number) => x + 1;\n";
        let ts_syms = TreeSitterTsExtractor.extract(ts);
        assert!(
            ts_syms
                .iter()
                .any(|s| s.name == "Api" && s.kind == SymbolKind::Class)
        );
        assert!(
            ts_syms
                .iter()
                .any(|s| s.name == "Api.fetchUser" && s.kind == SymbolKind::Method)
        );
        assert!(
            ts_syms
                .iter()
                .any(|s| s.name == "helper" && s.kind == SymbolKind::Function)
        );

        let py = "class Repo:\n    def load(self, x):\n        '''\n        def fake(): pass\n        '''\n        return x\n";
        let py_syms = TreeSitterPyExtractor.extract(py);
        assert!(
            py_syms
                .iter()
                .any(|s| s.name == "Repo" && s.kind == SymbolKind::Class)
        );
        assert!(
            py_syms
                .iter()
                .any(|s| s.name == "Repo.load" && s.kind == SymbolKind::Method)
        );
        assert!(!py_syms.iter().any(|s| s.name == "fake"));
    }
}
