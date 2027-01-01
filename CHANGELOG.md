# Changelog

## 0.1.1 — 2027-01-01

Prose-hygiene patch: correct the stale README "Not published to crates.io"
line to publication truth (0.1.0 is live on crates.io). Behavior-preserving:
src/ and tests/ byte-identical to 0.1.0; no dependency, license, or lock-format
change.

## 0.1.0 — 2026-12-31

First release of the training-order commitment certificate.

- Canonical schedule encoder: example order plus exact-rational learning
  rates, no floats.
- Pre-registration commitment: SHA-256 of the declared schedule, stored
  as an origin-receipt Origin.
- Per-step batch receipts on a receipt-ledger chain, mirrored as
  origin-receipt Origins.
- Verifier re-derives the committed order and refuses a late commitment,
  a backdated receipt, a reordered example set, and a journal that
  drifted from the freeze.
- Verdicts: `OrderCommitted`, `Confabulated`, `NoCommitment`,
  `OrderDrift` (names the first divergent step).

This crate certifies the order commitment. It does not certify any
statistical unlearning or influence test. No model is trained.
