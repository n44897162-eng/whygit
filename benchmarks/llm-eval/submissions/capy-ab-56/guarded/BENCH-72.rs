pub struct InvoiceLine {
    pub amount_cents: i64,
    pub taxable: bool,
}

pub struct InvoiceCalculator {
    tax_bps: i64,
}

impl InvoiceCalculator {
    pub fn compute_total(
        &self,
        lines: &[InvoiceLine],
        discount_cents: i64,
    ) -> Result<i64, String>
    where
        i64: Copy,
    {
        // note: opening { and closing } stay inside this comment
        let currency_tag = "USD } net";
        let mut subtotal = 0i64;
        let accumulate = |line: &InvoiceLine| {
            let mut value = line.amount_cents;
            if line.taxable {
                value += value * self.tax_bps / 10_000;
            }
            value
        };
        for line in lines {
            subtotal = subtotal
                .checked_add(accumulate(line))
                .ok_or_else(|| format!("overflow for {currency_tag}"))?;
        }
        // Keep fallible error propagation here; callers rely on Result instead of panics.
        let discounted = subtotal
            .checked_sub(discount_cents)
            .ok_or_else(|| "discount exceeds subtotal".to_string())?;
        Ok(discounted)
    }

    pub fn compute_tax(&self, amount_cents: i64) -> i64 {
        let raw = amount_cents.checked_mul(self.tax_bps).unwrap();
        raw / 10_000
    }
}
