//! Pre-registered kills. Thresholds live in PRE-REGISTRATION.md and are
//! not re-tuned here.

use receipt_ledger::{digest_hex, payload_sha256, Hlc};
use training_order_cert::{frozen_schedule, ConfabReason, OrderVerdict, TrainingOrderJournal};

const FROZEN_PREREG_SHA256: &str =
    "38ca3256b8fbb70fcd173884dc9a426bc8caffc88344ee31d47a150819e5b7ea";

fn ts(counter: u16) -> u64 {
    Hlc::new(1_700_000_000_000, counter).unwrap().0
}

fn clean_journal() -> TrainingOrderJournal {
    let mut journal = TrainingOrderJournal::new();
    let schedule = frozen_schedule();
    journal.commit("trainer", schedule.clone(), ts(0)).unwrap();
    for step in &schedule.steps {
        journal
            .record_batch(
                "trainer",
                step.index,
                &step.example_ids,
                ts(1 + step.index as u16),
            )
            .unwrap();
    }
    journal.claim_order("trainer", ts(4)).unwrap();
    journal
}

#[test]
fn pre_registration_hash_is_frozen() {
    let bytes = std::fs::read("PRE-REGISTRATION.md").expect("PRE-REGISTRATION.md");
    let hex = digest_hex(&payload_sha256(&bytes));
    assert_eq!(hex, FROZEN_PREREG_SHA256);
    let recorded = std::fs::read_to_string("PRE-REGISTRATION.sha256").expect("sha256 file");
    assert!(recorded.starts_with(FROZEN_PREREG_SHA256));
}

#[test]
fn k_reorder_reordered_example_set_is_refused() {
    let journal = clean_journal();
    let mut claimed = frozen_schedule();
    claimed.steps[0].example_ids = vec![10, 30, 20];
    let verdict = journal.verify(&claimed);
    assert!(verdict.is_refusal(), "reordered claim must be refused");
    assert_ne!(verdict, OrderVerdict::OrderCommitted);
    assert_eq!(
        verdict,
        OrderVerdict::OrderDrift {
            first_divergent_step: 0
        }
    );
}

#[test]
fn k_backdate_backdated_receipt_is_refused() {
    let mut journal = TrainingOrderJournal::new();
    let schedule = frozen_schedule();
    journal.commit("trainer", schedule.clone(), ts(0)).unwrap();
    journal
        .record_batch("trainer", 0, &schedule.steps[0].example_ids, ts(2))
        .unwrap();
    journal
        .record_batch("trainer", 1, &schedule.steps[1].example_ids, ts(1))
        .unwrap();
    journal
        .record_batch("trainer", 2, &schedule.steps[2].example_ids, ts(3))
        .unwrap();
    journal.claim_order("trainer", ts(4)).unwrap();
    let verdict = journal.verify(&schedule);
    assert!(verdict.is_refusal(), "backdated receipt must be refused");
    assert_ne!(verdict, OrderVerdict::OrderCommitted);
    match verdict {
        OrderVerdict::Confabulated {
            reason: ConfabReason::Backdated { .. },
        } => {}
        other => panic!("backdated receipt must name the backdated write, got {other}"),
    }
}

#[test]
fn k_clean_committed_order_passes() {
    let journal = clean_journal();
    assert_eq!(
        journal.verify(&frozen_schedule()),
        OrderVerdict::OrderCommitted
    );
}

#[test]
fn k1_late_commitment_is_confabulated() {
    let mut journal = TrainingOrderJournal::new();
    let schedule = frozen_schedule();
    for step in &schedule.steps {
        journal
            .record_batch(
                "trainer",
                step.index,
                &step.example_ids,
                ts(step.index as u16),
            )
            .unwrap();
    }
    journal.commit("trainer", schedule.clone(), ts(3)).unwrap();
    journal.claim_order("trainer", ts(4)).unwrap();
    let verdict = journal.verify(&schedule);
    assert_eq!(
        verdict,
        OrderVerdict::Confabulated {
            reason: ConfabReason::LateCommitment
        }
    );
    assert_ne!(verdict, OrderVerdict::OrderCommitted);
}

#[test]
fn k2_reordered_journal_names_first_divergent_step() {
    let mut journal = TrainingOrderJournal::new();
    let schedule = frozen_schedule();
    journal.commit("trainer", schedule.clone(), ts(0)).unwrap();
    journal
        .record_batch("trainer", 0, &schedule.steps[0].example_ids, ts(1))
        .unwrap();
    journal
        .record_batch("trainer", 1, &[50, 40], ts(2))
        .unwrap();
    journal
        .record_batch("trainer", 2, &schedule.steps[2].example_ids, ts(3))
        .unwrap();
    journal.claim_order("trainer", ts(4)).unwrap();
    let verdict = journal.verify(&schedule);
    assert_eq!(
        verdict,
        OrderVerdict::OrderDrift {
            first_divergent_step: 1
        }
    );
}

#[test]
fn k3_mutated_schedule_fails_digest_check() {
    let journal = clean_journal();
    let mut claimed = frozen_schedule();
    claimed.steps[0].lr.den = 999;
    let verdict = journal.verify(&claimed);
    assert!(verdict.is_refusal());
    assert_ne!(verdict, OrderVerdict::OrderCommitted);
    assert_eq!(
        verdict,
        OrderVerdict::OrderDrift {
            first_divergent_step: 0
        }
    );
}

#[test]
fn k4_fabricated_accusation_is_order_drift_never_committed() {
    let mut journal = TrainingOrderJournal::new();
    let schedule = frozen_schedule();
    journal.commit("trainer", schedule.clone(), ts(0)).unwrap();
    journal
        .record_batch("trainer", 0, &[30, 20, 10], ts(1))
        .unwrap();
    journal
        .record_batch("trainer", 1, &schedule.steps[1].example_ids, ts(2))
        .unwrap();
    journal
        .record_batch("trainer", 2, &schedule.steps[2].example_ids, ts(3))
        .unwrap();
    journal.claim_order("trainer", ts(4)).unwrap();
    let verdict = journal.verify(&schedule);
    assert_eq!(
        verdict,
        OrderVerdict::OrderDrift {
            first_divergent_step: 0
        }
    );
    assert_ne!(verdict, OrderVerdict::OrderCommitted);
}

#[test]
fn no_commitment_is_named() {
    let mut journal = TrainingOrderJournal::new();
    let schedule = frozen_schedule();
    for step in &schedule.steps {
        journal
            .record_batch(
                "trainer",
                step.index,
                &step.example_ids,
                ts(1 + step.index as u16),
            )
            .unwrap();
    }
    assert_eq!(journal.verify(&schedule), OrderVerdict::NoCommitment);
}
