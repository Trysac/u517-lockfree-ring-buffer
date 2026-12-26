# Single-producer single-consumer ring buffer with split endpoints and loom-checked ordering

Status: accepted (generated, pending human review)

## Context

The crate must offer a queue between an interrupt or audio thread and a worker that never blocks or allocates, works in no_std without alloc, has a const capacity, keeps the unsafe code small and lets the memory ordering be model-checked.

## Decision

Store items in an inline array of `UnsafeCell<MaybeUninit<T>>` and coordinate with two atomic positions kept in [0, 2N), so exactly N slots are usable and N need not be a power of two. `split(&mut self)` returns one `Producer` and one `Consumer` that borrow the buffer, are not `Clone` and take `&mut self` for `push` and `pop`; the buffer is `Sync` through one documented `unsafe impl`. Each side reads its own position with Relaxed and the other side's with Acquire, and publishes with Release. A `sync` module swaps the atomics and the cell for loom's under `--cfg loom`, so the same code is model-checked. A full buffer returns the rejected item as `Err(item)`, so there is no separate error type.

## Consequences

The unsafe surface is four small, commented sites, with a test that scans for the comments. Loom needs a dependency that the library imports only under `--cfg loom`, and `new` is not const in that configuration. Only one producer and one consumer are possible; blocking, async and resizing are out of scope. The crate needs the `unsafe_code` lint in `Cargo.toml` relaxed from `forbid` to `deny`, and the loom run needs `RUSTFLAGS="--cfg loom"` in the gate.
