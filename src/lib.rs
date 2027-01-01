//! # training-order-cert
//!
//! Pre-registered training-example-order commitments with per-step batch
//! receipts. A post-hoc fabricated order is refused.
//!
//! This crate certifies the **commitment**: that a declared example order
//! was frozen before training receipts, and that the recorded batches
//! follow that freeze. It does **not** certify AdapterTrace's statistical
//! unlearning or influence test. No model is trained.
//!
//! The journal composes three published crates:
//!
//! - `honest-core` 0.1.2 for domain-separated SHA-256 and the closed
//!   verdict vocabulary;
//! - `receipt-ledger` 0.1.0 for the per-step batch receipt chain;
//! - `origin-receipt` 0.1.0 for the commitment origin, the order-claim
//!   justification, and the lateness / backdating oracle.
//!
//! Verdicts: [`OrderVerdict::OrderCommitted`],
//! [`OrderVerdict::Confabulated`], [`OrderVerdict::NoCommitment`],
//! [`OrderVerdict::OrderDrift`] (names the first divergent step).
//!
//! ```
//! use training_order_cert::{frozen_schedule, OrderVerdict, TrainingOrderJournal};
//! use training_order_cert::Hlc;
//!
//! let ts = |counter: u16| Hlc::new(1_700_000_000_000, counter).unwrap().0;
//! let schedule = frozen_schedule();
//!
//! let mut journal = TrainingOrderJournal::new();
//! journal.commit("trainer", schedule.clone(), ts(0)).unwrap();
//! for step in &schedule.steps {
//!     journal
//!         .record_batch("trainer", step.index, &step.example_ids, ts(1 + step.index as u16))
//!         .unwrap();
//! }
//! journal.claim_order("trainer", ts(4)).unwrap();
//! assert_eq!(journal.verify(&schedule), OrderVerdict::OrderCommitted);
//!
//! let mut reordered = schedule.clone();
//! reordered.steps[0].example_ids = vec![10, 30, 20];
//! assert!(journal.verify(&reordered).is_refusal());
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod journal;
pub mod schedule;
pub mod verdict;

pub use journal::{
    BatchBody, JournalError, TrainingOrderJournal, BATCH_GENESIS, CELL_BATCH, CELL_COMMITMENT,
    COGNITION_GENESIS,
};
pub use schedule::{
    batch_digest, encode_batch, frozen_schedule, LearningRate, Schedule, ScheduleError, Step,
};
pub use verdict::{ConfabReason, OrderVerdict};

pub use origin_receipt::{ConfabulationReason, InvariantFault, LatenessVerdict};
pub use receipt_ledger::{
    digest_hex, payload_sha256, Anchor, Digest, Hlc, Outcome, Receipt, Verdict,
};

/// Domain separator for this crate's identity.
pub const DOMAIN: &[u8] = b"training-order-cert/v1";

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;
