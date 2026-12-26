# Architecture

`lockfree-ring-buffer` is a `#![no_std]` crate without `alloc`.

## Modules

| File | Role |
|---|---|
| `src/lib.rs` | Crate attributes, re-exports of the public API. |
| `src/ring.rs` | `RingBuffer`, `Producer`, `Consumer` and the whole unsafe core. |
| `src/sync.rs` | Atomics and the cell: standard ones, or loom's under `--cfg loom`. |

## Data layout

`head` (next position to read) and `tail` (next position to write) are atomic counters in `[0, 2N)`. Equal values mean empty, a distance of `N` means full, so all `N` slots are used and `N` need not be a power of two. The slot of a position is `position % N`. A slot is initialised exactly while its position lies in `[head, tail)`.

## Memory ordering

| Step | Operation | Ordering | Pairs with |
|---|---|---|---|
| Producer reads its own `tail` | load | Relaxed | only it writes `tail` |
| Producer reads `head` | load | Acquire | consumer's store of `head` |
| Producer publishes an item | store `tail` | Release | consumer's load of `tail` |
| Consumer reads its own `head` | load | Relaxed | only it writes `head` |
| Consumer reads `tail` | load | Acquire | producer's store of `tail` |
| Consumer frees a slot | store `head` | Release | producer's load of `head` |

The Release store of `tail` orders the slot write before the consumer's read; the Release store of `head` orders the slot read before the producer's next write. The loom models in `tests/loom.rs` exercise these orderings for `N = 1` and `N = 2`.

## Ownership of the two ends

`split(&mut self)` borrows the buffer exclusively and returns one `Producer` and one `Consumer`, both holding a shared reference. They are not `Clone`; `push` and `pop` take `&mut self`, so each side has one active user. `Sync` for the buffer is an explicit `unsafe impl` bounded by `T: Send`.

## Capacity check

`new` evaluates an inline `const` block, so `N = 0` fails to compile with `capacity must be greater than zero`. Capacities above `usize::MAX / 4` are rejected too, so the position arithmetic cannot overflow.

## Errors

There is no failing constructor and no input parsing. A full buffer returns the rejected item as `Err(item)`, so nothing is lost and no error type is needed.

## Build requirement

The crate uses `unsafe`, so the lint `unsafe_code` in `Cargo.toml` must be `deny` or lower; `forbid` makes the crate fail to compile. `lib.rs` allows it for the crate, and a test checks the `SAFETY:` comments.
