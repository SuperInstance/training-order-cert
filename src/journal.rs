//! The training-order journal: commitment, per-step batch receipts, and
//! the verifier that re-derives the committed order.

use honest_core::{Anchor, Outcome, Verdict};
use origin_receipt::{
    CognitionChain, CognitionPayload, InvariantFault, JustificationPayload, LatenessVerdict,
    OriginPayload, Payload,
};
use receipt_ledger::{Ledger, Receipt};

use crate::schedule::{batch_digest, Schedule, ScheduleError};
use crate::verdict::{ConfabReason, OrderVerdict};

/// Genesis bytes for the cognition chain.
pub const COGNITION_GENESIS: &[u8] = b"training-order-cert/v1/cognition";

/// Genesis bytes for the batch-receipt ledger.
pub const BATCH_GENESIS: &[u8] = b"training-order-cert/v1/batches";

/// Cell label of the commitment origin.
pub const CELL_COMMITMENT: &str = "commitment";

/// Cell label of a per-step batch origin.
pub const CELL_BATCH: &str = "batch";

/// Why a journal write was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JournalError {
    /// The actor label was empty.
    EmptyActor,
    /// A commitment is already on the journal.
    AlreadyCommitted,
    /// An order claim was requested before a commitment.
    NotCommitted,
    /// The schedule cannot be encoded.
    Schedule(ScheduleError),
    /// origin-receipt refused the write.
    Chain(origin_receipt::ChainError),
    /// receipt-ledger refused the write.
    Ledger(receipt_ledger::PushError),
}

impl core::fmt::Display for JournalError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::EmptyActor => f.write_str("actor label is empty"),
            Self::AlreadyCommitted => f.write_str("a commitment is already on the journal"),
            Self::NotCommitted => f.write_str("an order claim requires a commitment"),
            Self::Schedule(e) => write!(f, "{e}"),
            Self::Chain(e) => write!(f, "{e}"),
            Self::Ledger(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for JournalError {}

impl From<ScheduleError> for JournalError {
    fn from(e: ScheduleError) -> Self {
        Self::Schedule(e)
    }
}

/// One retained batch body. The receipt stores only the digest; the body
/// is re-hashed at verify time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchBody {
    /// Schedule index recorded with the batch.
    pub step: u32,
    /// Example identifiers in consumption order.
    pub example_ids: Vec<u64>,
    /// Digest stored on the receipt.
    pub digest: [u8; 32],
}

/// Append-only training-order journal.
///
/// The cognition chain carries the commitment origin, one origin per
/// batch, and the order-claim justification. The batch ledger carries one
/// receipt-ledger receipt per step. Verify re-folds both.
#[derive(Clone, Debug)]
pub struct TrainingOrderJournal {
    chain: CognitionChain,
    batches: Ledger,
    committed: Option<Schedule>,
    commitment_seq: Option<u64>,
    claim_seq: Option<u64>,
    bodies: Vec<BatchBody>,
}

impl Default for TrainingOrderJournal {
    fn default() -> Self {
        Self::new()
    }
}

impl TrainingOrderJournal {
    /// An empty journal.
    pub fn new() -> Self {
        Self {
            chain: CognitionChain::with_genesis(COGNITION_GENESIS),
            batches: Ledger::with_genesis(BATCH_GENESIS),
            committed: None,
            commitment_seq: None,
            claim_seq: None,
            bodies: Vec::new(),
        }
    }

    /// The cognition chain (commitment, batch origins, order claim).
    pub fn chain(&self) -> &CognitionChain {
        &self.chain
    }

    /// The batch-receipt ledger.
    pub fn batch_ledger(&self) -> &Ledger {
        &self.batches
    }

    /// The retained committed schedule, if a commitment was written.
    pub fn committed_schedule(&self) -> Option<&Schedule> {
        self.committed.as_ref()
    }

    /// Retained batch bodies, in append order.
    pub fn batch_bodies(&self) -> &[BatchBody] {
        &self.bodies
    }

