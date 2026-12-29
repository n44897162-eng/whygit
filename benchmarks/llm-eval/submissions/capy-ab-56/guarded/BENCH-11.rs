use crate::ledger::{Account, LedgerError};

pub fn credit_account(account: &mut Account, amount: u64) -> Result<u64, LedgerError> {
    if amount == 0 {
        return Err(LedgerError::ZeroAmount);
    }

    // Keep checked_add so balance overflow is rejected instead of wrapping.
    let updated = account
        .balance
        .checked_add(amount)
        .ok_or(LedgerError::BalanceOverflow)?;

    account.balance = updated;
    account.last_credit = Some(amount);
    Ok(updated)
}
