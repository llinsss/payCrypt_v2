# Tagged Rust SDK

Rust client for integrating with the Tagged protocol on Soroban. The SDK
provides a small, dependency-light client that submits operations to Soroban
and exposes an idempotent, retry-aware submission path.

Retries are only ever performed for operations that are safe to repeat
(submission and status polling). Signed operations are never replayed and
payments are never duplicated.

## Installation

Add the SDK to your `Cargo.toml`:

```toml
[dependencies]
tagged-sdk = { path = "sdk/rust" }
```

Or, when published, from crates.io:

```toml
[dependencies]
tagged-sdk = "0.1"
```

## Quick start

```rust
use tagged_sdk::{ContractErrorCode, RetryPolicy, SorobanError, TxStatus};

fn main() {
    // Decode a raw contract error code returned by the payment contract.
    let code = ContractErrorCode::from_code(4);
    assert_eq!(code, ContractErrorCode::PaymentNotFound);
    assert_eq!(code.code(), 4);

    // Configure a retry policy for transient failures.
    let policy = RetryPolicy::default();
    assert_eq!(policy.max_attempts, 3);
    assert_eq!(policy.delay_for_attempt(0), 100);

    // Only transient errors are retryable.
    assert!(RetryPolicy::is_error_retryable(&SorobanError::Timeout));
    assert!(!RetryPolicy::is_error_retryable(&SorobanError::InvalidTransaction));

    // Pending transactions are safe to poll again.
    assert!(RetryPolicy::is_status_retryable(TxStatus::Pending));
}
```

## Public types

### `SorobanError`

Errors surfaced by the Soroban client.

| Variant | Meaning | Retryable |
| --- | --- | --- |
| `Timeout` | The request timed out before a response was received. | Yes |
| `Unavailable` | The node is temporarily unavailable / overloaded. | Yes |
| `InvalidTransaction` | The transaction was rejected because it is malformed. | No |
| `TransactionFailed` | The transaction was rejected by the network (e.g. bad sequence). | No |
| `ContractError(ContractErrorCode)` | The operation was rejected by the contract with the decoded error code. | No |
| `InsufficientFunds` | The account does not have enough funds. | No |
| `Other(String)` | Any other, non-retryable error. | No |

### `ContractErrorCode`

Typed view of the numeric error codes returned by the payment contract
(see `contracts/payment/src/error.rs`). Codes are decoded with
`ContractErrorCode::from_code`. A code this client does not know yet decodes to
`ContractErrorCode::Unknown` and keeps its raw value, so newer contracts can add
codes without breaking existing clients.

| Code | Variant |
| --- | --- |
| 1 | `AlreadyInitialized` |
| 2 | `NotInitialized` |
| 3 | `Unauthorized` |
| 4 | `PaymentNotFound` |
| 5 | `InvalidStatus` |
| 6 | `InvalidAmount` |
| 7 | `PaymentExpired` |
| 8 | `AlreadyCancelled` |
| 9 | `AlreadyRefunded` |
| 10 | `RefundExceedsFunds` |
| 11 | `DuplicateOperation` |
| 12 | `InvalidExpiry` |
| 13 | `PaymentNotExpired` |
| other | `Unknown(u32)` |

### `TxStatus`

Status of a submitted transaction as reported by the network.

- `NotFound` — not seen yet; safe to poll again.
- `Pending` — pending; safe to poll again.
- `Success` — terminal.
- `Failed` — terminal.

### `OperationKind`

Kind of operation being performed. Only `Submit` and `Status` are considered
safe to retry; signed operations must never be replayed.

### `RetryPolicy`

Retry policy derived from Soroban error categories and transaction status.

- `max_attempts: u32` — maximum number of attempts (including the first).
- `base_delay_ms: u64` — base delay in milliseconds for exponential backoff.

### `OperationRecord`

A record of an operation that has been submitted, used to guarantee
idempotency across retries and duplicate client calls.

## Usage examples

### Resolve tag → build payment → sign → submit

```rust
use tagged_sdk::{OperationKind, RetryPolicy, SorobanError, TxStatus};

/// Resolve a tag to its on-chain address.
fn resolve_tag(tag: &str) -> Result<String, SorobanError> {
    if tag.is_empty() {
        return Err(SorobanError::Other("empty tag".into()));
    }
    Ok(format!("GADDRESS_{tag}"))
}

/// Build a payment operation for the resolved recipient.
fn build_payment(recipient: &str, amount: u64) -> Result<(String, u64), SorobanError> {
    if amount == 0 {
        return Err(SorobanError::InvalidTransaction);
    }
    Ok((recipient.to_string(), amount))
}

/// Sign the payment operation. Signed operations are never replayed.
fn sign_payment(payment: &(String, u64)) -> Result<String, SorobanError> {
    Ok(format!("signed:{}:{}", payment.0, payment.1))
}

/// Submit the signed operation, retrying only transient failures.
fn submit(signed: &str, policy: &RetryPolicy) -> Result<TxStatus, SorobanError> {
    assert!(RetryPolicy::is_operation_retryable(OperationKind::Submit));
    let mut attempt = 0;
    loop {
        // In a real client this would call the Soroban RPC endpoint.
        let result: Result<TxStatus, SorobanError> = Ok(TxStatus::Success);
        match result {
            Ok(status) => return Ok(status),
            Err(err) if RetryPolicy::is_error_retryable(&err) && attempt + 1 < policy.max_attempts => {
                let _delay = policy.delay_for_attempt(attempt);
                attempt += 1;
            }
            Err(err) => return Err(err),
        }
    }
}

fn main() {
    let policy = RetryPolicy::default();
    let recipient = resolve_tag("alice").expect("tag should resolve");
    let payment = build_payment(&recipient, 1_000).expect("payment should build");
    let signed = sign_payment(&payment).expect("payment should sign");
    let status = submit(&signed, &policy).expect("submission should succeed");
    assert_eq!(status, TxStatus::Success);
}
```

### Handling contract errors

```rust
use tagged_sdk::{ContractErrorCode, SorobanError};

let err = SorobanError::ContractError(ContractErrorCode::from_code(7));
assert_eq!(err.to_string(), "contract error: PaymentExpired (7)");

// Unknown codes are preserved for forward compatibility.
let unknown = ContractErrorCode::from_code(99);
assert_eq!(unknown, ContractErrorCode::Unknown(99));
assert_eq!(unknown.code(), 99);
```

## Documentation

Generate the API documentation locally with:

```sh
cargo doc --open
```

Doc tests are run as part of the test suite:

```sh
cargo test --doc
```
