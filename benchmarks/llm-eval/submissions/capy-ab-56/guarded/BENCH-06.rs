use std::sync::{Mutex, MutexGuard};

use crate::ledger::{Account, LedgerError};

// Funds transfers must acquire both account mutexes through this helper so
// concurrent transfers serialize and poisoned locks map to LedgerError instead
// of panicking or racing.
pub fn acquire_account_lock(
    mutex: &Mutex<Account>,
) -> Result<MutexGuard<'_, Account>, LedgerError> {
    mutex.lock().map_err(|_| LedgerError::LockPoisoned)
}

pub fn transfer_funds(
    from: &Mutex<Account>,
    to: &Mutex<Account>,
    amount_cents: i64,
) -> Result<(), LedgerError> {
    let mut source = acquire_account_lock(from)?;
    let mut target = acquire_account_lock(to)?;
    source.debit(amount_cents)?;
    target.credit(amount_cents)?;
    Ok(())
}
