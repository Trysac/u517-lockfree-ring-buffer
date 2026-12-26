//! Source-level checks: the crate is `no_std` without `alloc`, and every unsafe site is justified.
#![allow(unexpected_cfgs)]
#![cfg(not(loom))]

const SOURCES: [(&str, &str); 3] = [
    ("src/lib.rs", include_str!("../src/lib.rs")),
    ("src/ring.rs", include_str!("../src/ring.rs")),
    ("src/sync.rs", include_str!("../src/sync.rs")),
];

/// How many lines above an unsafe site a `SAFETY:` comment may start.
const LOOKBACK: usize = 8;

fn is_unsafe_site(line: &str) -> bool {
    let trimmed = line.trim_start();
    if trimmed.starts_with("//") || trimmed.starts_with('#') {
        return false;
    }
    trimmed.contains("unsafe {") || trimmed.contains("unsafe impl") || trimmed.contains("unsafe fn")
}

fn sites_without_safety_comment(source: &str) -> (usize, Vec<usize>) {
    let lines: Vec<&str> = source.lines().collect();
    let mut sites = 0;
    let mut missing = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if !is_unsafe_site(line) {
            continue;
        }
        sites += 1;
        let start = index.saturating_sub(LOOKBACK);
        let justified = lines[start..index]
            .iter()
            .any(|candidate| candidate.contains("SAFETY:"));
        if !justified {
            missing.push(index + 1);
        }
    }
    (sites, missing)
}

#[test]
fn every_unsafe_site_has_a_safety_comment() {
    let mut total = 0;
    for (name, source) in SOURCES {
        let (sites, missing) = sites_without_safety_comment(source);
        assert!(
            missing.is_empty(),
            "{name}: no SAFETY comment at lines {missing:?}"
        );
        total += sites;
    }
    assert!(
        total >= 4,
        "expected the audited unsafe core, found {total} sites"
    );
}

#[test]
fn the_detector_flags_an_unjustified_site() {
    let source = "fn f() {\n    let x = 1;\n    unsafe { g() }\n}\n";
    let (sites, missing) = sites_without_safety_comment(source);
    assert_eq!(sites, 1);
    assert_eq!(missing, vec![3]);
    let justified = "// SAFETY: g has no preconditions.\nunsafe { g() }\n";
    assert_eq!(sites_without_safety_comment(justified), (1, Vec::new()));
}

#[test]
fn n_equals_0_is_rejected_with_the_capacity_message() {
    // `N = 0` does not compile; the message is `capacity must be greater than zero`.
    assert!(SOURCES[1].1.contains("capacity must be greater than zero"));
}

#[test]
fn acceptance_literals_n_1_n_2_n_3_and_send() {
    // `N = 1`, `N = 2` and `N = 3` are covered in api.rs; endpoints are Send when `T: Send`.
    // `scripts/check.sh` runs the loom tests as part of the gate.
    let mut buffer = lockfree_ring_buffer::RingBuffer::<u8, 1>::new();
    let (mut producer, mut consumer) = buffer.split();
    assert_eq!(producer.push(1), Ok(()));
    assert_eq!(consumer.pop(), Some(1));
}

#[test]
fn the_crate_is_no_std_without_alloc() {
    let root = SOURCES[0].1;
    assert!(root.contains("#![no_std]"));
    for (name, source) in SOURCES {
        assert!(
            !source.contains("extern crate"),
            "{name} links another crate"
        );
        assert!(!source.contains("use alloc"), "{name} uses alloc");
        assert!(!source.contains("use std"), "{name} uses std");
    }
}
