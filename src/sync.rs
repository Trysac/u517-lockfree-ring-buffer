//! Atomics and the interior-mutability cell: the standard ones, or loom's under `--cfg loom`.

#[cfg(loom)]
pub(crate) use loom::cell::UnsafeCell;
#[cfg(loom)]
pub(crate) use loom::sync::atomic::{AtomicUsize, Ordering};

#[cfg(not(loom))]
pub(crate) use core::sync::atomic::{AtomicUsize, Ordering};

/// A thin wrapper with the same closure-based API as loom's cell, so the buffer code is shared.
#[cfg(not(loom))]
pub(crate) struct UnsafeCell<V>(core::cell::UnsafeCell<V>);

#[cfg(not(loom))]
impl<V> UnsafeCell<V> {
    pub(crate) const fn new(value: V) -> Self {
        Self(core::cell::UnsafeCell::new(value))
    }

    /// Runs `f` with a raw pointer to the contents.
    pub(crate) fn with_mut<R>(&self, f: impl FnOnce(*mut V) -> R) -> R {
        f(self.0.get())
    }
}
