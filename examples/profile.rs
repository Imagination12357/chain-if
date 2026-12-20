//! Sampling profiler workload for chain-if. No third-party dependencies.
use chain_if::ChainIfExt;
use std::hint::black_box;

const REPEATS: u64 = 200_000_000;

// Keep the outer entry points distinct in samply, while allowing the iterator
// pipeline itself to be optimized and inlined inside each one.
#[inline(never)]
fn eager() -> u64 {
    let mut checksum = 0u64;
    for i in 0..REPEATS {
        let n = black_box((i & 15) + 1);
        let enabled = black_box((i & 1) == 0);
        let value: u64 = (0..n).chain_if(enabled, n..n * 2).sum();
        checksum = checksum.wrapping_add(black_box(value));
    }
    checksum
}

#[inline(never)]
fn lazy() -> u64 {
    let mut checksum = 0u64;
    for i in 0..REPEATS {
        let n = black_box((i & 15) + 1);
        let enabled = black_box((i & 1) == 0);
        let value: u64 = (0..n).chain_if_lazy(enabled, || n..n * 2).sum();
        checksum = checksum.wrapping_add(black_box(value));
    }
    checksum
}

#[inline(never)]
fn eager_else() -> u64 {
    let mut checksum = 0u64;
    for i in 0..REPEATS {
        let n = black_box((i & 15) + 1);
        let enabled = black_box((i & 1) == 0);
        let value: u64 = (0..n)
            .chain_if_else(enabled, n..n * 2, n * 2..n * 3)
            .sum();
        checksum = checksum.wrapping_add(black_box(value));
    }
    checksum
}

#[inline(never)]
fn lazy_else() -> u64 {
    let mut checksum = 0u64;
    for i in 0..REPEATS {
        let n = black_box((i & 15) + 1);
        let enabled = black_box((i & 1) == 0);
        let value: u64 = (0..n)
            .chain_if_else_lazy(enabled, || n..n * 2, || n * 2..n * 3)
            .sum();
        checksum = checksum.wrapping_add(black_box(value));
    }
    checksum
}

#[inline(never)]
fn reverse_lazy() -> u64 {
    let mut checksum = 0u64;
    for i in 0..REPEATS {
        let n = black_box((i & 15) + 1);
        let enabled = black_box((i & 1) == 0);
        // Forces the reverse path, including next_back and tail initialization.
        let value: u64 = (0..n)
            .chain_if_lazy(enabled, || n..n * 2)
            .rev()
            .fold(0u64, |acc, x| acc.wrapping_add(x));
        checksum = checksum.wrapping_add(black_box(value));
    }
    checksum
}

#[inline(never)]
fn partial_lazy() -> u64 {
    let mut checksum = 0u64;
    for i in 0..REPEATS {
        let n = black_box((i & 15) + 1);
        let enabled = black_box((i & 1) == 0);
        // The tail is constructed only if this consumes past the base.
        let take = black_box(((i >> 4) & 15) + 1);
        let value: u64 = (0..n)
            .chain_if_lazy(enabled, || n..n * 2)
            .take(take as usize)
            .sum();
        checksum = checksum.wrapping_add(black_box(value));
    }
    checksum
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "eager".into());
    let result = match mode.as_str() {
        "eager" => eager(),
        "lazy" => lazy(),
        "eager-else" => eager_else(),
        "lazy-else" => lazy_else(),
        "reverse-lazy" => reverse_lazy(),
        "partial-lazy" => partial_lazy(),
        _ => {
            eprintln!("Modes: eager, lazy, eager-else, lazy-else, reverse-lazy, partial-lazy");
            std::process::exit(2)
        }
    };
    println!("{mode}: {}", black_box(result));
}
