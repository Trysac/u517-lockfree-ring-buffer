//! Tests of the public API, from outside the crate.
#![allow(unexpected_cfgs)]
#![cfg(not(loom))]

use proptest::prelude::*;
use std::cell::Cell;
use std::collections::VecDeque;

// Its own import group: rustfmt sorts imports within a group.
use lockfree_ring_buffer::{Consumer, Producer, RingBuffer};

static STATIC_BUFFER: RingBuffer<u8, 4> = RingBuffer::new();

struct Counted<'a>(&'a Cell<u32>);

impl Drop for Counted<'_> {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

fn assert_send<X: Send>() {}

#[test]
fn two_items_fit_and_the_third_is_returned() {
    let mut buffer = RingBuffer::<i32, 2>::new();
    let (mut producer, mut consumer) = buffer.split();
    assert_eq!(producer.push(1), Ok(()));
    assert_eq!(producer.push(2), Ok(()));
    assert_eq!(producer.push(3), Err(3));
    assert_eq!(consumer.pop(), Some(1));
    assert_eq!(consumer.pop(), Some(2));
    assert_eq!(consumer.pop(), None);
}

#[test]
fn order_is_kept_after_the_indexes_wrap() {
    let mut buffer = RingBuffer::<u32, 3>::new();
    let (mut producer, mut consumer) = buffer.split();
    for value in 0..1000_u32 {
        assert_eq!(producer.push(value), Ok(()));
        assert_eq!(consumer.pop(), Some(value));
    }
    assert_eq!(consumer.pop(), None);
}

#[test]
fn every_starting_offset_fills_and_drains_correctly() {
    for offset in 0..14_u32 {
        let mut buffer = RingBuffer::<u32, 3>::new();
        let (mut producer, mut consumer) = buffer.split();
        for value in 0..offset {
            assert_eq!(producer.push(value), Ok(()));
            assert_eq!(consumer.pop(), Some(value));
        }
        for value in 100..103_u32 {
            assert_eq!(producer.push(value), Ok(()));
        }
        assert!(producer.is_full());
        assert_eq!(producer.push(103), Err(103));
        for value in 100..103_u32 {
            assert_eq!(consumer.pop(), Some(value));
        }
        assert_eq!(consumer.pop(), None);
    }
}

#[test]
fn single_slot_buffer_alternates() {
    let mut buffer = RingBuffer::<u8, 1>::new();
    let (mut producer, mut consumer) = buffer.split();
    for value in 0..10_u8 {
        assert_eq!(producer.push(value), Ok(()));
        assert_eq!(producer.push(value), Err(value));
        assert_eq!(consumer.pop(), Some(value));
        assert_eq!(consumer.pop(), None);
    }
}

#[test]
fn items_left_in_the_buffer_are_dropped_exactly_once() {
    let drops = Cell::new(0);
    {
        let mut buffer = RingBuffer::<Counted<'_>, 4>::new();
        let (mut producer, _consumer) = buffer.split();
        assert!(producer.push(Counted(&drops)).is_ok());
        assert!(producer.push(Counted(&drops)).is_ok());
        assert_eq!(drops.get(), 0);
    }
    assert_eq!(drops.get(), 2);
}

#[test]
fn drops_stay_exact_after_the_indexes_wrap() {
    let drops = Cell::new(0);
    {
        let mut buffer = RingBuffer::<Counted<'_>, 2>::new();
        let (mut producer, mut consumer) = buffer.split();
        for _ in 0..5 {
            assert!(producer.push(Counted(&drops)).is_ok());
            assert!(consumer.pop().is_some());
        }
        assert_eq!(drops.get(), 5);
        assert!(producer.push(Counted(&drops)).is_ok());
        assert!(producer.push(Counted(&drops)).is_ok());
        assert!(producer.push(Counted(&drops)).is_err());
        assert_eq!(drops.get(), 6);
    }
    assert_eq!(drops.get(), 8);
}

