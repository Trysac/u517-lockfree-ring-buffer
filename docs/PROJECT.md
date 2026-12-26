# Project record

## Objective

Provide a lock-free single-producer single-consumer ring buffer for `no_std` Rust, with a const capacity and a memory ordering checked by loom.

## Scope

- In scope: the public API documented in [README.md](../README.md): `RingBuffer`, `Producer` and `Consumer`, documented and tested.
- Out of scope: several producers or consumers, blocking calls, async support and resizing. Dependencies beyond `loom` and `proptest` need an accepted ADR.

## Timeline

| Date | Event                                                 |
| ---- | ----------------------------------------------------- |
| 2026 | Repository created from the factory utility template. |

## Effort metrics

Measured values only; a value that has not been measured stays "pending measurement".

| Metric                  | Value               |
| ----------------------- | ------------------- |
| Tokens (input / output) | 93312 / 57353       |
| Hours (human)           | pending measurement |
| Cost (USD)              | 0.3408              |
