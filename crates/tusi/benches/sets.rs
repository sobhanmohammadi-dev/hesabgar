//! Finite set benchmark suite for v0.4.0.
//!
//! Run with: `cargo bench --bench sets`
//!
//! This benchmark uses only `std::time::Instant` and `std::hint::black_box`.
//! It has no dependency and no harness.

use std::hint::black_box;
use std::time::Instant;

use tusi::symbolic::Context;

fn report(name: &str, iterations: u64, start: Instant, checksum: impl std::fmt::Debug) {
    let elapsed = start.elapsed();
    let total_ns = elapsed.as_nanos() as f64;
    let per_op = total_ns / iterations as f64;
    println!(
        "{name:<38} {iterations:>10} iterations  {total_ns:>14.0} ns total  {per_op:>10.1} ns/op  checksum={checksum:?}"
    );
}

fn main() {
    println!("tusi v{} set benchmark", env!("CARGO_PKG_VERSION"));
    println!(
        "profile: {}",
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
    );
    println!();

    let ctx = Context::new();
    let left_text = format!(
        "{{{}}}",
        (0..64)
            .map(|value| value.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    );
    let right_text = format!(
        "{{{}}}",
        (32..96)
            .map(|value| value.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    );
    let left = ctx.parse_set(&left_text).expect("valid left set");
    let right = ctx.parse_set(&right_text).expect("valid right set");
    let member = ctx.integer(42);

    {
        let iterations = 2_000;
        let start = Instant::now();
        let mut acc = 0_usize;
        for _ in 0..iterations {
            let set = black_box(&ctx)
                .parse_set(black_box(&left_text))
                .expect("valid set");
            acc ^= set.cardinality();
        }
        black_box(acc);
        report("set::parse", iterations, start, acc);
    }

    {
        let iterations = 20_000;
        let start = Instant::now();
        let mut acc = 0_usize;
        for _ in 0..iterations {
            let set = black_box(&left).union(black_box(&right));
            acc ^= set.cardinality();
        }
        black_box(acc);
        report("set::union", iterations, start, acc);
    }

    {
        let iterations = 20_000;
        let start = Instant::now();
        let mut acc = 0_usize;
        for _ in 0..iterations {
            let set = black_box(&left).intersection(black_box(&right));
            acc ^= set.cardinality();
        }
        black_box(acc);
        report("set::intersection", iterations, start, acc);
    }

    {
        let iterations = 20_000;
        let start = Instant::now();
        let mut acc = 0_usize;
        for _ in 0..iterations {
            let set = black_box(&left).difference(black_box(&right));
            acc ^= set.cardinality();
        }
        black_box(acc);
        report("set::difference", iterations, start, acc);
    }

    {
        let iterations = 100_000;
        let start = Instant::now();
        let mut acc = 0_usize;
        for _ in 0..iterations {
            acc += usize::from(black_box(&left).contains(black_box(&member)));
        }
        black_box(acc);
        report("set::membership", iterations, start, acc);
    }

    {
        let iterations = 10_000;
        let start = Instant::now();
        let mut acc = 0_usize;
        for _ in 0..iterations {
            let set = black_box(&left).union(black_box(&right));
            acc ^= usize::from(black_box(&right).is_subset(&set));
        }
        black_box(acc);
        report("set::subset", iterations, start, acc);
    }

    {
        let iterations = 5_000;
        let start = Instant::now();
        let mut acc = 0_usize;
        for _ in 0..iterations {
            let text = black_box(&left).serialize();
            let set = ctx.deserialize_set(black_box(&text)).expect("valid set");
            acc ^= set.cardinality();
        }
        black_box(acc);
        report("set::serialize_roundtrip", iterations, start, acc);
    }
}
