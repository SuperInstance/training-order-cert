# PRE-REGISTRATION — training-order-cert 0.1.0

Frozen before the first test run. Kill thresholds in this file are not
re-tuned after measurement. A kill that fires is reported as fired.

## Scope

This registration covers the order-commitment certificate only:

- a canonical schedule encoder (example order + per-step learning rate as
  an exact rational; no floats);
- a pre-registration commitment: SHA-256 of the declared schedule, stored
  as an origin-receipt Origin;
- one batch receipt per training step, carrying the batch digest and the
  schedule index, on a receipt-ledger chain and as an origin-receipt Origin;
- an order-claim Justification whose lateness against the commitment is
  judged by origin-receipt's lateness oracle;
- a verifier that re-derives whether the claimed order is the committed
  order and whether any receipt is backdated.

This crate certifies the commitment. It does not run AdapterTrace's
permutation test, does not query a model, and does not train a model.

## Frozen fixture schedule

Three steps. Learning rates are exact rationals.

| step | example ids (consumption order) | learning rate |
|---|---|---|
| 0 | 10, 20, 30 | 1/1000 |
| 1 | 40, 50 | 1/2000 |
| 2 | 60 | 1/4000 |

Logical timestamps use physical milliseconds `1_700_000_000_000` and
logical counters:

- commitment: counter 0
- batch step 0: counter 1
- batch step 1: counter 2
- batch step 2: counter 3
- order claim: counter 4

Actor label: `trainer`.

## Kill criteria

### K-reorder — a reordered example set versus the commitment is refused

Fixture `reorder-step0`: the frozen schedule is committed. The claimed
schedule keeps the same example ids and learning rates, but step 0
consumption order is `10, 30, 20` instead of `10, 20, 30`.

- Kill HOLDS if verify refuses: verdict is not `OrderCommitted`, and the
  refused count is `1/1`.
- Kill FIRES (detector failed) if that reordered claim verifies
  `OrderCommitted`.
- The threshold is not lowered. A pass on the reordered claim is NOT-READY.

### K-backdate — a backdated receipt is refused

Fixture `backdated-step1`: the frozen schedule is committed at counter 0
and batch step 0 is recorded at counter 2. Batch step 1 is then recorded
with logical counter 1, which is earlier than the previous receipt.

- Kill HOLDS if verify refuses: verdict is not `OrderCommitted`, the
  refusal names the backdated write, and the refused count is `1/1`.
- Kill FIRES (detector failed) if the backdated journal verifies
  `OrderCommitted`.
- The threshold is not lowered.

### K-clean — a clean committed order passes

Fixture `clean-frozen`: commit the frozen schedule, record the three
batches in the committed order, then claim that same order.

- Kill HOLDS if verify returns `OrderCommitted` and the pass count is
  `1/1`.
- Kill FIRES if the clean fixture is refused.
- The threshold is not raised.

## Additional holds (frozen; not re-tuned)

These follow the provenance-lane kill sketch. They are holds, not a
license to retune the three kills above.

- **K1 late commitment.** Batches recorded first, then a commitment whose
  timestamp is not strictly earlier than the first training receipt:
  verdict `Confabulated`, never `OrderCommitted`. Count `1/1`.
- **K2 first divergent step.** A journal whose step 1 examples are
  `50, 40` against commitment `40, 50` returns `OrderDrift` naming step
  `1`. A disjoint second fold over the receipt-ledger batch receipts
  names the same step. Count `1/1`.
- **K3 mutated schedule.** After freeze, a claimed schedule whose step 0
  learning rate is `1/999` fails the pre-registration digest check and is
  not `OrderCommitted`. Count `1/1`.
- **K4 fabricated accusation.** Commitment of the frozen schedule, journal
  that ran step 0 as `30, 20, 10`, claim of the frozen schedule: verdict
  `OrderDrift`, never `OrderCommitted`. Count `1/1`.
- **No commitment.** A journal with batches and no commitment returns
  `NoCommitment`. Count `1/1`.

## What this registration does not claim

- No model is trained.
- No AdapterTrace permutation p-value is computed or certified.
- AdapterTrace detection numbers, if cited, are vendor-claim only.
- The certificate proves the order was committed and followed as recorded.
  It does not prove adapter behavior.
- One journal, one trainer lane.
