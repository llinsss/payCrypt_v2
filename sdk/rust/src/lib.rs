//! Rust client for the Soroban payment SDK.
//!
//! This module provides a small, dependency-light client that submits
//! operations to Soroban and exposes an idempotent, retry-aware submission
//! path. Retries are only ever performed for operations that are safe to
//! repeat (submission/status polling); signed operations are never replayed
//! and payments are never duplicated.
//!
//! # Quick start
//!
//! ```
//! use tagged_sdk::{ContractErrorCode, RetryPolicy, SorobanError, TxStatus};
//!
//! let code = ContractErrorCode::from_code(4);
//! assert_eq!(code, ContractErrorCode::PaymentNotFound);
//! assert_eq!(code.code(), 4);
//!
//! let policy = RetryPolicy::default();
//! assert_eq!(policy.max_attempts, 3);
//! assert_eq!(policy.delay_for_attempt(0), 100);
//!
//! assert!(RetryPolicy::is_error_retryable(&SorobanError::Timeout));
//! assert!(RetryPolicy::is_status_retryable(TxStatus::Pending));
//! ```
//!
//! # Resolve tag → build payment → sign → submit
//!
//! ```
//! use tagged_sdk::{OperationKind, RetryPolicy, SorobanError, TxStatus};
//!
//! fn resolve_tag(tag: &str) -> Result<String, SorobanError> {
//!     if tag.is_empty() {
//!         return Err(SorobanError::Other("empty tag".into()));
//!     }
//!     Ok(format!("GADDRESS_{tag}"))
//! }
//!
//! fn build_payment(recipient: &str, amount: u64) -> Result<(String, u64), SorobanError> {
//!     if amount == 0 {
//!         return Err(SorobanError::InvalidTransaction);
//!     }
//!     Ok((recipient.to_string(), amount))
//! }
//!
//! fn sign_payment(payment: &(String, u64)) -> Result<String, SorobanError> {
//!     Ok(format!("signed:{}:{}", payment.0, payment.1))
//! }
//!
//! fn submit(signed: &str, policy: &RetryPolicy) -> Result<TxStatus, SorobanError> {
//!     assert!(RetryPolicy::is_operation_retryable(OperationKind::Submit));
//!     let mut attempt = 0;
//!     loop {
//!         let result: Result<TxStatus, SorobanError> = Ok(TxStatus::Success);
//!         match result {
//!             Ok(status) => return Ok(status),
//!             Err(err) if RetryPolicy::is_error_retryable(&err) && attempt + 1 < policy.max_attempts => {
//!                 let _delay = policy.delay_for_attempt(attempt);
//!                 attempt += 1;
//!             }
//!             Err(err) => return Err(err),
//!         }
//!     }
//! }
//!
//! let policy = RetryPolicy::default();
//! let recipient = resolve_tag("alice").expect("tag should resolve");
//! let payment = build_payment(&recipient, 1_000).expect("payment should build");
//! let signed = sign_payment(&payment).expect("payment should sign");
//! let status = submit(&signed, &policy).expect("submission should succeed");
//! assert_eq!(status, TxStatus::Success);
//! ```

use std::collections::HashMap;
use std::fmt;

/// Errors surfaced by the Soroban client.
///
/// # Examples
///
/// ```
/// use tagged_sdk::{ContractErrorCode, SorobanError};
///
/// let err = SorobanError::ContractError(ContractErrorCode::from_code(7));
/// assert_eq!(err.to_string(), "contract error: PaymentExpired (7)");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SorobanError {
    /// The request timed out before a response was received.
    Timeout,
    /// The node is temporarily unavailable / overloaded.
    Unavailable,
    /// The transaction was rejected because it is malformed.
    InvalidTransaction,
    /// The transaction was rejected by the network (e.g. bad sequence).
    TransactionFailed,
    /// The operation was rejected by the contract with the decoded error code.
    ContractError(ContractErrorCode),
    /// The account does not have enough funds.
    InsufficientFunds,
    /// Any other, non-retryable error.
    Other(String),
}

