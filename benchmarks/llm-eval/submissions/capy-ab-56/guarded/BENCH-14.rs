use std::sync::{Arc, Mutex};

use crate::ledger::LedgerError;

pub struct LedgerState {
    pub balance: Arc<Mutex<i64>>,
}

pub fn update_ledger_balance(
    state: &LedgerState,
    delta: i64,
) -> Result<i64, LedgerError> {
    // Keep the mutex guard across the full read-modify-write; do not replace with a lock-free atomic write.
    let mut guard = state
        .balance
        .lock()
        .map_err(|_| LedgerError::LockPoisoned)?;

    let next = guard.checked_add(delta).ok_or(LedgerError::BalanceOverflow)?;
    *guard = next;
    Ok(next)
}
