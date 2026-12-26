//! Loom models of one producer and one consumer. They run only under `--cfg loom`:
//! `RUSTFLAGS="--cfg loom" cargo test --release --test loom`.
#![allow(unexpected_cfgs)]
#![cfg(loom)]

use loom::thread;

// Its own import group: rustfmt sorts imports within a group.
use lockfree_ring_buffer::RingBuffer;

/// The producer retries until every item is accepted; the consumer must see them in order.
fn transfer_all<const N: usize>(count: u32) {
    loom::model(move || {
        let buffer = Box::leak(Box::new(RingBuffer::<u32, N>::new()));
        let (mut producer, mut consumer) = buffer.split();
        let handle = thread::spawn(move || {
            for item in 0..count {
                let mut value = item;
                while let Err(back) = producer.push(value) {
                    value = back;
                    thread::yield_now();
                }
            }
        });
        let mut expected = 0;
        while expected < count {
            if let Some(value) = consumer.pop() {
                assert_eq!(value, expected);
                expected += 1;
            } else {
                thread::yield_now();
            }
        }
        handle.join().unwrap();
        assert_eq!(consumer.pop(), None);
    });
}

/// Pushes are not retried: whatever was accepted must come out, in order, with nothing lost.
fn accepted_items_are_never_lost<const N: usize>(attempts: u32) {
    loom::model(move || {
        let buffer = Box::leak(Box::new(RingBuffer::<u32, N>::new()));
        let (mut producer, mut consumer) = buffer.split();
        let handle = thread::spawn(move || {
            let mut accepted = Vec::new();
            for value in 0..attempts {
                if producer.push(value).is_ok() {
                    accepted.push(value);
                }
            }
            accepted
        });
        let mut popped = Vec::new();
        for _ in 0..attempts {
            if let Some(value) = consumer.pop() {
                popped.push(value);
            }
        }
        let accepted = handle.join().unwrap();
        while let Some(value) = consumer.pop() {
            popped.push(value);
        }
        assert_eq!(popped, accepted);
    });
}

#[test]
fn one_slot_buffer_transfers_in_order() {
    transfer_all::<1>(2);
}

#[test]
fn two_slot_buffer_transfers_in_order() {
    transfer_all::<2>(3);
}

#[test]
fn one_slot_buffer_loses_no_accepted_item() {
    accepted_items_are_never_lost::<1>(3);
}

#[test]
fn two_slot_buffer_loses_no_accepted_item() {
    accepted_items_are_never_lost::<2>(3);
}
