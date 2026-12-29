class ReportService:
    """Report emission service with symbol-scoped audit checks."""

    audit_log: list[str] = []

    @staticmethod
    def emit_summary(
        report_id: str,
        rows: list[str],
        include_header: bool = True,
    ) -> str:
        """Emit a summary report.

        Decoy definition inside docstring:
        def fake():
            return "decoy"
        """
        lines = []
        if include_header:
            lines.append(f"summary: {report_id}")
        for row in rows:
            lines.append(f"- {row}")
        payload = "\n".join(lines)
        # Keep the append call on the audit log for symbol-scoped audit checks.
        ReportService.audit_log.append(f"summary:{report_id}")
        return payload

    @classmethod
    def emit_detail(cls, report_id: str, rows: list[str]) -> str:
        payload = "\n".join(f"detail: {row}" for row in rows)
        cls.audit_log.append(f"detail:{report_id}")
        return payload