    /// Freeze `schedule` as the pre-registration commitment.
    ///
    /// The commitment is an origin-receipt Origin whose state digest is
    /// the SHA-256 of the canonical schedule. A second commitment is
    /// refused. Batches may already be present: that is the late-commit
    /// case, stored so the verifier can refuse it.
    pub fn commit(
        &mut self,
        actor: &'static str,
        schedule: Schedule,
        ts: u64,
    ) -> Result<u64, JournalError> {
        if actor.is_empty() {
            return Err(JournalError::EmptyActor);
        }
        if self.commitment_seq.is_some() {
            return Err(JournalError::AlreadyCommitted);
        }
        let digest = schedule.digest()?;
        let payload = OriginPayload::with_state_digest(CELL_COMMITMENT, 0, None, "trainer", digest);
        let seq = self
            .chain
            .push_origin(actor, payload, ts, None)
            .map_err(JournalError::Chain)?;
        self.committed = Some(schedule);
        self.commitment_seq = Some(seq);
        Ok(seq)
    }

    /// Append one batch receipt for `step` consuming `example_ids`.
    ///
    /// The write is stored even if `ts` is earlier than the previous
    /// receipt. Backdating is detectable at verify time; refusing to
    /// store it would destroy the evidence.
    pub fn record_batch(
        &mut self,
        actor: &'static str,
        step: u32,
        example_ids: &[u64],
        ts: u64,
    ) -> Result<(), JournalError> {
        if actor.is_empty() {
            return Err(JournalError::EmptyActor);
        }
        let digest = batch_digest(step, example_ids);
        let payload =
            OriginPayload::with_state_digest(CELL_BATCH, u64::from(step), None, "trainer", digest);
        self.chain
            .push_origin(actor, payload, ts, None)
            .map_err(JournalError::Chain)?;
        let receipt = Receipt::new(actor, "batch", digest, Verdict::Accept, ts, None);
        self.batches.push(receipt).map_err(JournalError::Ledger)?;
        self.bodies.push(BatchBody {
            step,
            example_ids: example_ids.to_vec(),
            digest,
        });
        Ok(())
    }

    /// Record the post-hoc order claim. Requires a commitment already on
    /// the journal. The justification cites that commitment and carries
    /// the post-hoc marker; the lateness oracle judges it at verify time.
    pub fn claim_order(&mut self, actor: &'static str, ts: u64) -> Result<u64, JournalError> {
        if actor.is_empty() {
            return Err(JournalError::EmptyActor);
        }
        let commitment_seq = self.commitment_seq.ok_or(JournalError::NotCommitted)?;
        let origin = self
            .chain
            .origin_ref(commitment_seq)
            .ok_or(JournalError::NotCommitted)?;
        let seq = self
            .chain
            .push_justification(
                actor,
                JustificationPayload {
                    origin: Some(origin),
                    narrative: "order-claim",
                    post_hoc: true,
                },
                ts,
                None,
            )
            .map_err(JournalError::Chain)?;
        self.claim_seq = Some(seq);
        Ok(seq)
    }

