# Security

## Scope

The crate parses no input and does no I/O. Its risk is memory safety and data races in the `unsafe` core of `src/ring.rs`.

## Threat model

### Defended

| Risk | Mitigation |
|---|---|
| Data race on a slot | Single producer, single consumer; Release and Acquire pairs on `tail` and `head`; loom models for `N = 1` and `N = 2`. |
| Second producer or consumer | `split(&mut self)` hands out one of each, neither is `Clone`, and `push` and `pop` take `&mut self`. |
| Read of an uninitialised slot | A slot is read only while its position is in `[head, tail)`, which the producer initialised before publishing. |
| Double drop or leak of queued items | The destructor drops exactly the positions in `[head, tail)`, once each; tests count drops. |
| Index overflow | Positions stay in `[0, 2N)` and `N` is limited to `usize::MAX / 4` at compile time. |
| Capacity zero | Compile-time error. |

### Not defended

- A panicking destructor of `T` while the buffer is dropped: the items after it are leaked, not double-dropped.
- Real-time guarantees depend on the target platform's atomics; none are measured here.
- Loom checks only one producer and one consumer with `N = 1` and `N = 2`.

## Audit surface

There are four `unsafe` sites in `src/ring.rs`: the `Sync` impl (plus a `Send` impl under loom only), the slot write, the slot read and the drop of queued items. Each has a `SAFETY:` comment, checked by `tests/safety.rs`.
