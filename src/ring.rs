//! The ring buffer and its two endpoints.

use core::fmt;
use core::mem::MaybeUninit;

use crate::sync::{AtomicUsize, Ordering, UnsafeCell};

/// One storage cell; it is initialised exactly while its position lies in `[head, tail)`.
type Slot<T> = UnsafeCell<MaybeUninit<T>>;

/// Compile-time capacity check, evaluated in an inline `const` block by the constructor.
const fn assert_capacity<const N: usize>() {
    assert!(N > 0, "capacity must be greater than zero");
    assert!(N <= usize::MAX / 4, "capacity is too large");
}

/// Moves a position one step forward in the range `[0, 2 * capacity)`.
const fn advance(index: usize, capacity: usize) -> usize {
    (index + 1) % (2 * capacity)
}

/// Maps a position in `[0, 2 * capacity)` to a storage slot.
const fn slot_index(index: usize, capacity: usize) -> usize {
    index % capacity
}

/// Number of items between `head` and `tail`, both in `[0, 2 * capacity)`.
const fn occupied(head: usize, tail: usize, capacity: usize) -> usize {
    (tail + 2 * capacity - head) % (2 * capacity)
}

/// A lock-free single-producer single-consumer ring buffer holding exactly `N` items.
///
/// The buffer never allocates and never blocks. Call [`RingBuffer::split`] to get the one
/// [`Producer`] and the one [`Consumer`]; each can move to its own thread.
///
/// Positions run in `[0, 2 * N)`: equal positions mean empty, a distance of `N` means full, so
/// every one of the `N` slots is usable and `N` need not be a power of two.
///
/// Items still inside the buffer are dropped exactly once when the buffer is dropped. If one of
/// their destructors panics, the items after it are leaked.
///
/// `N = 0` does not compile:
///
/// ```compile_fail
/// use lockfree_ring_buffer::RingBuffer;
///
/// let _buffer = RingBuffer::<u8, 0>::new();
/// ```
pub struct RingBuffer<T, const N: usize> {
    /// Next position to read; written only by the consumer.
    head: AtomicUsize,
    /// Next position to write; written only by the producer.
    tail: AtomicUsize,
    slots: [Slot<T>; N],
}

// SAFETY: the buffer hands out values of `T` only by move. `split` yields one producer and one
// consumer whose accesses to any slot never overlap: the Release store and Acquire load on
// `tail` and `head` order every write before the read of the same slot and every read before
// the next write. Sharing `&RingBuffer` across two threads is therefore sound when `T: Send`.
unsafe impl<T: Send, const N: usize> Sync for RingBuffer<T, N> {}

// SAFETY: moving the buffer moves the `T` values it owns and holds no thread-affine state, so it
// is `Send` exactly when `T: Send`.
#[cfg(loom)]
unsafe impl<T: Send, const N: usize> Send for RingBuffer<T, N> {}

impl<T, const N: usize> RingBuffer<T, N> {
    /// The number of items the buffer holds.
    pub const CAPACITY: usize = N;

    /// Creates an empty buffer. This is a `const fn`, so it can initialise a `static`.
    ///
    /// # Examples
    ///
    /// ```
    /// use lockfree_ring_buffer::RingBuffer;
    ///
    /// static BUFFER: RingBuffer<u8, 4> = RingBuffer::new();
    /// assert_eq!(RingBuffer::<u8, 4>::CAPACITY, 4);
    /// let _ = &BUFFER;
    /// ```
    #[cfg(not(loom))]
    #[must_use]
    pub const fn new() -> Self {
        const { assert_capacity::<N>() };
        Self {
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            slots: [const { UnsafeCell::new(MaybeUninit::uninit()) }; N],
        }
    }

    /// Creates an empty buffer (not `const` under `--cfg loom`, whose types are not const).
    #[cfg(loom)]
    #[must_use]
    pub fn new() -> Self {
        const { assert_capacity::<N>() };
        Self {
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            slots: core::array::from_fn(|_| UnsafeCell::new(MaybeUninit::uninit())),
        }
    }

    /// Splits the buffer into its one producer and its one consumer.
    ///
    /// The endpoints borrow the buffer, so it cannot be dropped or split again while they live.
    /// Items stay in the buffer between two splits.
    ///
    /// # Examples
    ///
    /// ```
    /// use lockfree_ring_buffer::RingBuffer;
    ///
    /// let mut buffer = RingBuffer::<u8, 2>::new();
    /// let (mut producer, mut consumer) = buffer.split();
    /// assert_eq!(producer.push(9), Ok(()));
    /// assert_eq!(consumer.pop(), Some(9));
    /// ```
    pub fn split(&mut self) -> (Producer<'_, T, N>, Consumer<'_, T, N>) {
        let shared: &Self = self;
        (Producer { buffer: shared }, Consumer { buffer: shared })
    }
}

impl<T, const N: usize> Default for RingBuffer<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T, const N: usize> Drop for RingBuffer<T, N> {
    fn drop(&mut self) {
        let mut head = self.head.load(Ordering::Relaxed);
        let tail = self.tail.load(Ordering::Relaxed);
        while head != tail {
            self.slots[slot_index(head, N)].with_mut(|ptr| {
                // SAFETY: `&mut self` gives exclusive access; positions in [head, tail) hold
                // initialised values not yet read, and each position is visited once.
                unsafe { ptr.cast::<T>().drop_in_place() }
            });
            head = advance(head, N);
        }
    }
}

impl<T, const N: usize> fmt::Debug for RingBuffer<T, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut debug = f.debug_struct("RingBuffer");
        debug.field("capacity", &N);
        debug.finish()
    }
}

