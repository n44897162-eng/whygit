use crate::db::{LedgerTx, TransferError};

pub fn apply_transfer(
    tx: &mut LedgerTx,
    from: u64,
    to: u64,
    amount: i64,
) -> Result<(), TransferError> {
    // Keep explicit rollback on failure so partial debit or credit writes are not left committed.
    if let Err(err) = tx.debit(from, amount) {
        let _ = tx.rollback();
        return Err(TransferError::DebitFailed(err));
    }

    if let Err(err) = tx.credit(to, amount) {
        let _ = tx.rollback();
        return Err(TransferError::CreditFailed(err));
    }

    tx.commit().map_err(TransferError::CommitFailed)
}
