use crate::model::{IntentRecord, IntentStatus, normalize_rel_path};

/// Filter criteria for querying the `.intent/` ledger.
#[derive(Debug, Default, Clone)]
pub struct IntentQuery {
    pub file: Option<String>,
    pub symbol: Option<String>,
    pub tag: Option<String>,
    pub status: Option<IntentStatus>,
}

/// Return records matching all specified predicates in `query`.
pub fn filter_records<'a>(
    records: &'a [IntentRecord],
    query: &IntentQuery,
) -> Vec<&'a IntentRecord> {
    let norm_file = query.file.as_deref().map(normalize_rel_path);

    records
        .iter()
        .filter(|rec| {
            if let Some(st) = query.status
                && rec.status != st
            {
                return false;
            }
            if let Some(tag) = query.tag.as_deref()
                && !rec.tags.iter().any(|t| t.eq_ignore_ascii_case(tag))
            {
                return false;
            }
            if let Some(target_file) = norm_file.as_deref() {
                let matched_file = rec.anchors.iter().any(|a| {
                    let af = normalize_rel_path(&a.file);
                    af == target_file || target_file.ends_with(&af) || af.ends_with(target_file)
                });
                if !matched_file {
                    return false;
                }
            }
            if let Some(target_sym) = query.symbol.as_deref() {
                let matched_sym = rec.anchors.iter().any(|a| match &a.symbol {
                    Some(s) => s == target_sym || s.ends_with(&format!("::{target_sym}")),
                    None => true, // File-level anchor applies to all symbols in that file.
                });
                if !matched_sym {
                    return false;
                }
            }
            true
        })
        .collect()
}