/// The writing end of a [`RingBuffer`]. There is exactly one, and it is not `Clone`.
///
/// It is `Send` when `T: Send`:
///
/// ```
/// use lockfree_ring_buffer::Producer;
///
/// fn assert_send<X: Send>() {}
/// assert_send::<Producer<'static, u8, 2>>();
/// ```
///
/// It is not `Send` for a type that is not `Send`:
///
/// ```compile_fail
/// use lockfree_ring_buffer::Producer;
///
/// fn assert_send<X: Send>() {}
/// assert_send::<Producer<'static, std::rc::Rc<u8>, 2>>();
/// ```
///
/// It is not `Clone`, so a second producer cannot be made:
///
/// ```compile_fail
/// use lockfree_ring_buffer::Producer;
///
/// fn assert_clone<X: Clone>() {}
/// assert_clone::<Producer<'static, u8, 2>>();
/// ```
pub struct Producer<'a, T, const N: usize> {
    buffer: &'a RingBuffer<T, N>,
}

impl<T, const N: usize> Producer<'_, T, N> {
    /// The number of items the buffer holds.
    pub const CAPACITY: usize = N;

    /// Appends `value` without blocking.
    ///
    /// # Errors
    ///
    /// Returns `Err(value)`, giving the item back, when the buffer is full.
    pub fn push(&mut self, value: T) -> Result<(), T> {
        let buffer = self.buffer;
        // Only this producer writes `tail`, so a relaxed load reads its own last store.
        let tail = buffer.tail.load(Ordering::Relaxed);
        // Acquire pairs with the consumer's Release store of `head`: its read of a slot
        // happens before we overwrite that slot.
        let head = buffer.head.load(Ordering::Acquire);
        if occupied(head, tail, N) == N {
            return Err(value);
        }
        buffer.slots[slot_index(tail, N)].with_mut(|ptr| {
            // SAFETY: the slot at `tail` lies outside [head, tail), so it is empty, and the
            // consumer reads only inside that range; this producer is the only writer.
            unsafe { ptr.cast::<T>().write(value) }
        });
        // Release publishes the slot write to the consumer's Acquire load of `tail`.
        buffer.tail.store(advance(tail, N), Ordering::Release);
        Ok(())
    }

    /// Items currently queued; the consumer may have removed more since, never fewer added.
    #[must_use]
    pub fn len(&self) -> usize {
        let tail = self.buffer.tail.load(Ordering::Relaxed);
        let head = self.buffer.head.load(Ordering::Acquire);
        occupied(head, tail, N)
    }

    /// Whether no item was queued when the call looked.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Whether the buffer was full; a `true` answer stays true until this producer is used.
    #[must_use]
    pub fn is_full(&self) -> bool {
        self.len() == N
    }
}

impl<T, const N: usize> fmt::Debug for Producer<'_, T, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut debug = f.debug_struct("Producer");
        debug.field("len", &self.len());
        debug.field("capacity", &N);
        debug.finish()
    }
}

/// The reading end of a [`RingBuffer`]. There is exactly one, and it is not `Clone`.
///
/// It is `Send` when `T: Send`:
///
/// ```
/// use lockfree_ring_buffer::Consumer;
///
/// fn assert_send<X: Send>() {}
/// assert_send::<Consumer<'static, u8, 2>>();
/// ```
///
/// It is not `Send` for a type that is not `Send`:
///
/// ```compile_fail
/// use lockfree_ring_buffer::Consumer;
///
/// fn assert_send<X: Send>() {}
/// assert_send::<Consumer<'static, std::rc::Rc<u8>, 2>>();
/// ```
///
/// It is not `Clone`, so a second consumer cannot be made:
///
/// ```compile_fail
/// use lockfree_ring_buffer::Consumer;
///
/// fn assert_clone<X: Clone>() {}
/// assert_clone::<Consumer<'static, u8, 2>>();
/// ```
pub struct Consumer<'a, T, const N: usize> {
    buffer: &'a RingBuffer<T, N>,
}

impl<T, const N: usize> Consumer<'_, T, N> {
    /// The number of items the buffer holds.
    pub const CAPACITY: usize = N;

    /// Removes the oldest item without blocking; `None` when the buffer is empty.
    pub fn pop(&mut self) -> Option<T> {
        let buffer = self.buffer;
        // Only this consumer writes `head`, so a relaxed load reads its own last store.
        let head = buffer.head.load(Ordering::Relaxed);
        // Acquire pairs with the producer's Release store of `tail`: the slot write is visible.
        let tail = buffer.tail.load(Ordering::Acquire);
        if head == tail {
            return None;
        }
        let value = buffer.slots[slot_index(head, N)].with_mut(|ptr| {
            // SAFETY: the slot at `head` lies inside [head, tail), so it holds an initialised
            // value, and the producer writes only outside that range; it is read once.
            unsafe { ptr.cast::<T>().read() }
        });
        // Release hands the emptied slot back to the producer's Acquire load of `head`.
        buffer.head.store(advance(head, N), Ordering::Release);
        Some(value)
    }

    /// Items currently queued; the producer may have added more since, never fewer.
    #[must_use]
    pub fn len(&self) -> usize {
        let head = self.buffer.head.load(Ordering::Relaxed);
        let tail = self.buffer.tail.load(Ordering::Acquire);
        occupied(head, tail, N)
    }

    /// Whether no item was queued when the call looked; it stays true until the producer pushes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Whether the buffer was full when the call looked.
    #[must_use]
    pub fn is_full(&self) -> bool {
        self.len() == N
    }
}

impl<T, const N: usize> fmt::Debug for Consumer<'_, T, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut debug = f.debug_struct("Consumer");
        debug.field("len", &self.len());
        debug.field("capacity", &N);
        debug.finish()
    }
}
