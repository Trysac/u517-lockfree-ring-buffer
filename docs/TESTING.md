# Testing

| Tier | Where | What |
|---|---|---|
| Unit and API tests | `tests/api.rs` | Acceptance scenarios, wrap-around, drops, state accessors, a two-thread transfer. |
| Property test | `tests/api.rs` | Random push and pop sequences compared with `std::collections::VecDeque` for `N` = 1, 2, 3 and 8. |
| Source checks | `tests/safety.rs` | `#![no_std]` without `alloc`; every `unsafe` site has a `SAFETY:` comment. |
| Doc tests | `src/ring.rs` | Examples, plus compile-fail checks: not `Clone`, not `Send` for `Rc`, `N = 0`. |
| Loom models | `tests/loom.rs` | One producer and one consumer, `N = 1` and `N = 2`; no lost accepted item, values in order. |

## Running

```sh
cargo test
RUSTFLAGS="--cfg loom" cargo test --release --test loom
```

The loom models only compile under `--cfg loom`, where the crate swaps its atomics and its cell for loom's. Run them in addition to the normal gate. The gate script `scripts/check` is owned by a human and has to be extended to run the loom command; this change does not modify it.

Tests use no network, no real time and no remote service. The threaded test checks an order, not a timing.
