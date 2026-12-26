# lockfree-ring-buffer

[![CI](https://github.com/Trysac/u517-lockfree-ring-buffer/actions/workflows/ci.yml/badge.svg)](https://github.com/Trysac/u517-lockfree-ring-buffer/actions/workflows/ci.yml)

A lock-free single-producer single-consumer (SPSC) ring buffer for `no_std` Rust, with a `const` capacity and a memory ordering checked by `loom`.

Passing data between an interrupt or audio thread and a worker needs a queue that never blocks or allocates. This crate offers one with a small audited `unsafe` core and loom models of its interleavings for one producer and one consumer.

## Installation

The package is not published yet; install it from the repository:

```sh
cargo add --git https://github.com/Trysac/u517-lockfree-ring-buffer trysac-lockfree-ring-buffer
```

The library name is `lockfree_ring_buffer`.

## Usage

```rust
use lockfree_ring_buffer::RingBuffer;

let mut buffer = RingBuffer::<u32, 2>::new();
let (mut producer, mut consumer) = buffer.split();
assert_eq!(producer.push(1), Ok(()));
assert_eq!(producer.push(2), Ok(()));
assert_eq!(producer.push(3), Err(3));
assert_eq!(consumer.pop(), Some(1));
assert_eq!(consumer.pop(), Some(2));
assert_eq!(consumer.pop(), None);
```

## API summary

- `RingBuffer<T, const N: usize>`: `new()` (a `const fn`), `split(&mut self) -> (Producer, Consumer)`, the associated constant `CAPACITY`, and `Default`.
- `Producer::push(&mut self, value: T) -> Result<(), T>`: returns `Err(value)` when full.
- `Producer` and `Consumer` both provide `len`, `is_empty` and `is_full`.
- `Consumer::pop(&mut self) -> Option<T>`: returns `None` when empty.
- `Producer` and `Consumer` are `Send` when `T: Send`; neither is `Clone`.

## Guarantees

- The crate is `#![no_std]` and does not use `alloc`; `RingBuffer::<T, N>::new()` is a `const fn` and the buffer holds exactly `N` items.
- `split(&mut self)` returns one `Producer` and one `Consumer`. Both are `Send` when `T: Send` and neither is `Clone`; this is checked by compile-fail doc tests.
- Order is kept when the indexes wrap, and items left in the buffer are dropped exactly once.
- `N = 0` does not compile: the message contains `capacity must be greater than zero`.
- Every `unsafe` block has a `SAFETY:` comment, and a test scans the sources for it.

## Limits

One producer and one consumer only. There are no blocking calls, no async support and no resizing. A full buffer returns the item (`Err(item)`); an empty one returns `None`. Capacities above `usize::MAX / 4` are rejected at compile time.

See [docs/SECURITY.md](docs/SECURITY.md) for the threat model and its limits.

## How to verify

```sh
cargo test
cargo clippy --all-targets --all-features -- -D warnings
RUSTFLAGS="--cfg loom" cargo test --release --test loom
cargo run --locked --manifest-path scripts/check/Cargo.toml
```

The third command runs the `loom` models, which explore the interleavings of one producer and one consumer with `N = 1` and `N = 2`. The last command runs the repository gates. No network or remote service is used by any test.

## Licence

MIT.
