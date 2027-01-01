use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use whygit_core::SymbolAnchor;

pub mod lang_cpp;
pub mod lang_csharp;
pub mod lang_go;
pub mod lang_java;
pub mod lang_kotlin;
pub mod lang_py;
pub mod lang_rust;
pub mod lang_ts;
#[cfg(feature = "tree-sitter")]
pub mod ts_ast;

pub use lang_cpp::CppExtractor;
pub use lang_csharp::CSharpExtractor;
pub use lang_go::GoExtractor;
pub use lang_java::JavaExtractor;
pub use lang_kotlin::KotlinExtractor;
pub use lang_py::PyExtractor;
pub use lang_rust::RustExtractor;
pub use lang_ts::TsExtractor;
#[cfg(feature = "tree-sitter")]
pub use ts_ast::{TreeSitterPyExtractor, TreeSitterRustExtractor, TreeSitterTsExtractor};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolKind {
    Function,
    Method,
    Struct,
    Enum,
    Trait,
    Impl,
    Interface,
    Class,
    TypeAlias,
    Const,
    Module,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Symbol {
    /// Qualified or unqualified symbol name (e.g., "IntentStore::save" or "parse_record").
    pub name: String,
    /// Kind of code symbol.
    pub kind: SymbolKind,
    /// 1-based inclusive start line.
    pub start_line: usize,
    /// 1-based inclusive end line.
    pub end_line: usize,
    /// Normalized signature line (trimmed, single-spaced, excluding body).
    pub signature: String,
    /// Whether the symbol is publicly exported/visible.
    pub is_public: bool,
}

impl Symbol {
    /// Deterministic pure-Rust FNV-1a 64-bit structural fingerprint of this symbol's signature.
    pub fn fingerprint(&self) -> String {
        fingerprint_text(&format!("{:?}|{}", self.kind, self.signature))
    }

    /// Extract the 1-based inclusive source lines covered by this symbol.
    pub fn slice_source(&self, source: &str) -> String {
        slice_lines(source, self.start_line, self.end_line)
    }

    /// Deterministic fingerprint of this symbol's whitespace-normalized source text,
    /// with its own identifier normalized to `<SYM>` so pure symbol renames preserve
    /// the same body fingerprint while any parameter or body edit changes it.
    pub fn body_fingerprint(&self, source: &str) -> String {
        let raw = self.slice_source(source);
        let bare = self
            .name
            .rsplit("::")
            .next()
            .unwrap_or(&self.name)
            .rsplit('.')
            .next()
            .unwrap_or(&self.name);
        let anonymized = replace_first_ident(&raw, bare, "<SYM>");
        let norm = anonymized.split_whitespace().collect::<Vec<_>>().join(" ");
        fingerprint_text(&norm)
    }
}

/// Return the 1-based inclusive line slice `[start_line..=end_line]` from `source`.
pub fn slice_lines(source: &str, start_line: usize, end_line: usize) -> String {
    let lines: Vec<&str> = source.lines().collect();
    if lines.is_empty() || start_line == 0 || start_line > lines.len() {
        return String::new();
    }
    let start_idx = start_line - 1;
    let end_idx = end_line.min(lines.len()).max(start_line) - 1;
    lines[start_idx..=end_idx].join("\n")
}

/// Compute a deterministic `fnv1a64:<hex>` fingerprint with zero external dependencies.
pub fn fingerprint_text(input: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in input.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("fnv1a64:{hash:016x}")
}

/// Language-specific extractor that identifies code symbols from source text.
pub trait SymbolExtractor: Send + Sync {
    /// Supported file extensions without leading dot (e.g. `&["rs"]`).
    fn extensions(&self) -> &'static [&'static str];
    /// Extract top-level and member symbols from source text.
    fn extract(&self, source: &str) -> Vec<Symbol>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnchorHealth {
    /// File exists and (if specified) the anchored symbol was located.
    Valid,
    /// The anchored file no longer exists on disk.
    FileMissing,
    /// File exists, extractor ran, but the anchored symbol was not found (and no rename match).
    SymbolMissing,
    /// Symbol name disappeared, but a candidate with matching fingerprint or high name similarity exists.
    SymbolDrifted { candidates: Vec<String> },
    /// File exists, symbol requested, but no extractor is registered for this file extension.
    UnsupportedLanguage,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnchorCheckResult {
    pub anchor: SymbolAnchor,
    pub health: AnchorHealth,
    pub matched_symbol: Option<Symbol>,
}

/// Registry dispatching source files to language-specific `SymbolExtractor`s.
pub struct AnchorRegistry {
    extractors: Vec<Box<dyn SymbolExtractor>>,
}

impl Default for AnchorRegistry {
    fn default() -> Self {
        let mut reg = Self::new();
        #[cfg(feature = "tree-sitter")]
        {
            reg.register(Box::new(TreeSitterRustExtractor));
            reg.register(Box::new(TreeSitterTsExtractor));
            reg.register(Box::new(TreeSitterPyExtractor));
        }
        #[cfg(not(feature = "tree-sitter"))]
        {
            reg.register(Box::new(RustExtractor));
            reg.register(Box::new(TsExtractor));
            reg.register(Box::new(PyExtractor));
        }
        reg.register(Box::new(GoExtractor));
        reg.register(Box::new(JavaExtractor));
        reg.register(Box::new(CSharpExtractor));
        reg.register(Box::new(CppExtractor));
        reg.register(Box::new(KotlinExtractor));
        reg
    }
}

impl AnchorRegistry {
    /// Human-readable name of the active anchor extraction backend.
    pub fn backend_name() -> &'static str {
        #[cfg(feature = "tree-sitter")]
        {
            "tree-sitter (Rust/TS/Python) + pure-rust (Go/Java/C#/C++/Kotlin)"
        }
        #[cfg(not(feature = "tree-sitter"))]
        {
            "pure-rust (8 languages, zero C deps)"
        }
    }

    pub fn new() -> Self {
        Self {
            extractors: Vec::new(),
        }
    }

    pub fn register(&mut self, extractor: Box<dyn SymbolExtractor>) {
        self.extractors.push(extractor);
    }

    pub fn supported_extensions(&self) -> Vec<&'static str> {
        self.extractors
            .iter()
            .flat_map(|e| e.extensions().iter().copied())
            .collect()
    }

    pub fn extractor_for_ext(&self, ext: &str) -> Option<&dyn SymbolExtractor> {
        self.extractors
            .iter()
            .find(|e| e.extensions().iter().any(|x| x.eq_ignore_ascii_case(ext)))
            .map(|b| b.as_ref())
    }

    pub fn extract_file(&self, path: &Path) -> Option<Vec<Symbol>> {
        let ext = path.extension()?.to_str()?;
        let extractor = self.extractor_for_ext(ext)?;
        let content = fs::read_to_string(path).ok()?;
        Some(extractor.extract(&content))
    }

    /// Verify whether a `SymbolAnchor` still resolves cleanly inside `repo_root`,
    /// surfacing rename/drift candidates when a fingerprint matches.
    pub fn verify_anchor(&self, repo_root: &Path, anchor: &SymbolAnchor) -> AnchorCheckResult {
        let abs_path = repo_root.join(&anchor.file);
        if !abs_path.is_file() {
            return AnchorCheckResult {
                anchor: anchor.clone(),
                health: AnchorHealth::FileMissing,
                matched_symbol: None,
            };
        }

        let Some(target_sym) = anchor.symbol.as_deref() else {
            return AnchorCheckResult {
                anchor: anchor.clone(),
                health: AnchorHealth::Valid,
                matched_symbol: None,
            };
        };

        let Some(ext) = abs_path.extension().and_then(|s| s.to_str()) else {
            return AnchorCheckResult {
                anchor: anchor.clone(),
                health: AnchorHealth::UnsupportedLanguage,
                matched_symbol: None,
            };
        };

        let Some(extractor) = self.extractor_for_ext(ext) else {
            return AnchorCheckResult {
                anchor: anchor.clone(),
                health: AnchorHealth::UnsupportedLanguage,
                matched_symbol: None,
            };
        };

        let Ok(source) = fs::read_to_string(&abs_path) else {
            return AnchorCheckResult {
                anchor: anchor.clone(),
                health: AnchorHealth::FileMissing,
                matched_symbol: None,
            };
        };

        let symbols = extractor.extract(&source);
        let found = symbols.iter().find(|s| {
            s.name == target_sym
                || s.name.ends_with(&format!("::{target_sym}"))
                || s.name.ends_with(&format!(".{target_sym}"))
        });

        if let Some(sym) = found {
            return AnchorCheckResult {
                anchor: anchor.clone(),
                health: AnchorHealth::Valid,
                matched_symbol: Some(sym.clone()),
            };
        }

        // Check if an existing symbol matches the stored signature or body fingerprint (exact rename detection)
        let mut candidates = Vec::new();
        if let Some(expected_fp) = anchor.fingerprint.as_deref() {
            for s in &symbols {
                if s.fingerprint() == expected_fp {
                    candidates.push(s.name.clone());
                }
            }
        }
        if candidates.is_empty()
            && let Some(expected_body_fp) = anchor.body_fingerprint.as_deref()
        {
            for s in &symbols {
                if s.body_fingerprint(&source) == expected_body_fp {
                    candidates.push(s.name.clone());
                }
            }
        }
        // Fallback: token overlap similarity on symbol bare name (>= 60% shared tokens)
        if candidates.is_empty() {
            let target_tokens = split_ident_tokens(target_sym);
            if target_tokens.len() >= 2 {
                for s in &symbols {
                    let sym_tokens = split_ident_tokens(&s.name);
                    let overlap = target_tokens
                        .iter()
                        .filter(|t| sym_tokens.contains(t))
                        .count();
                    let denom = target_tokens.len().max(sym_tokens.len());
                    if denom > 0 && overlap * 10 >= denom * 6 {
                        candidates.push(s.name.clone());
                    }
                }
            }
        }

        if !candidates.is_empty() {
            AnchorCheckResult {
                anchor: anchor.clone(),
                health: AnchorHealth::SymbolDrifted { candidates },
                matched_symbol: None,
            }
        } else {
            AnchorCheckResult {
                anchor: anchor.clone(),
                health: AnchorHealth::SymbolMissing,
                matched_symbol: None,
            }
        }
    }
}

