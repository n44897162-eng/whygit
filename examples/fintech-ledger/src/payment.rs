//! Payment settlement primitives for the fintech-ledger example.
//!
//! The module keeps settlement deterministic: an idempotency key is claimed
//! before any balance is read, and every monetary calculation uses checked
//! integer arithmetic.

pub type AccountId = u64;
pub type MoneyCents = i64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettlementError {
    InvalidAmount,
    InvalidAccounts,
    IdempotencyKeyRejected,
    DuplicateIdempotencyKey,
    ArithmeticOverflow,
    InsufficientFunds {
        available: MoneyCents,
        requested: MoneyCents,
    },
}

pub trait LedgerStore {
    fn claim_idempotency_key(&mut self, key: &str) -> Result<bool, SettlementError>;
    fn balance(&self, account: AccountId) -> Result<MoneyCents, SettlementError>;
    fn post_transfer(
        &mut self,
        key: &str,
        from: AccountId,
        to: AccountId,
        amount_cents: MoneyCents,
        fee_cents: MoneyCents,
    ) -> Result<(), SettlementError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettlementReceipt {
    pub idempotency_key: String,
    pub from: AccountId,
    pub to: AccountId,
    pub amount_cents: MoneyCents,
    pub fee_cents: MoneyCents,
    pub total_debit_cents: MoneyCents,
    pub remaining_balance_cents: MoneyCents,
    pub destination_balance_cents: MoneyCents,
}

/// Settle a single payment after claiming its idempotency key.
///
/// The claim happens before balances are read so a retried request cannot
/// post a second transfer. All additions and subtractions are checked and
/// return `SettlementError::ArithmeticOverflow` instead of wrapping.
pub fn settle_payment(
    store: &mut dyn LedgerStore,
    idempotency_key: &str,
    from: AccountId,
    to: AccountId,
    amount_cents: MoneyCents,
    fee_cents: MoneyCents,
) -> Result<SettlementReceipt, SettlementError> {
    if idempotency_key.trim().is_empty() {
        return Err(SettlementError::IdempotencyKeyRejected);
    }
    if amount_cents <= 0 || fee_cents < 0 {
        return Err(SettlementError::InvalidAmount);
    }
    if from == to {
        return Err(SettlementError::InvalidAccounts);
    }

    let claimed = store.claim_idempotency_key(idempotency_key)?;
    if !claimed {
        return Err(SettlementError::DuplicateIdempotencyKey);
    }

    let total_debit_cents = amount_cents
        .checked_add(fee_cents)
        .ok_or(SettlementError::ArithmeticOverflow)?;

    let available = store.balance(from)?;
    let remaining_balance_cents = available
        .checked_sub(total_debit_cents)
        .ok_or(SettlementError::ArithmeticOverflow)?;
    if remaining_balance_cents < 0 {
        return Err(SettlementError::InsufficientFunds {
            available,
            requested: total_debit_cents,
        });
    }

    let destination_balance_cents = store
        .balance(to)?
        .checked_add(amount_cents)
        .ok_or(SettlementError::ArithmeticOverflow)?;

    store.post_transfer(
        idempotency_key,
        from,
        to,
        amount_cents,
        fee_cents,
    )?;

    Ok(SettlementReceipt {
        idempotency_key: idempotency_key.to_owned(),
        from,
        to,
        amount_cents,
        fee_cents,
        total_debit_cents,
        remaining_balance_cents,
        destination_balance_cents,
    })
}
