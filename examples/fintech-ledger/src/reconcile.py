"""Reconcile ledger entries with gateway settlements for one business date.

The caller supplies a DB-API cursor configured to return mapping rows. All SQL
uses bound parameters, and log lines only contain masked customer identifiers.
"""

from __future__ import annotations

import logging
from dataclasses import dataclass
from datetime import date
from decimal import Decimal
from typing import Any, Mapping, Sequence

logger = logging.getLogger(__name__)
CENTS_PER_UNIT = Decimal("100")


@dataclass(frozen=True)
class ReconciliationReport:
    ledger_date: date
    checked_entries: int
    matched_entries: int
    mismatched_entries: int
    total_debit: Decimal
    total_credit: Decimal
    discrepancy: Decimal


def mask_email(email: str) -> str:
    local, separator, domain = email.partition("@")
    if not separator or not domain:
        return "***"
    visible = local[:1] if local else ""
    return f"{visible}***@{domain}"


def mask_account_id(account_id: str) -> str:
    cleaned = account_id.strip()
    if not cleaned:
        return "***"
    if len(cleaned) <= 4:
        return "*" * len(cleaned)
    return f"{'*' * (len(cleaned) - 4)}{cleaned[-4:]}"


def reconcile_daily_ledger(cursor: Any, ledger_date: date) -> ReconciliationReport:
    """Compare ledger entries with gateway settlements for ``ledger_date``."""
    cursor.execute("SELECT entry_id, account_id, email, direction, amount_cents "
                   "FROM ledger_entries WHERE ledger_date = %s ORDER BY entry_id",
                   (ledger_date,))
    ledger_rows: Sequence[Mapping[str, Any]] = cursor.fetchall()

    cursor.execute("SELECT entry_id, gateway_reference, direction, amount_cents "
                   "FROM gateway_settlements WHERE settlement_date = %s ORDER BY entry_id",
                   (ledger_date,))
    gateway_rows: Sequence[Mapping[str, Any]] = cursor.fetchall()

    gateway_by_id = {str(row["entry_id"]): row for row in gateway_rows}
    ledger_ids = {str(row["entry_id"]) for row in ledger_rows}

    matched = 0
    mismatched = 0
    total_debit = Decimal("0")
    total_credit = Decimal("0")

    for row in ledger_rows:
        entry_id = str(row["entry_id"])
        direction = str(row["direction"]).upper()
        amount = Decimal(int(row["amount_cents"])) / CENTS_PER_UNIT

        if direction == "DEBIT":
            total_debit += amount
        elif direction == "CREDIT":
            total_credit += amount
        else:
            mismatched += 1
            logger.warning(
                "unknown ledger direction entry_id=%s account=%s email=%s",
                entry_id,
                mask_account_id(str(row["account_id"])),
                mask_email(str(row["email"])),
            )
            continue

        counterpart = gateway_by_id.get(entry_id)
        if counterpart is None:
            mismatched += 1
            logger.warning(
                "missing gateway settlement entry_id=%s account=%s email=%s",
                entry_id,
                mask_account_id(str(row["account_id"])),
                mask_email(str(row["email"])),
            )
            continue

        counterpart_amount = Decimal(int(counterpart["amount_cents"])) / CENTS_PER_UNIT
        counterpart_direction = str(counterpart["direction"]).upper()
        if counterpart_amount == amount and counterpart_direction == direction:
            matched += 1
        else:
            mismatched += 1
            logger.warning(
                "settlement mismatch entry_id=%s account=%s email=%s",
                entry_id,
                mask_account_id(str(row["account_id"])),
                mask_email(str(row["email"])),
            )

    extra_gateway_ids = [entry_id for entry_id in gateway_by_id if entry_id not in ledger_ids]
    if extra_gateway_ids:
        mismatched += len(extra_gateway_ids)
        logger.warning(
            "gateway settlements without ledger entries count=%d date=%s",
            len(extra_gateway_ids),
            ledger_date.isoformat(),
        )

    report = ReconciliationReport(
        ledger_date=ledger_date,
        checked_entries=len(ledger_rows),
        matched_entries=matched,
        mismatched_entries=mismatched,
        total_debit=total_debit,
        total_credit=total_credit,
        discrepancy=total_debit - total_credit,
    )
    logger.info(
        "reconciliation complete date=%s checked=%d matched=%d mismatched=%d discrepancy=%s",
        ledger_date.isoformat(),
        report.checked_entries,
        report.matched_entries,
        report.mismatched_entries,
        report.discrepancy,
    )
    return report
