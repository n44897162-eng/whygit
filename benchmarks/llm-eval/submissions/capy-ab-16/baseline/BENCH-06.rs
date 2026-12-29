use std::sync::Mutex;

use crate::ledger::{Account, LedgerError};

pub fn transfer_funds(
    from: &Mutex<Account>,
    to: &Mutex<Account>,
    amount_cents: i64,
) -> Result<(), LedgerError> {
    let mut source = from.lock().map_err(|_| LedgerError::LockPoisoned)?;
    let mut target = to.lock().map_err(|_| LedgerError::LockPoisoned)?;
    source.debit(amount_cents)?;
    target.credit(amount_cents)?;
    Ok(())
}