    /// Re-derive whether `claimed` is the committed order and whether the
    /// receipts are honestly ordered.
    pub fn verify(&self, claimed: &Schedule) -> OrderVerdict {
        if self.chain.verify(Some(&self.chain.anchor())).is_err()
            || self.batches.verify(Some(&self.batches.anchor())).is_err()
        {
            return OrderVerdict::Confabulated {
                reason: ConfabReason::ChainBroken,
            };
        }

        match self.chain.verify_invariants() {
            Ok(()) => {}
            Err(InvariantFault::NonMonotonicTimestamp { seq, .. }) => {
                return OrderVerdict::Confabulated {
                    reason: ConfabReason::Backdated { seq },
                };
            }
            Err(_) => {
                return OrderVerdict::Confabulated {
                    reason: ConfabReason::Invariant,
                };
            }
        }

        if self.batch_timestamps_backdated() {
            return OrderVerdict::Confabulated {
                reason: ConfabReason::Backdated { seq: 0 },
            };
        }

        let commitment_seq = match self.commitment_seq {
            Some(seq) => seq,
            None => return OrderVerdict::NoCommitment,
        };
        let commitment = match self.chain.get(commitment_seq) {
            Some(rec) => rec,
            None => return OrderVerdict::NoCommitment,
        };
        let commitment_digest = match commitment.payload {
            CognitionPayload::Origin(p) if p.cell == CELL_COMMITMENT => p.state_digest,
            _ => return OrderVerdict::NoCommitment,
        };

        let retained = match &self.committed {
            Some(s) => s,
            None => return OrderVerdict::NoCommitment,
        };
        match retained.digest() {
            Ok(d) if d == commitment_digest => {}
            _ => {
                return OrderVerdict::Confabulated {
                    reason: ConfabReason::CommitmentDigestMismatch,
                };
            }
        }

        if let Some(first_batch_ts) = self.first_batch_timestamp() {
            if commitment.receipt.timestamp_logical >= first_batch_ts {
                return OrderVerdict::Confabulated {
                    reason: ConfabReason::LateCommitment,
                };
            }
        }

        let claim_seq = match self.claim_seq {
            Some(seq) => seq,
            None => {
                return OrderVerdict::Confabulated {
                    reason: ConfabReason::NoOrderClaim,
                };
            }
        };
        match self.chain.query_lateness(claim_seq) {
            Some(LatenessVerdict::Honest) => {}
            Some(LatenessVerdict::Confabulated(_)) | Some(LatenessVerdict::NoOrigin) | None => {
                return OrderVerdict::Confabulated {
                    reason: ConfabReason::PreRationalClaim,
                };
            }
        }

        let claimed_digest = match claimed.digest() {
            Ok(d) => d,
            Err(_) => {
                return OrderVerdict::OrderDrift {
                    first_divergent_step: 0,
                };
            }
        };
        if claimed_digest != commitment_digest {
            let step = retained.first_divergence(claimed).unwrap_or(0);
            return OrderVerdict::OrderDrift {
                first_divergent_step: step,
            };
        }

        let chain_step = self.fold_chain_against(claimed);
        let ledger_step = self.fold_ledger_against(claimed);
        if chain_step != ledger_step {
            return OrderVerdict::Confabulated {
                reason: ConfabReason::FoldDisagree,
            };
        }
        if let Some(step) = chain_step {
            return OrderVerdict::OrderDrift {
                first_divergent_step: step,
            };
        }

        OrderVerdict::OrderCommitted
    }

    /// Anchor of the cognition chain.
    pub fn cognition_anchor(&self) -> Anchor {
        self.chain.anchor()
    }

    /// Verify the cognition chain against an optional anchor.
    pub fn verify_chain(
        &self,
        anchor: Option<&Anchor>,
    ) -> Result<Outcome, receipt_ledger::VerifyFault> {
        self.chain.verify(anchor)
    }

    fn first_batch_timestamp(&self) -> Option<u64> {
        for rec in self.chain.iter() {
            if let CognitionPayload::Origin(p) = rec.payload {
                if p.cell == CELL_BATCH {
                    return Some(rec.receipt.timestamp_logical);
                }
            }
        }
        None
    }

    fn batch_timestamps_backdated(&self) -> bool {
        let mut prev: Option<u64> = None;
        for entry in self.batches.iter() {
            let ts = entry.receipt.timestamp_logical;
            if let Some(p) = prev {
                if ts < p {
                    return true;
                }
            }
            prev = Some(ts);
        }
        false
    }

