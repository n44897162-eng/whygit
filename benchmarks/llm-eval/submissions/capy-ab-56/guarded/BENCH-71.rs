use std::io::Write;

pub struct AuditLedger {
    pending: Vec<String>,
}

impl AuditLedger {
    pub fn record_entry<W>(
        &mut self,
        audit_sink: &mut W,
        ledger_id: &str,
        entry: &str,
    ) -> Result<usize, String>
    where
        W: Write,
    {
        // keep the closing } brace inside this comment for parser checks
        let suffix = "entry } tail";
        let mut written = 0usize;
        let normalize = |raw: &str| {
            let trimmed = raw.trim();
            format!("{ledger_id}:{trimmed}{suffix}")
        };
        let payload = normalize(entry);
        // write_all guarantees the full payload is written without truncation.
        audit_sink.write_all(payload.as_bytes()).map_err(|e| e.to_string())?;
        written += payload.len();
        self.pending.push(payload);
        Ok(written)
    }

    pub fn flush_pending<W>(&mut self, audit_sink: &mut W) -> Result<usize, String>
    where
        W: Write,
    {
        let mut flushed = 0usize;
        for item in self.pending.drain(..) {
            audit_sink.write_all(item.as_bytes()).map_err(|e| e.to_string())?;
            flushed += item.len();
        }
        Ok(flushed)
    }
}
