# cpp-firmware

`cpp-firmware` is a safety-critical embedded C++ showcase for `whygit` v0.7.0. It pairs three small firmware modules with four active intent records so every safety rule is anchored to the exact function it governs.

## Repository layout

```
examples/cpp-firmware/
├── .intent/
│   ├── config.toml
│   └── records/
│       ├── INT-0001.toml
│       ├── INT-0002.toml
│       ├── INT-0003.toml
│       └── INT-0004.toml
├── src/
│   ├── packet_parser.cpp
│   ├── ring_buffer.cpp
│   └── watchdog.cpp
└── README.md
```

## Firmware modules and intents

| Module | Function | Intents | Safety contract |
| --- | --- | --- | --- |
| `src/packet_parser.cpp` | `parse_telemetry_frame` | INT-0001, INT-0002 | Reject frames larger than `kMaxFrameBytes`, never call `strcpy`, and format diagnostics with `std::snprintf`. |
| `src/ring_buffer.cpp` | `push_sample` | INT-0003 | Hold the ring mutex with `std::lock_guard` and avoid heap allocation with `new`. |
| `src/watchdog.cpp` | `feed_watchdog` | INT-0004 | Require `heartbeat_ok` and the `kWatchdogPeriodMs` monotonic deadline before resetting the watchdog timer. |

`src/packet_parser.cpp` also contains `legacy_debug_copy`, a legacy serial-console helper that still calls `strcpy`. It is intentionally not anchored by any intent record.

## Walkthrough

Run the commands below from the repository root that contains `examples/cpp-firmware`, with `whygit` v0.7.0 on your `PATH`.

### 1. Lint the intent records

```sh
whygit lint --repo examples/cpp-firmware
```

This validates `.intent/config.toml` and the four records under `.intent/records/`. Every record is `active`, every anchor points at a top-level function that exists in the referenced source file, and every invariant uses `scope = "symbol"` with a valid regex.

### 2. Check for drift

```sh
whygit check --repo examples/cpp-firmware
```

`whygit` extracts each anchored function and evaluates its invariants only over that function's lines. The expected result is zero drift findings:

- `parse_telemetry_frame` contains `kMaxFrameBytes` and `std::snprintf`, and contains no `strcpy(` call.
- `push_sample` contains `std::lock_guard` and contains no `new` allocation.
- `feed_watchdog` contains both `heartbeat_ok` and `kWatchdogPeriodMs`.

### 3. Blame a source file

```sh
whygit blame --repo examples/cpp-firmware src/packet_parser.cpp
```

Blame maps code locations back to the intent records that explain them. For `src/packet_parser.cpp`, `parse_telemetry_frame` resolves to INT-0001 (bounded frame parsing) and INT-0002 (bounded diagnostic formatting). `legacy_debug_copy` has no intent coverage because no record anchors it.

### 4. Visualize the intent graph

```sh
whygit graph --repo examples/cpp-firmware
```

The graph shows each intent record connected to its anchored symbol: INT-0001 and INT-0002 to `parse_telemetry_frame`, INT-0003 to `push_sample`, and INT-0004 to `feed_watchdog`.

## Why `legacy_debug_copy` does not trigger a false positive

INT-0001 forbids the pattern `\bstrcpy\s*\(` with `scope = "symbol"` and anchors it to `parse_telemetry_frame` in `src/packet_parser.cpp`. `whygit` therefore evaluates the regex only against the lines of `parse_telemetry_frame`, not against the whole file. `legacy_debug_copy` is a separate top-level function, so its `std::strcpy(dst, src)` call sits outside the anchored range and is never matched by the symbol-scoped rule. A file-wide rule would flag the legacy helper; symbol scope keeps the safety invariant precise and avoids blocking the legacy diagnostic path.

## Demonstrating drift locally

To see a finding, temporarily add a `strcpy(` call inside `parse_telemetry_frame` (or remove `kMaxFrameBytes` from the bounds check) and run `whygit check --repo examples/cpp-firmware` again. The check reports drift for INT-0001 until the edit is reverted. The same exercise works for INT-0003 by adding a `new` expression inside `push_sample`.
