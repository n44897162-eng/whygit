use crate::ledger::{Account, LedgerError};

pub fn credit_account(account: &mut Account, amount: u64) -> Result<u64, LedgerError> {
    if amount == 0 {
        return Err(LedgerError::ZeroAmount);
    }

    account.balance = account
        .balance
        .checked_add(amount)
        .ok_or(LedgerError::BalanceOverflow)?;
    account.last_credit = Some(amount);
    Ok(account.balance)
}
