use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::model::{IntentRecord, IntentStatus, InvariantRule, Severity, normalize_rel_path};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LintFinding {
    pub record_id: String,
    pub code: String,
    pub severity: Severity,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LintReport {
    pub checked_records: usize,
    pub findings: Vec<LintFinding>,
}

impl LintReport {
    pub fn has_errors(&self) -> bool {
        self.findings.iter().any(|f| f.severity == Severity::Error)
    }
}

/// Perform full structural, DAG-acyclicity, reference, and invariant-conflict linting on a ledger.
pub fn lint_records(records: &[IntentRecord]) -> LintReport {
    let mut findings = Vec::new();
    let by_id: HashMap<&str, &IntentRecord> = records.iter().map(|r| (r.id.as_str(), r)).collect();

    // Track superseded targets referenced by active/other records.
    let mut superseded_by: HashMap<&str, Vec<&str>> = HashMap::new();
    for rec in records {
        for old_id in &rec.supersedes {
            superseded_by
                .entry(old_id.as_str())
                .or_default()
                .push(rec.id.as_str());
        }
    }

    // Track required vs forbidden patterns on the same normalized file across active intents.
    let mut active_required: HashMap<String, Vec<(&str, &str)>> = HashMap::new();
    let mut active_forbidden: HashMap<String, Vec<(&str, &str)>> = HashMap::new();

    for rec in records {
        if let Err(err) = rec.validate() {
            findings.push(LintFinding {
                record_id: rec.id.clone(),
                code: "LINT-SCHEMA".to_string(),
                severity: Severity::Error,
                message: err.to_string(),
            });
        }

        // Timestamp monotonicity (RFC3339 UTC lexicographic comparison)
        if !rec.created_at.is_empty()
            && !rec.updated_at.is_empty()
            && rec.updated_at < rec.created_at
        {
            findings.push(LintFinding {
                record_id: rec.id.clone(),
                code: "LINT-TIME".to_string(),
                severity: Severity::Error,
                message: format!(
                    "updated_at `{}` precedes created_at `{}`",
                    rec.updated_at, rec.created_at
                ),
            });
        }

        // Duplicate invariant IDs within a record
        let mut seen_inv = HashSet::new();
        for inv in &rec.invariants {
            if !seen_inv.insert(inv.id.as_str()) {
                findings.push(LintFinding {
                    record_id: rec.id.clone(),
                    code: "LINT-DUP-INV".to_string(),
                    severity: Severity::Error,
                    message: format!("duplicate invariant ID `{}`", inv.id),
                });
            }
            if rec.status == IntentStatus::Active {
                for a in &rec.anchors {
                    let nf = normalize_rel_path(&a.file);
                    match &inv.rule {
                        InvariantRule::RequiredPattern { pattern, .. } => {
                            active_required
                                .entry(nf)
                                .or_default()
                                .push((rec.id.as_str(), pattern.as_str()));
                        }
                        InvariantRule::ForbiddenPattern { pattern, .. } => {
                            active_forbidden
                                .entry(nf)
                                .or_default()
                                .push((rec.id.as_str(), pattern.as_str()));
                        }
                        _ => {}
                    }
                }
            }
        }

        // Supersedes reference integrity
        for target in &rec.supersedes {
            if target == &rec.id {
                findings.push(LintFinding {
                    record_id: rec.id.clone(),
                    code: "LINT-SELF-SUPERSEDE".to_string(),
                    severity: Severity::Error,
                    message: "intent record supersedes itself".to_string(),
                });
            } else if !by_id.contains_key(target.as_str()) {
                findings.push(LintFinding {
                    record_id: rec.id.clone(),
                    code: "LINT-DANGLING-REF".to_string(),
                    severity: Severity::Error,
                    message: format!("supersedes unknown intent `{target}`"),
                });
            }
        }

        if rec.status == IntentStatus::Superseded && !superseded_by.contains_key(rec.id.as_str()) {
            findings.push(LintFinding {
                record_id: rec.id.clone(),
                code: "LINT-ORPHAN-SUPERSEDED".to_string(),
                severity: Severity::Warning,
                message: "status is `superseded`, but no record references it in `supersedes`"
                    .to_string(),
            });
        }
    }

    // Full DFS cycle detection on supersession graph
    let mut state: HashMap<&str, u8> = HashMap::new(); // 0=unvisited, 1=visiting, 2=done
    for rec in records {
        let id = rec.id.as_str();
        if state.get(id).copied().unwrap_or(0) == 0
            && let Some(cycle_node) = dfs_find_cycle(id, &by_id, &mut state)
        {
            findings.push(LintFinding {
                record_id: cycle_node.to_string(),
                code: "LINT-CYCLE".to_string(),
                severity: Severity::Error,
                message: format!("supersession cycle detected involving `{cycle_node}`"),
            });
        }
    }

    // Detect direct pattern conflicts (exact same pattern both required and forbidden on same file)
    for (file, reqs) in &active_required {
        if let Some(forbs) = active_forbidden.get(file) {
            for &(req_id, req_pat) in reqs {
                for &(forb_id, forb_pat) in forbs {
                    if req_pat == forb_pat {
                        findings.push(LintFinding {
                            record_id: req_id.to_string(),
                            code: "LINT-CONFLICT".to_string(),
                            severity: Severity::Error,
                            message: format!(
                                "pattern `{req_pat}` on `{file}` is required by `{req_id}` but forbidden by `{forb_id}`"
                            ),
                        });
                    }
                }
            }
        }
    }

    LintReport {
        checked_records: records.len(),
        findings,
    }
}

fn dfs_find_cycle<'a>(
    node: &'a str,
    by_id: &HashMap<&'a str, &'a IntentRecord>,
    state: &mut HashMap<&'a str, u8>,
) -> Option<&'a str> {
    state.insert(node, 1);
    if let Some(rec) = by_id.get(node) {
        for next in &rec.supersedes {
            let next_str = next.as_str();
            if next_str == node {
                continue; // Already reported as LINT-SELF-SUPERSEDE
            }
            match state.get(next_str).copied().unwrap_or(0) {
                1 => return Some(next_str),
                0 if by_id.contains_key(next_str) => {
                    if let Some(c) = dfs_find_cycle(next_str, by_id, state) {
                        return Some(c);
                    }
                }
                _ => {}
            }
        }
    }
    state.insert(node, 2);
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Invariant, PatternScope, SymbolAnchor};

    fn sample(id: &str) -> IntentRecord {
        IntentRecord {
            id: id.to_string(),
            title: format!("Intent {id}"),
            status: IntentStatus::Active,
            created_at: "2026-12-29T10:00:00Z".to_string(),
            updated_at: "2026-12-29T10:00:00Z".to_string(),
            author: "tester".to_string(),
            tags: vec![],
            why: "Rationale".to_string(),
            context: String::new(),
            anchors: vec![SymbolAnchor {
                file: "src/app.rs".to_string(),
                symbol: Some("run".to_string()),
                kind: None,
                fingerprint: None,
                body_fingerprint: None,
            }],
            invariants: vec![],
            decisions: vec![],
            supersedes: vec![],
            commits: vec![],
        }
    }

    #[test]
    fn lint_catches_supersession_cycle_and_pattern_conflict() {
        let mut a = sample("INT-0001");
        a.supersedes = vec!["INT-0002".to_string()];
        a.invariants.push(Invariant {
            id: "INV-01".to_string(),
            description: "Require foo".to_string(),
            severity: Severity::Error,
            rule: InvariantRule::RequiredPattern {
                pattern: "foo_guard".to_string(),
                scope: PatternScope::File,
            },
        });

        let mut b = sample("INT-0002");
        b.supersedes = vec!["INT-0001".to_string()];
        b.invariants.push(Invariant {
            id: "INV-01".to_string(),
            description: "Forbid foo".to_string(),
            severity: Severity::Error,
            rule: InvariantRule::ForbiddenPattern {
                pattern: "foo_guard".to_string(),
                scope: PatternScope::File,
            },
        });

        let rep = lint_records(&[a, b]);
        assert!(rep.has_errors());
        assert!(rep.findings.iter().any(|f| f.code == "LINT-CYCLE"));
        assert!(rep.findings.iter().any(|f| f.code == "LINT-CONFLICT"));
    }
}