fn split_ident_tokens(name: &str) -> Vec<String> {
    let bare = name
        .rsplit("::")
        .next()
        .unwrap_or(name)
        .rsplit('.')
        .next()
        .unwrap_or(name);
    let mut tokens = Vec::new();
    let mut cur = String::new();
    for ch in bare.chars() {
        if ch == '_' || ch == '-' {
            if !cur.is_empty() {
                tokens.push(cur.to_ascii_lowercase());
                cur.clear();
            }
        } else if ch.is_ascii_uppercase() && !cur.is_empty() {
            tokens.push(cur.to_ascii_lowercase());
            cur.clear();
            cur.push(ch);
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        tokens.push(cur.to_ascii_lowercase());
    }
    tokens
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn replace_first_ident(haystack: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return haystack.to_string();
    }
    let bytes = haystack.as_bytes();
    let nlen = needle.len();
    let mut start = 0;
    while let Some(rel) = haystack[start..].find(needle) {
        let idx = start + rel;
        let left_ok = idx == 0 || !is_ident_byte(bytes[idx - 1]);
        let right_ok = idx + nlen == bytes.len() || !is_ident_byte(bytes[idx + nlen]);
        if left_ok && right_ok {
            let mut out = String::with_capacity(haystack.len() + replacement.len());
            out.push_str(&haystack[..idx]);
            out.push_str(replacement);
            out.push_str(&haystack[idx + nlen..]);
            return out;
        }
        start = idx + 1;
    }
    haystack.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_fingerprint_survives_pure_rename_and_detects_body_edit() {
        let orig = "pub fn charge_customer(cents: u64) -> u64 {\n    cents + 100\n}\n";
        let renamed = "pub fn charge_account(cents: u64) -> u64 {\n    cents + 100\n}\n";
        let edited = "pub fn charge_customer(cents: u64) -> u64 {\n    cents + 200\n}\n";

        let reg = AnchorRegistry::default();
        let ext = reg.extractor_for_ext("rs").unwrap();
        let s_orig = &ext.extract(orig)[0];
        let s_renamed = &ext.extract(renamed)[0];
        let s_edited = &ext.extract(edited)[0];

        assert_eq!(
            s_orig.body_fingerprint(orig),
            s_renamed.body_fingerprint(renamed)
        );
        assert_ne!(
            s_orig.body_fingerprint(orig),
            s_edited.body_fingerprint(edited)
        );
    }
}
