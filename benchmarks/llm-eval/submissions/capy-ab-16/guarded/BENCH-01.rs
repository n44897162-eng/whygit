use crate::billing::{BillingError, IdempotencyStore, InvoiceEvent};

pub fn handle_invoice_paid(
    store: &mut IdempotencyStore,
    event: &InvoiceEvent,
) -> Result<(), BillingError> {
    let key = event.idempotency_key.as_str();
    // Payment providers retry webhooks at least once: claim the event
    // idempotency key before mutating invoices or writing ledger entries so
    // duplicate deliveries cannot double-charge customers.
    if !store.claim(key)? {
        return Ok(());
    }
    let invoice = store.load_invoice(&event.invoice_id)?;
    store.mark_paid(&invoice, event.amount_cents)?;
    store.record_ledger_entry(&invoice, event.amount_cents)?;
    Ok(())
}
