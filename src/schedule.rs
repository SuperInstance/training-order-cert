//! Canonical schedule encoding: example order plus an exact-rational
//! learning rate per step. No floats.

use receipt_ledger::{payload_sha256, Digest};

/// Exact-rational learning rate. `den` must be non-zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LearningRate {
    /// Numerator.
    pub num: i64,
    /// Denominator. Zero is refused.
    pub den: u64,
}

impl LearningRate {
    /// A rate `num/den`. `None` if `den` is zero.
    pub const fn new(num: i64, den: u64) -> Option<Self> {
        if den == 0 {
            None
        } else {
            Some(Self { num, den })
        }
    }
}

/// One training step: the examples consumed, in order, and the learning
/// rate applied at that step.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Step {
    /// Schedule index. Must equal the step's position at commit time.
    pub index: u32,
    /// Example identifiers in consumption order.
    pub example_ids: Vec<u64>,
    /// Learning rate at this step.
    pub lr: LearningRate,
}

/// Declared example-consumption schedule.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Schedule {
    /// Steps in training order.
    pub steps: Vec<Step>,
}

/// Why a schedule cannot be encoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScheduleError {
    /// A learning-rate denominator is zero.
    ZeroDenominator {
        /// Step index whose rate is invalid.
        step: u32,
    },
    /// A step index does not equal its position.
    StepIndexMismatch {
        /// Position in the step list.
        position: u32,
        /// Index written on the step.
        index: u32,
    },
}

impl core::fmt::Display for ScheduleError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::ZeroDenominator { step } => {
                write!(f, "step {step} learning-rate denominator is zero")
            }
            Self::StepIndexMismatch { position, index } => {
                write!(f, "step at position {position} carries index {index}")
            }
        }
    }
}

impl std::error::Error for ScheduleError {}

impl Schedule {
    /// Canonical bytes: tag `TORD1`, little-endian integers, no floats.
    pub fn encode_vec(&self) -> Result<Vec<u8>, ScheduleError> {
        self.check()?;
        let mut out = Vec::new();
        out.extend_from_slice(b"TORD1");
        out.extend_from_slice(&(self.steps.len() as u32).to_le_bytes());
        for step in &self.steps {
            out.extend_from_slice(&step.index.to_le_bytes());
            out.extend_from_slice(&(step.example_ids.len() as u32).to_le_bytes());
            for id in &step.example_ids {
                out.extend_from_slice(&id.to_le_bytes());
            }
            out.extend_from_slice(&step.lr.num.to_le_bytes());
            out.extend_from_slice(&step.lr.den.to_le_bytes());
        }
        Ok(out)
    }

    /// SHA-256 of the canonical encoding: the pre-registration commitment.
    pub fn digest(&self) -> Result<Digest, ScheduleError> {
        Ok(payload_sha256(&self.encode_vec()?))
    }

    /// First step index at which `self` and `other` differ, or `None` if
    /// the schedules are identical.
    pub fn first_divergence(&self, other: &Schedule) -> Option<u32> {
        let n = self.steps.len().max(other.steps.len());
        let mut i = 0;
        while i < n {
            match (self.steps.get(i), other.steps.get(i)) {
                (Some(a), Some(b)) if a == b => {}
                _ => return Some(i as u32),
            }
            i += 1;
        }
        None
    }

    fn check(&self) -> Result<(), ScheduleError> {
        for (position, step) in self.steps.iter().enumerate() {
            let position = position as u32;
            if step.index != position {
                return Err(ScheduleError::StepIndexMismatch {
                    position,
                    index: step.index,
                });
            }
            if step.lr.den == 0 {
                return Err(ScheduleError::ZeroDenominator { step: step.index });
            }
        }
        Ok(())
    }
}

/// Canonical bytes of one consumed batch: tag `BTCH1`, step index, example
/// ids in consumption order.
pub fn encode_batch(step: u32, example_ids: &[u64]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"BTCH1");
    out.extend_from_slice(&step.to_le_bytes());
    out.extend_from_slice(&(example_ids.len() as u32).to_le_bytes());
    for id in example_ids {
        out.extend_from_slice(&id.to_le_bytes());
    }
    out
}

/// SHA-256 of [`encode_batch`].
pub fn batch_digest(step: u32, example_ids: &[u64]) -> Digest {
    payload_sha256(&encode_batch(step, example_ids))
}

/// The frozen fixture named in PRE-REGISTRATION.md.
pub fn frozen_schedule() -> Schedule {
    Schedule {
        steps: vec![
            Step {
                index: 0,
                example_ids: vec![10, 20, 30],
                lr: LearningRate { num: 1, den: 1000 },
            },
            Step {
                index: 1,
                example_ids: vec![40, 50],
                lr: LearningRate { num: 1, den: 2000 },
            },
            Step {
                index: 2,
                example_ids: vec![60],
                lr: LearningRate { num: 1, den: 4000 },
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoding_is_deterministic_and_order_sensitive() {
        let a = frozen_schedule();
        let b = frozen_schedule();
        assert_eq!(a.encode_vec().unwrap(), b.encode_vec().unwrap());
        assert_eq!(a.digest().unwrap(), b.digest().unwrap());

        let mut reordered = frozen_schedule();
        reordered.steps[0].example_ids = vec![10, 30, 20];
        assert_ne!(a.digest().unwrap(), reordered.digest().unwrap());
        assert_eq!(a.first_divergence(&reordered), Some(0));
    }

    #[test]
    fn zero_denominator_is_refused() {
        let mut s = frozen_schedule();
        s.steps[1].lr.den = 0;
        assert_eq!(
            s.encode_vec(),
            Err(ScheduleError::ZeroDenominator { step: 1 })
        );
        assert!(LearningRate::new(1, 0).is_none());
        assert_eq!(LearningRate::new(1, 1000).unwrap().den, 1000);
    }

    #[test]
    fn batch_digest_binds_order_and_step() {
        let a = batch_digest(0, &[10, 20, 30]);
        let b = batch_digest(0, &[10, 20, 30]);
        let c = batch_digest(0, &[10, 30, 20]);
        let d = batch_digest(1, &[10, 20, 30]);
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_ne!(a, d);
    }
}
