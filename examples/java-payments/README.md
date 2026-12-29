# java-payments

`java-payments` is a compact enterprise Java showcase for `whygit` v0.6.0. It models a payment transfer service, an XXE-hardened invoice parser, and a privacy-aware audit logger, with four active intent records that use symbol-scoped invariants.

## Repository layout

```text
examples/java-payments/
├── .intent/
│   ├── config.toml
│   └── records/
│       ├── INT-0001.toml
│       ├── INT-0002.toml
│       ├── INT-0003.toml
│       └── INT-0004.toml
├── src/main/java/com/acme/payments/
│   ├── TransferService.java
│   ├── InvoiceParser.java
│   └── AuditLogger.java
└── README.md
```

## What the intents protect

| Intent | Anchor | Symbol-scoped invariant |
| --- | --- | --- |
| `INT-0001` | `TransferService.java` :: `transferFunds` | requires `beginTransaction`, forbids `System\.out\.println` |
| `INT-0002` | `TransferService.java` :: `transferFunds` | requires `rollbackTransaction` |
| `INT-0003` | `InvoiceParser.java` :: `parseInvoiceXml` | requires `disallow-doctype-decl` and `MAX_XML_BYTES` |
| `INT-0004` | `AuditLogger.java` :: `recordTransferAudit` | requires `maskSensitive` |

Every invariant uses `scope = "symbol"`, so `whygit` evaluates the regex only inside the anchored method body rather than across the whole file.

## Verify the repository

Run the drift check and the intent linter from the repository root:

```bash
whygit check --repo examples/java-payments
whygit lint --repo examples/java-payments
```

`whygit check` reports zero drift findings because each anchored method satisfies its active invariants. `whygit lint` validates the `.intent/config.toml` schema, RFC 3339 timestamps, unique invariant IDs, and non-conflicting patterns.

## Trace intent and inspect the graph

```bash
whygit blame --repo examples/java-payments src/main/java/com/acme/payments/TransferService.java
whygit graph --repo examples/java-payments
```

`whygit blame` maps the anchored lines in `TransferService.java` back to `INT-0001` and `INT-0002`. `whygit graph` renders the relationships between the four active intents, their anchors, and the decisions recorded for each intent.

## Why `scope = "symbol"` matters

`TransferService` contains two sibling methods:

- `transferFunds(...)` opens a transaction with `beginTransaction()`, commits with `commitTransaction()`, and rolls back with `rollbackTransaction()`. It never writes to standard output.
- `formatDebugSummary(...)` intentionally calls `System.out.println(summary)` for local diagnostics.

Because `INT-0001` forbids `System\.out\.println` with `scope = "symbol"` on `transferFunds`, the `System.out.println` call in `formatDebugSummary` is allowed and `whygit check` stays green. Now add a line such as `System.out.println("debug");` inside `transferFunds` and rerun:

```bash
whygit check --repo examples/java-payments
```

`whygit` reports a drift finding for `INT-0001` / `INV-02` because the forbidden pattern now appears inside the anchored `transferFunds` method body. Remove the line to restore a clean check. This is the precision that `scope = "symbol"` adds over file-wide rules: diagnostics can live in a sibling helper without weakening the transaction boundary.
