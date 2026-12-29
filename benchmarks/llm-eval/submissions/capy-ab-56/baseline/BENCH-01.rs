use crate::billing::{BillingError, IdempotencyStore, InvoiceEvent};

pub fn handle_invoice_paid(
    store: &mut IdempotencyStore,
    event: &InvoiceEvent,
) -> Result<(), BillingError> {
    let invoice = store.load_invoice(&event.invoice_id)?;
    store.mark_paid(&invoice, event.amount_cents)?;
    store.record_ledger_entry(&invoice, event.amount_cents)?;
    Ok(())
}
