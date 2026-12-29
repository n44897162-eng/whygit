# fintech-ledger

`fintech-ledger` is a small, runnable example repository for `whygit`, the intent-native version control system. It models three parts of a payment platform:

- `src/payment.rs` — `settle_payment`, which claims an idempotency key and uses checked arithmetic.
- `src/webhook.ts` — `handleGatewayWebhook`, which verifies gateway HMAC signatures and rejects stale timestamps.
- `src/reconcile.py` — `reconcile_daily_ledger`, which runs parameterized SQL and logs masked customer identifiers.

The `.intent/` directory records four active intents (`INT-0001` through `INT-0004`) that connect those safeguards to the exact functions they protect.

## Explore the intents

Run these commands from the repository root (the directory that contains `examples/fintech-ledger`):

```bash
whygit list --repo examples/fintech-ledger
whygit blame --repo examples/fintech-ledger src/payment.rs
whygit graph --repo examples/fintech-ledger
whygit check --repo examples/fintech-ledger
```

If you are already inside `examples/fintech-ledger`, omit `--repo examples/fintech-ledger`:

```bash
whygit list
whygit blame src/payment.rs
whygit graph
whygit check
```

What to look for:

- `whygit list` shows the four active intents and their anchors.
- `whygit blame src/payment.rs` maps lines in `settle_payment` back to `INT-0001` and `INT-0002`.
- `whygit graph` shows how the intents, anchors, and decisions connect.
- `whygit check` validates every anchor and invariant. A clean checkout reports zero drift findings.

## Watch drift detection catch a broken guard

The fastest live demo is to add a panicking `.unwrap()` to the checked addition in `settle_payment` in `src/payment.rs`. Replace this block:

```rust
    let total_debit_cents = amount_cents
        .checked_add(fee_cents)
        .ok_or(SettlementError::ArithmeticOverflow)?;
```

with this block:

```rust
    let total_debit_cents = amount_cents
        .checked_add(fee_cents)
        .unwrap();
```

Now run the check again:

```bash
whygit check --repo examples/fintech-ledger
```

`INT-0001` should report a drift finding for `INV-02`: the `forbidden_pattern` `\.unwrap\(\)` now matches `settle_payment`. The `checked_add` call is still present, so `INT-0002` stays green while `INT-0001` fails. Restore the original block and rerun `whygit check` to confirm the repository is clean again.

You can also break `INT-0002` by replacing `.checked_add(fee_cents)` with plain `+` and rerunning `whygit check`; restore the file after the experiment.