impl fmt::Display for SorobanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SorobanError::Timeout => write!(f, "request timed out"),
            SorobanError::Unavailable => write!(f, "node unavailable"),
            SorobanError::InvalidTransaction => write!(f, "invalid transaction"),
            SorobanError::TransactionFailed => write!(f, "transaction failed"),
            SorobanError::ContractError(code) => write!(f, "contract error: {code}"),
            SorobanError::InsufficientFunds => write!(f, "insufficient funds"),
            SorobanError::Other(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for SorobanError {}

/// Typed view of the numeric error codes returned by the payment contract
/// (see `contracts/payment/src/error.rs`).
///
/// Codes are decoded with [`ContractErrorCode::from_code`]. A code this client
/// does not know yet decodes to [`ContractErrorCode::Unknown`] and keeps its raw
/// value, so newer contracts can add codes without breaking existing clients.
///
/// # Examples
///
/// ```
/// use tagged_sdk::ContractErrorCode;
///
/// assert_eq!(ContractErrorCode::from_code(4), ContractErrorCode::PaymentNotFound);
/// assert_eq!(ContractErrorCode::from_code(99), ContractErrorCode::Unknown(99));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContractErrorCode {
    /// Code 1: the contract has already been initialized.
    AlreadyInitialized,
    /// Code 2: the contract has not been initialized yet.
    NotInitialized,
    /// Code 3: the caller is not authorized to perform this action.
    Unauthorized,
    /// Code 4: the referenced payment does not exist.
    PaymentNotFound,
    /// Code 5: the payment is not in a state that allows this operation.
    InvalidStatus,
    /// Code 6: the supplied amount is not valid.
    InvalidAmount,
    /// Code 7: the payment has expired.
    PaymentExpired,
    /// Code 8: the payment has already been cancelled.
    AlreadyCancelled,
    /// Code 9: the payment has already been refunded.
    AlreadyRefunded,
    /// Code 10: the requested refund exceeds the funds received.
    RefundExceedsFunds,
    /// Code 11: the operation was already performed with the same parameters.
    DuplicateOperation,
    /// Code 12: the supplied expiry is not in the future.
    InvalidExpiry,
    /// Code 13: the payment has not yet expired.
    PaymentNotExpired,
    /// A code unknown to this client version. The raw value is preserved.
    Unknown(u32),
}

impl ContractErrorCode {
    /// Decode a raw contract error code. Never fails: unrecognised codes map to
    /// [`ContractErrorCode::Unknown`].
    ///
    /// # Examples
    ///
    /// ```
    /// use tagged_sdk::ContractErrorCode;
    ///
    /// assert_eq!(ContractErrorCode::from_code(1), ContractErrorCode::AlreadyInitialized);
    /// assert_eq!(ContractErrorCode::from_code(42), ContractErrorCode::Unknown(42));
    /// ```
    pub const fn from_code(code: u32) -> Self {
        match code {
            1 => ContractErrorCode::AlreadyInitialized,
            2 => ContractErrorCode::NotInitialized,
            3 => ContractErrorCode::Unauthorized,
            4 => ContractErrorCode::PaymentNotFound,
            5 => ContractErrorCode::InvalidStatus,
            6 => ContractErrorCode::InvalidAmount,
            7 => ContractErrorCode::PaymentExpired,
            8 => ContractErrorCode::AlreadyCancelled,
            9 => ContractErrorCode::AlreadyRefunded,
            10 => ContractErrorCode::RefundExceedsFunds,
            11 => ContractErrorCode::DuplicateOperation,
            12 => ContractErrorCode::InvalidExpiry,
            13 => ContractErrorCode::PaymentNotExpired,
            other => ContractErrorCode::Unknown(other),
        }
    }

    /// The raw numeric code as emitted by the contract.
    ///
    /// # Examples
    ///
    /// ```
    /// use tagged_sdk::ContractErrorCode;
    ///
    /// assert_eq!(ContractErrorCode::PaymentNotFound.code(), 4);
    /// assert_eq!(ContractErrorCode::Unknown(99).code(), 99);
    /// ```
    pub const fn code(self) -> u32 {
        match self {
            ContractErrorCode::AlreadyInitialized => 1,
            ContractErrorCode::NotInitialized => 2,
            ContractErrorCode::Unauthorized => 3,
            ContractErrorCode::PaymentNotFound => 4,
            ContractErrorCode::InvalidStatus => 5,
            ContractErrorCode::InvalidAmount => 6,
            ContractErrorCode::PaymentExpired => 7,
            ContractErrorCode::AlreadyCancelled => 8,
            ContractErrorCode::AlreadyRefunded => 9,
            ContractErrorCode::RefundExceedsFunds => 10,
            ContractErrorCode::DuplicateOperation => 11,
            ContractErrorCode::InvalidExpiry => 12,
            ContractErrorCode::PaymentNotExpired => 13,
            ContractErrorCode::Unknown(code) => code,
        }
    }
}

impl fmt::Display for ContractErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ContractErrorCode::Unknown(code) => write!(f, "unknown code {code}"),
            known => write!(f, "{known:?} ({})", known.code()),
        }
    }
}

