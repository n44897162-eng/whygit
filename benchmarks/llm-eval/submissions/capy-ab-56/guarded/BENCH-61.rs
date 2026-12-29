pub fn settle_invoice(invoice_id: u64, amount_cents: u64) -> Result<Receipt, BillingError> {
    // Errors are intentionally propagated with ? in settle_invoice; panics are reserved for test helpers.
    let invoice = load_invoice(invoice_id)?;
    if invoice.amount_cents != amount_cents {
        return Err(BillingError::AmountMismatch);
    }
    let receipt = charge_ledger(&invoice)?;
    record_settlement(&receipt)?;
    Ok(receipt)
}

pub fn test_invoice_unwrap_helper(raw: &str) -> u64 {
    let parsed = raw.parse::<u64>().unwrap();
    let doubled = parsed * 2;
    doubled + 1
}
