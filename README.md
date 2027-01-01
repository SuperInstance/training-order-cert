# training-order-cert

Someone hands you a training log and says: "this adapter was trained in
this example order." This crate checks a narrower claim. Before training,
the owner freezes a digest of the declared example order and the per-step
learning-rate schedule. During training, each step appends a batch
receipt. After training, a verifier re-derives whether the claimed order
is the committed order, and whether any receipt is backdated.

It certifies that commitment. It does not run a statistical provenance
test, does not query a model, and does not train a model.

## What a stranger can verify

```text
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

Those commands re-derive:

- that the frozen schedule encodes without floats and hashes the same
  way twice;
- that a clean committed order verifies `OrderCommitted` (1/1);
- that a reordered example set versus the commitment is refused (1/1);
- that a backdated receipt is refused (1/1);
- that a commitment written after the first training receipt is
  `Confabulated`, never `OrderCommitted`;
- that a reordered journal names the first divergent step.

```rust
use training_order_cert::{frozen_schedule, OrderVerdict, TrainingOrderJournal};
use training_order_cert::Hlc;

let ts = |counter: u16| Hlc::new(1_700_000_000_000, counter).unwrap().0;
let schedule = frozen_schedule();

let mut journal = TrainingOrderJournal::new();
journal.commit("trainer", schedule.clone(), ts(0)).unwrap();
for step in &schedule.steps {
    journal
        .record_batch("trainer", step.index, &step.example_ids, ts(1 + step.index as u16))
        .unwrap();
}
journal.claim_order("trainer", ts(4)).unwrap();
assert_eq!(journal.verify(&schedule), OrderVerdict::OrderCommitted);

let mut reordered = schedule.clone();
reordered.steps[0].example_ids = vec![10, 30, 20];
assert!(journal.verify(&reordered).is_refusal());
```

## What is committed

The schedule is a list of steps. Each step carries example identifiers in
consumption order and a learning rate as an exact rational (`num/den`).
The encoder writes tag `TORD1`, little-endian integers, and no floats.
The commitment is the SHA-256 of those bytes, stored as an
`origin-receipt` Origin.

Each training step appends:

- an `origin-receipt` Origin whose state digest is the batch digest
  (`BTCH1` over the step index and the example ids);
- a `receipt-ledger` receipt carrying that same batch digest.

After the batches, the owner records an order-claim Justification that
cites the commitment and is marked post-hoc. `origin-receipt`'s lateness
oracle judges that claim. A single-writer chain that is not
non-decreasing in logical time is a backdated write
(`NonMonotonicTimestamp`).

## Verdicts

| Verdict | Meaning |
|---|---|
| `OrderCommitted` | claimed order matches the freeze, batches follow it, commitment is strictly earlier than the first training receipt, no receipt is backdated |
| `Confabulated` | late commitment, backdated receipt, or a claim that fails the lateness oracle |
| `NoCommitment` | no commitment origin is present |
| `OrderDrift` | claimed or recorded order is not the committed order; names the first divergent step |

A post-hoc fabricated order is refused. That includes a commitment after
the fact and a reordered example set.

## Honest boundary

AdapterTrace (arXiv:2608.05036v2, 2026-12-07) argues that the order in
which training examples were consumed is an owner-only provenance signal
for PEFT adapters, and that a commit-and-verify protocol is needed so a
malicious owner cannot manufacture accusations. This crate is the
commitment half of that need.

It does not implement AdapterTrace's permutation test. Published
detection numbers from that paper are vendor claims, not measurements
from this crate. See `docs/source/adaptertrace-abstract.md`.

The certificate proves the order was committed and followed as recorded.
It does not prove the adapter's behavior. One journal, one trainer lane.

Pre-registration: `PRE-REGISTRATION.md`, hash in `PRE-REGISTRATION.sha256`.
Measured run: `RESULTS.md`.

## Lineage

Composes published registry versions only:

- `origin-receipt` 0.1.0
- `receipt-ledger` 0.1.0
- `honest-core` 0.1.2

MSRV 1.70. `#![forbid(unsafe_code)]`. No other third-party dependencies.
License: MIT OR Apache-2.0. Published to crates.io as `training-order-cert` 0.1.0.

## License

MIT OR Apache-2.0, at your option. See `LICENSE-MIT` and `LICENSE-APACHE`.
