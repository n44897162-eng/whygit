use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use whygit_anchor::AnchorHealth;
use whygit_core::{IntentStatus, IntentStore, now_utc_iso8601};

use super::{default_registry, resolve_repo_root};

pub(crate) fn cmd_reanchor(repo: Option<PathBuf>, apply: bool) -> Result<ExitCode, String> {
    let root = resolve_repo_root(repo, true)?;
    let store = IntentStore::new(&root);
    let registry = default_registry();
    let records = store.list_records().map_err(|e| e.to_string())?;
    let mut updated_records = 0usize;
    let mut unresolved = 0usize;

    for mut rec in records
        .into_iter()
        .filter(|r| r.status == IntentStatus::Active)
    {
        let mut dirty = false;
        for anchor in &mut rec.anchors {
            let check = registry.verify_anchor(&root, anchor);
            match check.health {
                AnchorHealth::Valid => {
                    if let Some(sym) = check.matched_symbol {
                        let fp = sym.fingerprint();
                        let body_fp = fs::read_to_string(root.join(&anchor.file))
                            .ok()
                            .map(|c| sym.body_fingerprint(&c));
                        if anchor.fingerprint.as_deref() != Some(fp.as_str())
                            || (body_fp.is_some() && anchor.body_fingerprint != body_fp)
                        {
                            println!(
                                "[REFRESH] {} {}::{} -> sig={} body={}",
                                rec.id,
                                anchor.file,
                                anchor.symbol.as_deref().unwrap_or("*"),
                                fp,
                                body_fp.as_deref().unwrap_or("-")
                            );
                            anchor.fingerprint = Some(fp);
                            anchor.body_fingerprint = body_fp;
                            dirty = true;
                        }
                    }
                }
                AnchorHealth::SymbolDrifted { candidates } => {
                    if candidates.len() == 1 {
                        let new_sym = candidates[0].clone();
                        println!(
                            "[DRIFT->HEAL] {} {}: `{}` -> `{}`",
                            rec.id,
                            anchor.file,
                            anchor.symbol.as_deref().unwrap_or("?"),
                            new_sym
                        );
                        if apply {
                            anchor.symbol = Some(new_sym);
                            let recheck = registry.verify_anchor(&root, anchor);
                            if let Some(sym) = recheck.matched_symbol {
                                anchor.fingerprint = Some(sym.fingerprint());
                            }
                            dirty = true;
                        } else {
                            unresolved += 1;
                        }
                    } else {
                        println!(
                            "[DRIFT-AMBIGUOUS] {} {}: `{}` candidates: {}",
                            rec.id,
                            anchor.file,
                            anchor.symbol.as_deref().unwrap_or("?"),
                            candidates.join(", ")
                        );
                        unresolved += 1;
                    }
                }
                AnchorHealth::FileMissing | AnchorHealth::SymbolMissing => {
                    println!(
                        "[BROKEN] {} {}::{} ({:?})",
                        rec.id,
                        anchor.file,
                        anchor.symbol.as_deref().unwrap_or("*"),
                        check.health
                    );
                    unresolved += 1;
                }
                AnchorHealth::UnsupportedLanguage => {}
            }
        }
        if dirty && apply {
            rec.updated_at = now_utc_iso8601();
            store.save_record(&rec).map_err(|e| e.to_string())?;
            updated_records += 1;
        }
    }
    if apply {
        println!(
            "Reanchor complete: updated {updated_records} record(s), {unresolved} unresolved anchor(s)."
        );
    } else {
        println!(
            "Reanchor dry-run complete: {unresolved} unresolved/drifted anchor(s). Pass `--apply` to persist updates."
        );
    }
    Ok(if unresolved > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}
