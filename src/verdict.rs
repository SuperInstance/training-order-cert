//! Closed verdict vocabulary for the order-commitment certificate.

use honest_core::{Refusal, Verdict};

/// Why a journal is refused as confabulated rather than drifted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConfabReason {
    /// The commitment is not strictly earlier than the first training
    /// receipt: the order was frozen after consumption began.
    LateCommitment,
    /// A receipt claims an earlier logical time than its predecessor.
    Backdated {
        /// Position of the backdated record on the cognition chain.
        seq: u64,
    },
    /// The order-claim justification is not strictly later than the
    /// commitment, or otherwise fails the lateness oracle.
    PreRationalClaim,
    /// The order claim is missing.
    NoOrderClaim,
    /// The retained schedule no longer hashes to the commitment digest.
    CommitmentDigestMismatch,
    /// The cognition chain or the batch ledger failed hash-chain verify.
    ChainBroken,
    /// The cognition-chain fold and the receipt-ledger fold named
    /// different first divergent steps.
    FoldDisagree,
    /// origin-receipt refused the chain's causal ordering for a reason
    /// other than a backdated timestamp.
    Invariant,
}

impl ConfabReason {
    /// Stable wire code.
    pub const fn code(self) -> &'static str {
        match self {
            Self::LateCommitment => "CONFAB-LATE-COMMITMENT",
            Self::Backdated { .. } => "CONFAB-BACKDATED",
            Self::PreRationalClaim => "CONFAB-PRE-RATIONAL-CLAIM",
            Self::NoOrderClaim => "CONFAB-NO-ORDER-CLAIM",
            Self::CommitmentDigestMismatch => "CONFAB-COMMITMENT-DIGEST",
            Self::ChainBroken => "CONFAB-CHAIN-BROKEN",
            Self::FoldDisagree => "CONFAB-FOLD-DISAGREE",
            Self::Invariant => "CONFAB-INVARIANT",
        }
    }
}

impl core::fmt::Display for ConfabReason {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Backdated { seq } => write!(f, "CONFAB-BACKDATED (seq {seq})"),
            other => f.write_str(other.code()),
        }
    }
}

/// Verdict of the order-commitment verifier.
///
/// This crate certifies the commitment. It does not certify AdapterTrace's
/// statistical test.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OrderVerdict {
    /// The claimed order matches the pre-registered commitment, the
    /// journal followed that order, the commitment is strictly earlier
    /// than the first training receipt, and no receipt is backdated.
    OrderCommitted,
    /// The commitment or a receipt is late, backdated, or otherwise
    /// presented as if it preceded the training it claims to freeze.
    Confabulated {
        /// Why the journal confabulates.
        reason: ConfabReason,
    },
    /// No commitment origin is present.
    NoCommitment,
    /// The claimed or recorded order is not the committed order. Names
    /// the first divergent step.
    OrderDrift {
        /// First step at which the recorded or claimed order diverges.
        first_divergent_step: u32,
    },
}

impl OrderVerdict {
    /// Stable wire code.
    pub const fn code(self) -> &'static str {
        match self {
            Self::OrderCommitted => "ORDER-COMMITTED",
            Self::Confabulated { .. } => "ORDER-CONFABULATED",
            Self::NoCommitment => "ORDER-NO-COMMITMENT",
            Self::OrderDrift { .. } => "ORDER-DRIFT",
        }
    }

    /// Whether this verdict is a refusal. Only [`Self::OrderCommitted`]
    /// is an accept.
    pub const fn is_refusal(self) -> bool {
        !matches!(self, Self::OrderCommitted)
    }

    /// Map to an `honest_core` verdict.
    pub const fn to_verdict(self) -> Verdict {
        match self {
            Self::OrderCommitted => Verdict::Accept,
            Self::Confabulated { .. } => Verdict::Refuse {
                why: Refusal::Inconsistent,
                cert: None,
            },
            Self::NoCommitment => Verdict::Refuse {
                why: Refusal::UncertifiedClaim,
                cert: None,
            },
            Self::OrderDrift { .. } => Verdict::Refuse {
                why: Refusal::Inconsistent,
                cert: None,
            },
        }
    }
}

impl core::fmt::Display for OrderVerdict {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::OrderCommitted => f.write_str("ORDER-COMMITTED"),
            Self::Confabulated { reason } => write!(f, "ORDER-CONFABULATED ({reason})"),
            Self::NoCommitment => f.write_str("ORDER-NO-COMMITMENT"),
            Self::OrderDrift {
                first_divergent_step,
            } => write!(
                f,
                "ORDER-DRIFT (first divergent step {first_divergent_step})"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_order_committed_accepts() {
        assert!(!OrderVerdict::OrderCommitted.is_refusal());
        assert!(OrderVerdict::NoCommitment.is_refusal());
        assert!(OrderVerdict::OrderDrift {
            first_divergent_step: 1
        }
        .is_refusal());
        assert!(OrderVerdict::Confabulated {
            reason: ConfabReason::LateCommitment
        }
        .is_refusal());
        assert_eq!(OrderVerdict::OrderCommitted.to_verdict(), Verdict::Accept);
        assert_eq!(OrderVerdict::OrderCommitted.code(), "ORDER-COMMITTED");
        assert_eq!(
            OrderVerdict::OrderDrift {
                first_divergent_step: 1
            }
            .to_string(),
            "ORDER-DRIFT (first divergent step 1)"
        );
    }
}