#[test]
fn an_empty_buffer_drops_nothing() {
    let drops = Cell::new(0);
    drop(RingBuffer::<Counted<'_>, 3>::new());
    assert_eq!(drops.get(), 0);
}

#[test]
fn items_survive_a_second_split() {
    let mut buffer = RingBuffer::<u8, 2>::new();
    {
        let (mut producer, _consumer) = buffer.split();
        assert_eq!(producer.push(7), Ok(()));
    }
    let (producer, mut consumer) = buffer.split();
    assert_eq!(consumer.len(), 1);
    assert!(!producer.is_empty());
    assert_eq!(consumer.pop(), Some(7));
    assert!(producer.is_empty());
}

#[test]
fn state_accessors_agree_on_both_sides() {
    let mut buffer = RingBuffer::<u8, 2>::new();
    let (mut producer, mut consumer) = buffer.split();
    assert!(producer.is_empty() && consumer.is_empty());
    assert!(!producer.is_full() && !consumer.is_full());
    assert_eq!(producer.push(1), Ok(()));
    assert_eq!(producer.len(), 1);
    assert_eq!(consumer.len(), 1);
    assert_eq!(producer.push(2), Ok(()));
    assert!(producer.is_full() && consumer.is_full());
    assert_eq!(consumer.pop(), Some(1));
    assert!(!producer.is_full());
}

#[test]
fn capacity_constants_and_const_construction() {
    assert_eq!(RingBuffer::<u8, 5>::CAPACITY, 5);
    assert_eq!(Producer::<'static, u8, 6>::CAPACITY, 6);
    assert_eq!(Consumer::<'static, u8, 7>::CAPACITY, 7);
    assert_eq!(format!("{STATIC_BUFFER:?}"), "RingBuffer { capacity: 4 }");
    let mut inline = const { RingBuffer::<u8, 2>::new() };
    let (mut producer, _consumer) = inline.split();
    assert_eq!(producer.push(1), Ok(()));
}

#[test]
fn debug_and_default_are_available() {
    let mut buffer: RingBuffer<u8, 2> = RingBuffer::default();
    assert_eq!(format!("{buffer:?}"), "RingBuffer { capacity: 2 }");
    let (mut producer, consumer) = buffer.split();
    assert_eq!(producer.push(1), Ok(()));
    assert_eq!(format!("{producer:?}"), "Producer { len: 1, capacity: 2 }");
    assert_eq!(format!("{consumer:?}"), "Consumer { len: 1, capacity: 2 }");
}

#[test]
fn endpoints_are_send_for_send_items() {
    assert_send::<RingBuffer<u8, 2>>();
    assert_send::<Producer<'static, u8, 2>>();
    assert_send::<Consumer<'static, String, 2>>();
}

#[test]
fn two_threads_transfer_every_item_in_order() {
    const COUNT: u32 = 20_000;
    let mut buffer = RingBuffer::<u32, 8>::new();
    let (mut producer, mut consumer) = buffer.split();
    std::thread::scope(|scope| {
        scope.spawn(move || {
            for item in 0..COUNT {
                let mut value = item;
                while let Err(back) = producer.push(value) {
                    value = back;
                    std::thread::yield_now();
                }
            }
        });
        let mut expected = 0;
        while expected < COUNT {
            if let Some(value) = consumer.pop() {
                assert_eq!(value, expected);
                expected += 1;
            } else {
                std::thread::yield_now();
            }
        }
    });
}

#[derive(Debug, Clone, Copy)]
enum Op {
    Push(u8),
    Pop,
}

fn ops_strategy() -> impl Strategy<Value = Vec<Op>> {
    let op = prop_oneof![any::<u8>().prop_map(Op::Push), Just(Op::Pop)];
    prop::collection::vec(op, 0..200)
}

fn check_against_model<const N: usize>(ops: &[Op]) -> Result<(), TestCaseError> {
    let mut buffer = RingBuffer::<u8, N>::new();
    let (mut producer, mut consumer) = buffer.split();
    let mut model: VecDeque<u8> = VecDeque::new();
    for op in ops {
        match *op {
            Op::Push(value) => {
                let expected = if model.len() == N {
                    Err(value)
                } else {
                    model.push_back(value);
                    Ok(())
                };
                prop_assert_eq!(producer.push(value), expected);
            }
            Op::Pop => prop_assert_eq!(consumer.pop(), model.pop_front()),
        }
        prop_assert_eq!(producer.len(), model.len());
        prop_assert_eq!(consumer.len(), model.len());
        prop_assert_eq!(producer.is_full(), model.len() == N);
        prop_assert_eq!(consumer.is_empty(), model.is_empty());
    }
    Ok(())
}

proptest! {
    #[test]
    fn behaves_like_a_bounded_vecdeque(ops in ops_strategy()) {
        check_against_model::<1>(&ops)?;
        check_against_model::<2>(&ops)?;
        check_against_model::<3>(&ops)?;
        check_against_model::<8>(&ops)?;
    }
}
