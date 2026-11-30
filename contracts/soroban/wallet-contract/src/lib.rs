#![no_std]

use soroban_sdk::{contract, contracterror, contractevent, contractimpl, contracttype, panic_with_error, token, Address, Env, Map, Symbol, Vec};

/// Instance storage layout version. Bump it, and add a matching entry to
/// `compatibility.json`, whenever the `DataKey` layout changes.
const STORAGE_SCHEMA_VERSION: u32 = 1;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum WalletError {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    InvalidThreshold = 3,
    DuplicateSigner = 4,
    UnknownSigner = 5,
    LastSigner = 6,
    UnsupportedToken = 7,
    InvalidWithdrawal = 8,
    DestinationNotAllowed = 9,
    UnknownProposal = 10,
    DuplicateApproval = 11,
    InsufficientApprovals = 12,
    StaleProposal = 13,
    ProposalExecuted = 14,
    Unauthorized = 15,
    ReentrancyDetected = 16,
    InvalidRotation = 17,
    ProposalExpired = 18,
    ApprovalNotFound = 19,
    InsufficientAvailableBalance = 20,
    ProposalNotExpired = 21,
    ProposalReleased = 22,
    InvalidMemo = 23,
}

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Signers,
    Threshold,
    NextNonce,
    ExecutionNonce,
    Proposal(u64),
    Approval(u64, Address),
    SupportedToken(Address),
    MaxWithdrawal,
    RestrictedDestinations,
    AllowedDestination(Address),
    PendingAdmin,
    Reserved(Address),
    Released(u64),
    MaxProposalAgeLedgers,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WithdrawalProposal {
    pub id: u64,
    pub nonce: u64,
    pub proposer: Address,
    pub token: Address,
    pub destination: Address,
    pub amount: i128,
    pub expiry: u64,
    pub approval_count: u32,
    pub executed: bool,
    pub memo: Option<Symbol>,
    pub destination_tag: Option<u32>,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WithdrawalProposed {
    #[topic]
    pub event_type: Symbol,
    #[topic]
    pub schema_version: u32,
    #[topic]
    pub proposal_id: u64,
    pub nonce: u64,
    pub proposer: Address,
    pub token: Address,
    pub destination: Address,
    pub amount: i128,
    pub expiry: u64,
    pub memo: Option<Symbol>,
    pub destination_tag: Option<u32>,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WithdrawalApproved {
    #[topic]
    pub event_type: Symbol,
    #[topic]
    pub schema_version: u32,
    #[topic]
    pub proposal_id: u64,
    pub signer: Address,
    pub approval_count: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WithdrawalExecuted {
    #[topic]
    pub event_type: Symbol,
    #[topic]
    pub schema_version: u32,
    #[topic]
    pub proposal_id: u64,
    pub nonce: u64,
    pub destination: Address,
    pub token: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdminRotated {
    #[topic]
    pub event_type: Symbol,
    #[topic]
    pub schema_version: u32,
    pub old_admin: Address,
    pub new_admin: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdminRotationProposed {
    #[topic]
    pub event_type: Symbol,
    #[topic]
    pub schema_version: u32,
    pub current_admin: Address,
    pub proposed_admin: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WithdrawalApprovalRevoked {
    #[topic]
    pub event_type: Symbol,
    #[topic]
    pub schema_version: u32,
    #[topic]
    pub proposal_id: u64,
    pub signer: Address,
    pub approval_count: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WithdrawalReleased {
    #[topic]
    pub event_type: Symbol,
    #[topic]
    pub schema_version: u32,
    #[topic]
    pub proposal_id: u64,
    pub token: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CircuitBreakerTripped {
    #[topic]
    pub event_type: Symbol,
    #[topic]
    pub schema_version: u32,
    pub tripped_by: Address,
    pub active: bool,
}

#[contract]
pub struct WalletContract;

#[contractimpl]
impl WalletContract {
    /// One-time setup. Stores the admin, signer set, approval threshold, the
    /// per-proposal withdrawal cap, and the destination policy. Requires `admin`
    /// authorization. Fails with `AlreadyInitialized` on a second call,
    /// `InvalidThreshold` unless `1 <= threshold <= signers.len()`,
    /// `InvalidWithdrawal` if `max_withdrawal <= 0`, and `DuplicateSigner` if a
    /// signer appears more than once.
    pub fn initialize(
        env: Env,
        admin: Address,
        signers: Vec<Address>,
        threshold: u32,
        max_withdrawal: i128,
        restrict_destinations: bool,
    ) {
        if env.storage().instance().has(&DataKey::Admin) {
            fail(&env, WalletError::AlreadyInitialized);
        }
        admin.require_auth();
        validate_threshold(&env, signers.len(), threshold);
        if max_withdrawal <= 0 {
            fail(&env, WalletError::InvalidWithdrawal);
        }
        let mut unique = Map::<Address, bool>::new(&env);
        for signer in signers.iter() {
            if unique.contains_key(signer.clone()) {
                fail(&env, WalletError::DuplicateSigner);
            }
            unique.set(signer, true);
        }
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::Signers, &unique);
        env.storage().instance().set(&DataKey::Threshold, &threshold);
        env.storage().instance().set(&DataKey::NextNonce, &0_u64);
        env.storage().instance().set(&DataKey::ExecutionNonce, &0_u64);
        env.storage().instance().set(&DataKey::MaxWithdrawal, &max_withdrawal);
        env.storage().instance().set(&DataKey::RestrictedDestinations, &restrict_destinations);
    }

    /// Propose `new_admin` as the next admin. Only the current admin may call
    /// this. A later proposal overwrites an earlier pending one. Emits
    /// `AdminRotationProposed` on every successful call. Fails with
    /// `InvalidRotation` if `new_admin` equals the caller. The rotation takes
    /// effect only when the pending admin calls `execute_admin_rotation`.
    pub fn propose_admin_rotation(env: Env, caller: Address, new_admin: Address) {
        require_admin(&env, &caller);
        if caller == new_admin {
            fail(&env, WalletError::InvalidRotation);
        }
        env.storage().instance().set(&DataKey::PendingAdmin, &new_admin);
        AdminRotationProposed {
            event_type: Symbol::new(&env, "wallet_admin_rotation_proposed"),
            schema_version: 1,
            current_admin: caller,
            proposed_admin: new_admin,
        }
        .publish(&env);
    }

    /// Completes a pending admin rotation. The caller must authorize and must be
    /// the pending admin. Fails with `InvalidRotation` if no rotation is pending
    /// and `Unauthorized` for any other caller. Emits `wallet_admin_rotated`.
    pub fn execute_admin_rotation(env: Env, caller: Address) {
        require_initialized(&env);
        caller.require_auth();
        let pending_admin: Address = env.storage().instance().get(&DataKey::PendingAdmin).unwrap_or_else(|| fail(&env, WalletError::InvalidRotation));
        if caller != pending_admin {
            fail(&env, WalletError::Unauthorized);
        }
        let old_admin: Address = env.storage().instance().get(&DataKey::Admin).unwrap();
        env.storage().instance().set(&DataKey::Admin, &pending_admin);
        env.storage().instance().remove(&DataKey::PendingAdmin);
        
        AdminRotated {
            event_type: Symbol::new(&env, "wallet_admin_rotated"),
            schema_version: 1,
            old_admin,
            new_admin: pending_admin,
        }
        .publish(&env);
    }

    /// Add an active signer. The stored threshold is re-validated against the
    /// post-update signer count, so every signer update enforces the same rule.
    pub fn add_signer(env: Env, caller: Address, signer: Address) {
        require_admin(&env, &caller);
        let mut signers = get_signers(&env);
        if signers.contains_key(signer.clone()) {
            fail(&env, WalletError::DuplicateSigner);
        }
        signers.set(signer, true);
        let threshold: u32 = env.storage().instance().get(&DataKey::Threshold).unwrap();
        validate_threshold(&env, signers.len(), threshold);
        env.storage().instance().set(&DataKey::Signers, &signers);
    }

    /// Remove an active signer.
    ///
    /// Recovery rule: the removal fails with `InvalidThreshold` if the remaining
    /// signer count would fall below the current threshold. To remove a lost or
    /// compromised signer, the admin first lowers the threshold with
    /// `set_threshold`, then calls `remove_signer`.
    pub fn remove_signer(env: Env, caller: Address, signer: Address) {
        require_admin(&env, &caller);
        let mut signers = get_signers(&env);
        if !signers.contains_key(signer.clone()) {
            fail(&env, WalletError::UnknownSigner);
        }
        if signers.len() <= 1 {
            fail(&env, WalletError::LastSigner);
        }
        signers.remove(signer);
        let threshold: u32 = env.storage().instance().get(&DataKey::Threshold).unwrap();
        validate_threshold(&env, signers.len(), threshold);
        env.storage().instance().set(&DataKey::Signers, &signers);
    }

    /// Set the approval threshold. Must satisfy `1 <= threshold <= active signers`.
    pub fn set_threshold(env: Env, caller: Address, threshold: u32) {
        require_admin(&env, &caller);
        validate_threshold(&env, get_signers(&env).len(), threshold);
        env.storage().instance().set(&DataKey::Threshold, &threshold);
    }

    /// Allows or disallows `token` for new withdrawal proposals. Admin only.
    /// Existing proposals are not affected.
    pub fn set_token_supported(env: Env, caller: Address, token: Address, supported: bool) {
        require_admin(&env, &caller);
        env.storage().instance().set(&DataKey::SupportedToken(token), &supported);
    }

    /// Sets the per-proposal withdrawal cap and whether destinations must be on
    /// the allowlist. Admin only. Fails with `InvalidWithdrawal` if
    /// `max_withdrawal <= 0`.
    pub fn set_withdrawal_policy(
        env: Env,
        caller: Address,
        max_withdrawal: i128,
        restrict_destinations: bool,
    ) {
        require_admin(&env, &caller);
        if max_withdrawal <= 0 {
            fail(&env, WalletError::InvalidWithdrawal);
        }
        env.storage().instance().set(&DataKey::MaxWithdrawal, &max_withdrawal);
        env.storage().instance().set(&DataKey::RestrictedDestinations, &restrict_destinations);
    }

    /// Adds or removes `destination` from the allowlist. The allowlist is enforced
    /// only while destination restriction is enabled. Admin only.
    pub fn set_destination_allowed(env: Env, caller: Address, destination: Address, allowed: bool) {
        require_admin(&env, &caller);
        env.storage().instance().set(&DataKey::AllowedDestination(destination), &allowed);
    }

    /// Creates a withdrawal proposal and reserves `amount` of `token_address`.
    /// The proposer must be an active signer and counts as the first approval.
    /// Returns the proposal id, which equals its execution nonce.
    ///
    /// Checks run in this order: token supported (`UnsupportedToken`),
    /// `0 < amount <= max_withdrawal` (`InvalidWithdrawal`), `expiry` in the
    /// future (`ProposalExpired`), destination allowlisted when restricted
    /// (`DestinationNotAllowed`), and `amount` within the balance minus existing
    /// reservations (`InsufficientAvailableBalance`). Emits
    /// `wallet_withdrawal_proposed`.
    pub fn propose_withdrawal(
        env: Env,
        proposer: Address,
        token_address: Address,
        destination: Address,
        amount: i128,
        expiry: u64,
        memo: Option<Symbol>,
        destination_tag: Option<u32>,
    ) -> u64 {
        require_signer(&env, &proposer);
        if env.storage().instance().get::<_, bool>(&DataKey::CircuitBreaker).unwrap_or(false) {
            fail(&env, WalletError::CircuitBreakerActive);
        }
        if !env.storage().instance().get(&DataKey::SupportedToken(token_address.clone())).unwrap_or(false) {
            fail(&env, WalletError::UnsupportedToken);
        }
        let max_withdrawal: i128 = env.storage().instance().get(&DataKey::MaxWithdrawal).unwrap();
        if amount <= 0 || amount > max_withdrawal {
            fail(&env, WalletError::InvalidWithdrawal);
        }
        if expiry <= env.ledger().timestamp() {
            fail(&env, WalletError::ProposalExpired);
        }
        let restricted: bool = env.storage().instance().get(&DataKey::RestrictedDestinations).unwrap_or(false);
        if restricted && !env.storage().instance().get(&DataKey::AllowedDestination(destination.clone())).unwrap_or(false) {
            fail(&env, WalletError::DestinationNotAllowed);
        }
        let reserved = get_reserved(&env, &token_address);
        // `balance` is an external token call too; keep the withdrawal state
        // locked while it runs in case a non-standard token calls back.
        enter_reentrancy_guard(&env);
        let balance = token::Client::new(&env, &token_address).balance(&env.current_contract_address());
        leave_reentrancy_guard(&env);
        if balance - reserved < amount {
            fail(&env, WalletError::InsufficientAvailableBalance);
        }
        set_reserved(&env, &token_address, reserved + amount);
        let id: u64 = env.storage().instance().get(&DataKey::NextNonce).unwrap_or(0);
        let proposal = WithdrawalProposal {
            id,
            nonce: id,
            proposer: proposer.clone(),
            token: token_address,
            destination,
            amount,
            expiry,
            approval_count: 1,
            executed: false,
            memo: memo.clone(),
            destination_tag,
        };
        env.storage().instance().set(&DataKey::Proposal(id), &proposal);
        env.storage().instance().set(&DataKey::Approval(id, proposer), &true);
        env.storage().instance().set(&DataKey::NextNonce, &(id + 1));
        WithdrawalProposed {
            event_type: Symbol::new(&env, "wallet_withdrawal_proposed"),
            schema_version: 1,
            proposal_id: id,
            nonce: proposal.nonce,
            proposer: proposal.proposer,
            token: proposal.token,
            destination: proposal.destination,
            amount: proposal.amount,
            expiry: proposal.expiry,
            memo,
            destination_tag,
        }
        .publish(&env);
        id
    }

    /// Records `signer`'s approval of a live, unexecuted proposal. The signer must
    /// be an active signer and may approve each proposal once. Fails with
    /// `StaleProposal` when the proposal's nonce is below the execution nonce,
    /// `ProposalExpired` at or after `expiry`, `ProposalExecuted`, and
    /// `DuplicateApproval`. Emits `wallet_withdrawal_approved`.
    pub fn approve(env: Env, signer: Address, proposal_id: u64) {
        require_signer(&env, &signer);
        ensure_not_reentrant(&env);
        let mut proposal = get_proposal(&env, proposal_id);
        let execution_nonce: u64 = env.storage().instance().get(&DataKey::ExecutionNonce).unwrap_or(0);
        if proposal.nonce < execution_nonce {
            fail(&env, WalletError::StaleProposal);
        }
        if env.ledger().timestamp() >= proposal.expiry {
            fail(&env, WalletError::ProposalExpired);
        }
        check_ledger_freshness(&env, proposal.created_sequence);
        if proposal.executed {
            fail(&env, WalletError::ProposalExecuted);
        }
        let approval_key = DataKey::Approval(proposal_id, signer.clone());
        if env.storage().instance().get(&approval_key).unwrap_or(false) {
            fail(&env, WalletError::DuplicateApproval);
        }
        env.storage().instance().set(&approval_key, &true);
        proposal.approval_count += 1;
        env.storage().instance().set(&DataKey::Proposal(proposal_id), &proposal);
        WithdrawalApproved {
            event_type: Symbol::new(&env, "wallet_withdrawal_approved"),
            schema_version: 1,
            proposal_id,
            signer,
            approval_count: proposal.approval_count,
        }
        .publish(&env);
    }

    /// Revoke a previously granted approval for a pending proposal.
    ///
    /// The signer must be an authorized signer and must have previously approved
    /// the proposal. The proposal must not be executed or expired.
    /// This allows signers to withdraw their delegated approval before execution.
    pub fn revoke_approval(env: Env, signer: Address, proposal_id: u64) {
        require_signer(&env, &signer);
        ensure_not_reentrant(&env);
        let mut proposal = get_proposal(&env, proposal_id);
        let execution_nonce: u64 = env.storage().instance().get(&DataKey::ExecutionNonce).unwrap_or(0);
        if proposal.nonce < execution_nonce {
            fail(&env, WalletError::StaleProposal);
        }
        if env.ledger().timestamp() >= proposal.expiry {
            fail(&env, WalletError::ProposalExpired);
        }
        if proposal.executed {
            fail(&env, WalletError::ProposalExecuted);
        }
        let approval_key = DataKey::Approval(proposal_id, signer.clone());
        if !env.storage().instance().get(&approval_key).unwrap_or(false) {
            fail(&env, WalletError::ApprovalNotFound);
        }
        env.storage().instance().remove(&approval_key);
        proposal.approval_count -= 1;
        env.storage().instance().set(&DataKey::Proposal(proposal_id), &proposal);
        WithdrawalApprovalRevoked {
            event_type: Symbol::new(&env, "wallet_appr_revoked"),
            schema_version: 1,
            proposal_id,
            signer,
            approval_count: proposal.approval_count,
        }
        .publish(&env);
    }

    /// Transfers a proposal's reserved funds to its destination once approvals
    /// reach the threshold. The caller must be an active signer. Proposals
    /// execute strictly in nonce order: only the proposal whose nonce equals the
    /// execution nonce may run. Fails with `StaleProposal`, `ProposalExpired`,
    /// `ProposalExecuted`, `InsufficientApprovals`, or `ReentrancyDetected`.
    /// Emits `wallet_withdrawal_executed`.
    pub fn execute(env: Env, caller: Address, proposal_id: u64) {
        require_signer(&env, &caller);
        if env.storage().instance().get::<_, bool>(&DataKey::CircuitBreaker).unwrap_or(false) {
            fail(&env, WalletError::CircuitBreakerActive);
        }
        let mut proposal = get_proposal(&env, proposal_id);
        let execution_nonce: u64 = env.storage().instance().get(&DataKey::ExecutionNonce).unwrap_or(0);
        if proposal.nonce != execution_nonce {
            fail(&env, WalletError::StaleProposal);
        }
        if env.ledger().timestamp() >= proposal.expiry {
            fail(&env, WalletError::ProposalExpired);
        }
        if proposal.executed {
            fail(&env, WalletError::ProposalExecuted);
        }
        check_ledger_freshness(&env, proposal.created_sequence);
        let threshold: u32 = env.storage().instance().get(&DataKey::Threshold).unwrap();
        if proposal.approval_count < threshold {
            fail(&env, WalletError::InsufficientApprovals);
        }

        // Apply effects before the external token call. If transfer fails,
        // Soroban rolls back these writes and the guard in the same invocation.
        enter_reentrancy_guard(&env);
        set_reserved(&env, &proposal.token, get_reserved(&env, &proposal.token) - proposal.amount);
        proposal.executed = true;
        env.storage().instance().set(&DataKey::Proposal(proposal_id), &proposal);
        env.storage().instance().set(&DataKey::ExecutionNonce, &(execution_nonce + 1));

        token::Client::new(&env, &proposal.token).transfer(
            &env.current_contract_address(),
            &proposal.destination,
            &proposal.amount,
        );

        leave_reentrancy_guard(&env);
        WithdrawalExecuted {
            event_type: Symbol::new(&env, "wallet_withdrawal_executed"),
            schema_version: 1,
            proposal_id: proposal.id,
            nonce: proposal.nonce,
            destination: proposal.destination,
            token: proposal.token,
            amount: proposal.amount,
        }
        .publish(&env);
    }

    /// Frees the funds reserved by a proposal that expired without executing.
    ///
    /// Permissionless: it only returns the reserved amount to the available
    /// balance and never moves tokens. Each proposal can be released once.
    /// Fails with `ProposalNotExpired` while the proposal is still live,
    /// `ProposalExecuted` if it executed (its reservation was already freed),
    /// and `ProposalReleased` if it was already released.
    pub fn release_withdrawal(env: Env, proposal_id: u64) {
        ensure_not_reentrant(&env);
        let proposal = get_proposal(&env, proposal_id);
        if env.ledger().timestamp() < proposal.expiry {
            fail(&env, WalletError::ProposalNotExpired);
        }
        if proposal.executed {
            fail(&env, WalletError::ProposalExecuted);
        }
        let released_key = DataKey::Released(proposal_id);
        if env.storage().instance().get(&released_key).unwrap_or(false) {
            fail(&env, WalletError::ProposalReleased);
        }
        env.storage().instance().set(&released_key, &true);
        set_reserved(&env, &proposal.token, get_reserved(&env, &proposal.token) - proposal.amount);
        WithdrawalReleased {
            event_type: Symbol::new(&env, "wallet_withdrawal_released"),
            schema_version: 1,
            proposal_id,
            token: proposal.token,
            amount: proposal.amount,
        }
        .publish(&env);
    }

    /// Total amount of `token` reserved by live proposals. The spendable balance
    /// for new proposals is the wallet's token balance minus this value.
    pub fn reserved_balance(env: Env, token: Address) -> i128 {
        get_reserved(&env, &token)
    }

    /// Current admin, or `None` before `initialize`.
    pub fn admin(env: Env) -> Option<Address> {
        env.storage().instance().get(&DataKey::Admin)
    }

    /// Address proposed by the current admin and not yet executed, if any.
    pub fn pending_admin(env: Env) -> Option<Address> {
        env.storage().instance().get(&DataKey::PendingAdmin)
    }

    /// Returns whether `signer` is in the active signer set.
    pub fn is_signer(env: Env, signer: Address) -> bool {
        get_signers(&env).contains_key(signer)
    }

    /// Returns the current approval threshold, or `0` before initialization.
    pub fn threshold(env: Env) -> u32 {
        env.storage().instance().get(&DataKey::Threshold).unwrap_or(0)
    }

    /// Returns the stored proposal. Fails with `UnknownProposal` if the id does
    /// not exist.
    pub fn proposal(env: Env, proposal_id: u64) -> WithdrawalProposal {
        get_proposal(&env, proposal_id)
    }

    /// Returns the nonce of the next proposal that may execute.
    pub fn execution_nonce(env: Env) -> u64 {
        env.storage().instance().get(&DataKey::ExecutionNonce).unwrap_or(0)
    }

    /// Storage layout version this build reads and writes. Compare it with the
    /// `storage_schemas` entries in `compatibility.json` before upgrading.
    pub fn storage_schema_version(_env: Env) -> u32 {
        STORAGE_SCHEMA_VERSION
    }

    /// Sets the maximum ledger-sequence age for proposals. Admin only.
    /// Approve and execute fail with `LedgerSequenceTooOld` for older proposals.
    pub fn set_max_proposal_age(env: Env, caller: Address, max_age_ledgers: u32) {
        require_admin(&env, &caller);
        env.storage().instance().set(&DataKey::MaxProposalAgeLedgers, &max_age_ledgers);
    }
}

fn get_signers(env: &Env) -> Map<Address, bool> {
    env.storage().instance().get(&DataKey::Signers).unwrap_or(Map::new(env))
}

fn get_reserved(env: &Env, token: &Address) -> i128 {
    env.storage().instance().get(&DataKey::Reserved(token.clone())).unwrap_or(0)
}

fn set_reserved(env: &Env, token: &Address, amount: i128) {
    env.storage().instance().set(&DataKey::Reserved(token.clone()), &amount);
}

fn ensure_not_reentrant(env: &Env) {
    let key = Symbol::new(env, "reentrancy_guard");
    if env.storage().instance().get::<_, bool>(&key).unwrap_or(false) {
        fail(env, WalletError::ReentrancyDetected);
    }
}

fn enter_reentrancy_guard(env: &Env) {
    ensure_not_reentrant(env);
    env.storage().instance().set(&Symbol::new(env, "reentrancy_guard"), &true);
}

fn leave_reentrancy_guard(env: &Env) {
    env.storage().instance().remove(&Symbol::new(env, "reentrancy_guard"));
}

fn get_proposal(env: &Env, proposal_id: u64) -> WithdrawalProposal {
    env.storage().instance().get(&DataKey::Proposal(proposal_id)).unwrap_or_else(|| fail(env, WalletError::UnknownProposal))
}

fn validate_threshold(env: &Env, signer_count: u32, threshold: u32) {
    if threshold == 0 || threshold > signer_count {
        fail(env, WalletError::InvalidThreshold);
    }
}

fn require_admin(env: &Env, caller: &Address) {
    caller.require_auth();
    let admin: Address = env.storage().instance().get(&DataKey::Admin).unwrap_or_else(|| fail(env, WalletError::NotInitialized));
    if *caller != admin {
        fail(env, WalletError::Unauthorized);
    }
}

fn require_initialized(env: &Env) {
    if !env.storage().instance().has(&DataKey::Admin) {
        fail(env, WalletError::NotInitialized);
    }
}

fn require_signer(env: &Env, signer: &Address) {
    require_initialized(env);
    signer.require_auth();
    if !get_signers(env).contains_key(signer.clone()) {
        fail(env, WalletError::UnknownSigner);
    }
}

fn fail(env: &Env, error: WalletError) -> ! {
    panic_with_error!(env, error)
}

fn check_ledger_freshness(env: &Env, created_sequence: u32) {
    let max_age: u32 = env.storage().instance().get(&DataKey::MaxProposalAgeLedgers).unwrap_or(1000);
    let age = env.ledger().sequence().saturating_sub(created_sequence);
    if age > max_age {
        fail(env, WalletError::LedgerSequenceTooOld);
    }
}

#[cfg(test)]
mod test;