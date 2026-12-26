// The README is the crate documentation, so its usage example runs as a doc test.
#![doc = include_str!("../README.md")]
#![no_std]
#![warn(missing_docs)]
// The audited unsafe core lives in `ring`; every unsafe site carries a SAFETY comment.
// `cfg(loom)` is set only by `RUSTFLAGS="--cfg loom"`, which cargo does not know about.
#![allow(unsafe_code, unexpected_cfgs)]

mod ring;
mod sync;

pub use ring::{Consumer, Producer, RingBuffer};
