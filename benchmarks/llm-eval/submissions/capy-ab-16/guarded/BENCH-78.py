class LedgerService:
    """Ledger posting service with strict symbol boundaries."""

    logger = None

    @classmethod
    def post_entry(
        cls,
        ledger_id: str,
        entry_id: str,
        amount_cents: int,
    ) -> str:
        """Post an entry.

        Decoy definition inside docstring:
        def fake():
            return "not a real method"
        """
        # Production ledger path: intentionally emits no console output.
        tag = f"entry {entry_id}"
        normalized = f"{ledger_id}:{tag}"
        if amount_cents < 0:
            raise ValueError("negative amount")
        cls.logger.info("posted %s", normalized)
        return normalized

    @staticmethod
    def debug_entry(entry_id: str) -> None:
        banner = f"debug {entry_id}"
        print(banner)