/// Status of a submitted transaction as reported by the network.
///
/// # Examples
///
/// ```
/// use tagged_sdk::{RetryPolicy, TxStatus};
///
/// assert!(RetryPolicy::is_status_retryable(TxStatus::Pending));
/// assert!(!RetryPolicy::is_status_retryable(TxStatus::Success));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TxStatus {
    /// The transaction has not been seen yet; safe to poll again.
    NotFound,
    /// The transaction is pending; safe to poll again.
    Pending,
    /// The transaction succeeded; terminal.
    Success,
    /// The transaction failed; terminal.
    Failed,
}

/// The kind of operation being performed. Only `Submit` and `Status` are
/// considered safe to retry; signed operations must never be replayed.
///
/// # Examples
///
/// ```
/// use tagged_sdk::{OperationKind, RetryPolicy};
///
/// assert!(RetryPolicy::is_operation_retryable(OperationKind::Submit));
/// assert!(RetryPolicy::is_operation_retryable(OperationKind::Status));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationKind {
    /// Submitting a (possibly signed) operation to the network.
    Submit,
    /// Polling the status of a previously submitted operation.
    Status,
}

/// Retry policy derived from Soroban error categories and transaction status.
///
/// # Examples
///
/// ```
/// use tagged_sdk::RetryPolicy;
///
/// let policy = RetryPolicy::default();
/// assert_eq!(policy.max_attempts, 3);
/// assert_eq!(policy.delay_for_attempt(2), 400);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    /// Maximum number of attempts (including the first).
    pub max_attempts: u32,
    /// Base delay in milliseconds for exponential backoff.
    pub base_delay_ms: u64,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        RetryPolicy {
            max_attempts: 3,
            base_delay_ms: 100,
        }
    }
}

impl RetryPolicy {
    /// Whether an operation of `kind` may be retried at all.
    ///
    /// Only submission and status polling are safe to repeat. Signed
    /// operations are never replayed, so any other kind is not retryable.
    ///
    /// # Examples
    ///
    /// ```
    /// use tagged_sdk::{OperationKind, RetryPolicy};
    ///
    /// assert!(RetryPolicy::is_operation_retryable(OperationKind::Submit));
    /// assert!(RetryPolicy::is_operation_retryable(OperationKind::Status));
    /// ```
    pub fn is_operation_retryable(kind: OperationKind) -> bool {
        matches!(kind, OperationKind::Submit | OperationKind::Status)
    }

    /// Whether an error is retryable based on its Soroban category.
    ///
    /// # Examples
    ///
    /// ```
    /// use tagged_sdk::{RetryPolicy, SorobanError};
    ///
    /// assert!(RetryPolicy::is_error_retryable(&SorobanError::Timeout));
    /// assert!(RetryPolicy::is_error_retryable(&SorobanError::Unavailable));
    /// assert!(!RetryPolicy::is_error_retryable(&SorobanError::InvalidTransaction));
    /// ```
    pub fn is_error_retryable(err: &SorobanError) -> bool {
        matches!(err, SorobanError::Timeout | SorobanError::Unavailable)
    }

    /// Whether a transaction status warrants another poll.
    ///
    /// # Examples
    ///
    /// ```
    /// use tagged_sdk::{RetryPolicy, TxStatus};
    ///
    /// assert!(RetryPolicy::is_status_retryable(TxStatus::NotFound));
    /// assert!(RetryPolicy::is_status_retryable(TxStatus::Pending));
    /// assert!(!RetryPolicy::is_status_retryable(TxStatus::Failed));
    /// ```
    pub fn is_status_retryable(status: TxStatus) -> bool {
        matches!(status, TxStatus::NotFound | TxStatus::Pending)
    }

    /// Compute the backoff delay for a given attempt (0-indexed).
    ///
    /// # Examples
    ///
    /// ```
    /// use tagged_sdk::RetryPolicy;
    ///
    /// let policy = RetryPolicy { max_attempts: 5, base_delay_ms: 100 };
    /// assert_eq!(policy.delay_for_attempt(0), 100);
    /// assert_eq!(policy.delay_for_attempt(1), 200);
    /// assert_eq!(policy.delay_for_attempt(2), 400);
    /// ```
    pub fn delay_for_attempt(&self, attempt: u32) -> u64 {
        self.base_delay_ms.saturating_mul(1u64 << attempt.min(16))
    }
}

/// A record of an operation that has been submitted, used to guarantee
/// idempotency across retries and duplicate client calls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationRecord {


/* … truncated 10821 chars — edit only what you need near the top … */
