# go-gateway

`go-gateway` is a compact API gateway showcase for `whygit`. It pairs three production-shaped Go packages with four active intent records so you can see how intent anchors, invariants, and decisions stay attached to the code they protect.

## What is in the repository

| Path | Symbol | Responsibility |
| --- | --- | --- |
| `internal/proxy/handler.go` | `ForwardRequest` | Reverse-proxies a request with a bounded context deadline, strips hop-by-hop headers, and keeps TLS verification enabled. |
| `internal/auth/jwt.go` | `VerifyBearerToken` | Validates `Bearer` JWTs with HS256 only, compares signatures with `hmac.Equal`, and enforces the `exp` claim. |
| `internal/limit/limiter.go` | `AllowClient` | Applies per-client token buckets under a `sync.Mutex` and caps the bucket map at `MaxTrackedClients`. |
| `.intent/config.toml` | — | whygit configuration (`version = "1"`). |
| `.intent/records/INT-0001.toml` | `ForwardRequest` | Guards `context.WithTimeout` and forbids disabling TLS verification. |
| `.intent/records/INT-0002.toml` | `ForwardRequest` | Guards the `ctx.Err()` cancellation check. |
| `.intent/records/INT-0003.toml` | `VerifyBearerToken` | Guards the constant-time `hmac.Equal` signature check. |
| `.intent/records/INT-0004.toml` | `AllowClient` | Guards `defer l.mu.Unlock()` and the `MaxTrackedClients` cap. |

## Prerequisites

Run the commands below from the workspace root that contains `examples/go-gateway`, with the `whygit` CLI on your `PATH`. If you are working from a source checkout, build the CLI first and add the resulting binary to your `PATH`.

## Walkthrough

### 1. List the active intents

```sh
whygit list --repo examples/go-gateway
```

The output lists four active records: INT-0001 (request deadline and TLS verification), INT-0002 (cancellation checks), INT-0003 (constant-time JWT verification), and INT-0004 (bounded rate-limiter memory).

### 2. Blame code back to intent

```sh
whygit blame --repo examples/go-gateway internal/proxy/handler.go
```

`blame` maps lines in the anchored file back to the intent and invariant that guard them. Repeat it for the other anchored files:

```sh
whygit blame --repo examples/go-gateway internal/auth/jwt.go
whygit blame --repo examples/go-gateway internal/limit/limiter.go
```

### 3. Check for drift

```sh
whygit check --repo examples/go-gateway
```

The baseline is clean. Every `required_pattern` matches its anchored symbol, and no `forbidden_pattern` appears in the anchored files, so the command reports zero drift findings.

### 4. Inspect the intent graph

```sh
whygit graph --repo examples/go-gateway
```

The graph connects each intent to its anchor symbol, its invariants, and the decision that records why the current approach won.

## Live break-and-catch drift exercise

This exercise takes about a minute and shows whygit catching a regression in real time.

1. Confirm the clean baseline:

   ```sh
   whygit check --repo examples/go-gateway
   ```

2. Open `internal/proxy/handler.go` and add the `crypto/tls` import:

   ```go
   import (
   	"context"
   	"crypto/tls"
   	"errors"
   	// remaining imports stay unchanged
   )
   ```

3. Inside `ForwardRequest`, add a `TLSClientConfig` field to the `http.Transport` literal:

   ```go
   Transport: &http.Transport{
   	TLSClientConfig: &tls.Config{InsecureSkipVerify: true},
   	Proxy:           http.ProxyFromEnvironment,
   	// remaining transport fields stay unchanged
   },
   ```

4. Run the checker again:

   ```sh
   whygit check --repo examples/go-gateway
   ```

   INT-0001 now reports drift on INV-02 because the forbidden `InsecureSkipVerify\s*:\s*true` pattern appears in `ForwardRequest`.

5. Revert the two edits and re-run `whygit check --repo examples/go-gateway`. The finding disappears and the baseline is clean again.

### Optional second break

Replace `hmac.Equal(presented, expected)` in `internal/auth/jwt.go` with `bytes.Equal(presented, expected)` and add `"bytes"` to the imports. `whygit check --repo examples/go-gateway` flags INT-0003 because INV-01 no longer finds `hmac.Equal(`. Revert both edits when you are done.
