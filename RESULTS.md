# RESULTS — training-order-cert 0.1.0

Measured from a real run:

```text
cargo test
cargo test --all-targets
cargo +1.70.0 test --locked
cargo +1.101 clippy --all-targets -- -D warnings
cargo fmt --check
```

This crate certifies the order commitment. It does not run AdapterTrace's
statistical test. No model was trained. No p-value was computed.

Pre-registration hash, unchanged after the run:

```text
38ca3256b8fbb70fcd173884dc9a426bc8caffc88344ee31d47a150819e5b7ea  PRE-REGISTRATION.md
```

## Test counts

Every count is printed with its denominator.

| Gate | Result |
|---|---|
| `cargo test` on stable rustc 1.99.1 | 18/18 |
| unit tests in `src/lib.rs` | 7/7 |
| integration tests in `tests/kills.rs` | 9/9 |
| doctests (lib.rs example + README) | 2/2 |
| `cargo test --all-targets` on stable | 16/16 |
| `cargo +1.70.0 test --locked` | 18/18 |
| `cargo +1.101 clippy --all-targets -- -D warnings` | clean |
| `cargo fmt --check` | clean |

`cargo test --all-targets` does not run doctests. The 18/18 `cargo test`
figure includes the 2/2 doctests.

## Kill results

Thresholds are the ones frozen in `PRE-REGISTRATION.md`. None were
re-tuned.

| Kill | Fixture | Measured | Status |
|---|---|---|---|
| K-reorder | claimed step 0 order `10, 30, 20` versus commitment `10, 20, 30` | refused 1/1; verdict `OrderDrift` naming step 0 | HELD |
| K-backdate | batch step 1 stamped at logical counter 1 after step 0 at counter 2 | refused 1/1; verdict `Confabulated` naming the backdated write | HELD |
| K-clean | frozen schedule committed, three batches recorded, same order claimed | `OrderCommitted` 1/1 | HELD |

## Additional holds

| Hold | Measured | Status |
|---|---|---|
| K1 late commitment | `Confabulated` (`LateCommitment`) 1/1; never `OrderCommitted` | HELD |
| K2 reordered journal | `OrderDrift` naming step 1, 1/1; receipt-ledger fold agrees | HELD |
| K3 mutated learning rate `1/999` | refused 1/1; digest check fails; `OrderDrift` naming step 0 | HELD |
| K4 fabricated accusation | journal ran step 0 as `30, 20, 10`; claim of frozen schedule | `OrderDrift` 1/1; never `OrderCommitted` | HELD |
| No commitment | batches with no commitment origin | `NoCommitment` 1/1 | HELD |

## What was not measured

- AdapterTrace detection rates remain vendor-claim. They were not
  reproduced.
- No adapter was trained, queried, or scored.
- The certificate does not prove adapter behavior.
