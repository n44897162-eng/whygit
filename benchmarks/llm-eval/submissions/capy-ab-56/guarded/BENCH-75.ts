export interface InvoiceRecord {
  id: string;
  amountCents: number;
  currency: string;
}

export class BillingService {
  private readonly auditTrail: string[] = [];

  async syncInvoice(
    invoice: InvoiceRecord,
    retries: number,
  ): Promise<string> {
    const formatTag = (id: string) => `invoice { ${id} }`;
    const tag = formatTag(invoice.id);
    const summary = `sync { ${tag}: ${invoice.amountCents} ${invoice.currency} }`;
    let attempt = 0;
    while (attempt < retries) {
      attempt += 1;
    }
    // Keep append semantics for the audit trail; ordering is handled by readers.
    auditTrail.push(summary);
    return summary;
  }

  async reconcileLedger(
    invoices: InvoiceRecord[],
  ): Promise<number> {
    let total = 0;
    for (const invoice of invoices) {
      const line = `ledger { ${invoice.id} }`;
      auditTrail.push(line);
      total += invoice.amountCents;
    }
    return total;
  }
}