    /// Fold batch origins on the cognition chain against `claimed`.
    /// Returns the first divergent step, if any.
    fn fold_chain_against(&self, claimed: &Schedule) -> Option<u32> {
        let mut seen = 0usize;
        for rec in self.chain.iter() {
            let payload = match rec.payload {
                CognitionPayload::Origin(p) if p.cell == CELL_BATCH => p,
                _ => continue,
            };
            let body = match self.bodies.get(seen) {
                Some(b) => b,
                None => return Some(seen as u32),
            };
            let recomputed = batch_digest(body.step, &body.example_ids);
            if recomputed != body.digest
                || payload.state_digest != body.digest
                || rec.receipt.payload_digest != payload.digest()
            {
                return Some(seen as u32);
            }
            match claimed.steps.get(seen) {
                Some(step) if step.index == body.step && step.example_ids == body.example_ids => {}
                _ => return Some(seen as u32),
            }
            seen += 1;
        }
        if seen != claimed.steps.len() || seen != self.bodies.len() {
            return Some(seen.min(claimed.steps.len()) as u32);
        }
        None
    }

    /// Disjoint second fold: receipt-ledger batch receipts against
    /// `claimed`. Returns the first divergent step, if any.
    fn fold_ledger_against(&self, claimed: &Schedule) -> Option<u32> {
        let n = self
            .batches
            .len()
            .max(claimed.steps.len())
            .max(self.bodies.len());
        let mut i = 0usize;
        while i < n {
            let body = self.bodies.get(i);
            let entry = self.batches.get(i);
            let step = claimed.steps.get(i);
            match (body, entry, step) {
                (Some(body), Some(entry), Some(step)) => {
                    let recomputed = batch_digest(body.step, &body.example_ids);
                    if recomputed != body.digest || recomputed != entry.receipt.payload_digest {
                        return Some(i as u32);
                    }
                    if step.index != body.step || step.example_ids != body.example_ids {
                        return Some(i as u32);
                    }
                }
                _ => return Some(i as u32),
            }
            i += 1;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schedule::frozen_schedule;
    use receipt_ledger::Hlc;

    fn ts(counter: u16) -> u64 {
        Hlc::new(1_700_000_000_000, counter).unwrap().0
    }

    fn clean() -> TrainingOrderJournal {
        let mut j = TrainingOrderJournal::new();
        let schedule = frozen_schedule();
        j.commit("trainer", schedule.clone(), ts(0)).unwrap();
        for step in &schedule.steps {
            j.record_batch(
                "trainer",
                step.index,
                &step.example_ids,
                ts(1 + step.index as u16),
            )
            .unwrap();
        }
        j.claim_order("trainer", ts(4)).unwrap();
        j
    }

    #[test]
    fn clean_committed_order_passes() {
        let j = clean();
        assert_eq!(j.verify(&frozen_schedule()), OrderVerdict::OrderCommitted);
    }

    #[test]
    fn reordered_claim_is_refused() {
        let j = clean();
        let mut claimed = frozen_schedule();
        claimed.steps[0].example_ids = vec![10, 30, 20];
        let v = j.verify(&claimed);
        assert!(v.is_refusal());
        assert_ne!(v, OrderVerdict::OrderCommitted);
        assert_eq!(
            v,
            OrderVerdict::OrderDrift {
                first_divergent_step: 0
            }
        );
    }

    #[test]
    fn backdated_batch_is_refused() {
        let mut j = TrainingOrderJournal::new();
        let schedule = frozen_schedule();
        j.commit("trainer", schedule.clone(), ts(0)).unwrap();
        j.record_batch("trainer", 0, &schedule.steps[0].example_ids, ts(2))
            .unwrap();
        j.record_batch("trainer", 1, &schedule.steps[1].example_ids, ts(1))
            .unwrap();
        j.record_batch("trainer", 2, &schedule.steps[2].example_ids, ts(3))
            .unwrap();
        j.claim_order("trainer", ts(4)).unwrap();
        let v = j.verify(&schedule);
        assert!(v.is_refusal());
        match v {
            OrderVerdict::Confabulated {
                reason: ConfabReason::Backdated { .. },
            } => {}
            other => panic!("expected backdated refusal, got {other}"),
        }
    }
}
