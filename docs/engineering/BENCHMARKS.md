# Benchmarks

- Status: baseline infrastructure and measured results through hesabgar
  v0.4.0 branch (Tusi 0.4.0)
- Date: 2027-01-01
- Raw local runs: `docs/engineering/benchmarks/v0.0.1-local.txt`,
  `v0.0.2-local.txt`, `v0.2.0-local.txt`, `v0.4.0-local.txt`
- Existing archive: `crates/tusi/archives/benchmarks/`

## 1. Benchmark infrastructure

Four custom benchmarks exist in `crates/tusi/benches/`. They use
`harness = false`, `std::time::Instant`, and `std::hint::black_box`; there
is no Criterion dependency and no statistical confidence interval.

| Benchmark | Measures |
| --- | --- |
| `baseline.rs` | rational new/add/mul/div; complex mul/div; static 4x4 and 8x8 matrix multiply; vector dot; 2x2/3x3 determinant; float add/mul/div; interval add/mul/div; dynamic 8x8 matrix multiply; BigInt add/mul/div; BigRational add/mul; dense vs skip-zero sparse 8x8 multiply |
| `comparison.rs` | Tusi rational arithmetic vs `num-rational 0.4.2`; Tusi static matrix multiply vs `nalgebra 0.33.2` |
| `symbolic.rs` | symbolic parse, print, simplify, identity apply, exact eval, differentiate, integrate, expand, polynomial multiply/GCD/factor, quadratic solve |
| `sets.rs` | set parse, union, intersection, difference, membership, subset check, serialize round-trip |

Run from the repository root:

```bash
cargo bench --workspace
```

The output is plain text with total time, time per operation, and a
checksum. Environment metadata is recorded with each archived run. The
Python script `crates/tusi/scripts/benchmark_symbolic.py` is an optional
external comparison with SymPy/SymEngine; it is not a crate dependency and
not part of `cargo bench`.

`cargo test --all-targets` also executes these `harness = false` binaries
in debug mode. Do not use that mode for performance conclusions; use
`cargo test --workspace` for tests and `cargo bench --workspace` for
benchmarks.

## 2. Local v0.0.1 release baseline

Environment recorded in `docs/engineering/benchmarks/v0.0.1-local.txt`:

- Date: 2026-12-30T10:40:24Z
- OS: Linux 4.19.0-gvisor x86_64
- CPUs: 2 vCPU shared cloud VM, 4 GiB RAM
- rustc: 1.101.0 (4fe83d837 2026-12-22)
- cargo: 1.101.0 (6b5fa4792 2026-12-16)
- Profile: release (`bench` profile)
- Runs: single run (not a five-run sample)

Representative results:

| Case | ns/op |
| --- | ---: |
| `rational::new` | 107.9 |
| `rational::add` | 138.7 |
| `rational::mul` | 104.9 |
| `rational::div` | 109.1 |
| `complex::mul` | 427.2 |
| `complex::div` | 798.4 |
| `matrix4x4::mul` | 6,542.5 |
| `matrix8x8::mul` | 49,818.5 |
| `vector16::dot` | 2,245.0 |
| `matrix2x2::determinant` | 211.5 |
| `matrix3x3::determinant` | 879.9 |
| `float::add` | 1.6 |
| `float::mul` | 1.5 |
| `float::div` | 1.9 |
| `interval::add` | 5.0 |
| `interval::mul` | 7.9 |
| `interval::div` | 14.0 |
| `dmatrix8x8::mul` | 51,087.1 |
| `bigint::add` | 124.6 |
| `bigint::mul` | 259.3 |
| `bigint::div` | 6,666.5 |
| `bigrational::add` | 16,876.0 |
| `bigrational::mul` | 15,568.1 |
| `dmatrix8x8_sparse::mul_dense` | 56,887.0 |
| `dmatrix8x8_sparse::mul_skipzero` | 15,482.3 |
| `symbolic::parse` | 20,284.8 |
| `symbolic::print` | 1,110.2 |
| `symbolic::simplify` | 22,524.8 |
| `symbolic::eval_exact` | 12,768.7 |
| `symbolic::differentiate` | 102,260.8 |
| `symbolic::integrate` | 52,706.4 |
| `symbolic::expand` | 1,313,194.9 |
| `symbolic::poly_mul` | 609,544.8 |
| `symbolic::poly_gcd` | 19,521.0 |
| `symbolic::solve_quadratic` | 83,728.1 |

Comparison run (same session, release):

| Case | Tusi ns/op | Other ns/op |
| --- | ---: | ---: |
| `rational::add` | 109.9 | 158.2 (`num-rational`) |
| `rational::mul` | 88.2 | 150.4 (`num-rational`) |
| `rational::div` | 78.8 | 127.2 (`num-rational`) |
| `matrix4x4::mul` | 6,539.5 | 15,680.8 (`nalgebra`) |
| `matrix8x8::mul` | 57,278.6 | 154,353.2 (`nalgebra`) |

These comparisons are between different implementations and algorithms in
one run on a shared VM. They are not a general performance claim.

## 2.1 Local v0.0.2 run

Raw release output is archived at
`docs/engineering/benchmarks/v0.0.2-local.txt`. It uses the same shared
2-vCPU environment as the v0.0.1 run and is a single run, not a sample.
New v0.0.2 cases:

| Case | ns/op |
| --- | ---: |
| `symbolic::eval_nth_root` | 5,924.3 |
| `symbolic::eval_rational_power` | 5,914.9 |
| `display::format_rational` | 467.2 |

The archive also contains the existing baseline, comparison, and symbolic
cases from the same run. These numbers are not a general performance claim.

## 2.2 Local v0.2.0 symbolic run

Raw release output is archived at
`docs/engineering/benchmarks/v0.2.0-local.txt`. It ran
`cargo bench --locked --bench symbolic` in the same shared 2-vCPU
environment and is a single run, not a sample. New v0.2.0 cases:

| Case | ns/op |
| --- | ---: |
| `symbolic::identity_apply` | 23,077.1 |
| `symbolic::poly_factor` | 89,068.9 |

Existing simplification and expansion cases in the refreshed run measured
34,889.1 ns/op and 1,563,925.7 ns/op. These numbers are single-run local
measurements, not general performance claims.

## 2.3 Local v0.4.0 set run

Raw release output is archived at
`docs/engineering/benchmarks/v0.4.0-local.txt`. It ran
`cargo bench --locked --bench sets` in the same shared 2-vCPU environment
and is a single run, not a sample. Results:

| Case | ns/op |
| --- | ---: |
| `set::parse` | 227,852.2 |
| `set::union` | 5,646.2 |
| `set::intersection` | 2,558.2 |
| `set::difference` | 2,773.0 |
| `set::membership` | 52.9 |
| `set::subset` | 6,798.0 |
| `set::serialize_roundtrip` | 238,133.0 |

The set benchmark uses 64-element literals for parse/serialize/membership,
64-element operands for union/intersection/difference, and union plus subset
check for `set::subset`. These numbers are single-run local measurements, not
general performance claims.

## 3. Existing archived baseline

The v0.4.0 archive (`crates/tusi/archives/benchmarks/v0.4.0-benchmark-report.md`)
reports five-run medians on a shared 2-vCPU VM:

| Case | Archived median |
| --- | ---: |
| `symbolic::parse` | 21.4 us/op |
| `symbolic::print` | 0.89 us/op |
| `symbolic::simplify` | 24.1 us/op |
| `symbolic::eval_exact` | 12.9 us/op |
| `symbolic::differentiate` | 107.8 us/op |
| `symbolic::integrate` | 54.0 us/op |
| `symbolic::expand` | 1.24 ms/op |
| `symbolic::poly_mul` | 594.7 us/op |
| `symbolic::poly_gcd` | 19.2 us/op |
| `symbolic::solve_quadratic` | 83.3 us/op |

The v0.4.0 report also records a five-run SymPy 1.14.0 / SymEngine 0.16.0
comparison in Python. Those numbers include Python interpreter overhead and
are cross-language comparisons only.

## 4. Benchmark coverage against roadmap requirements

| Required area | Current coverage |
| --- | --- |
| Numeric arithmetic | Yes (`float::*`, `interval::*`) |
| Rational arithmetic | Yes (`rational::*`, `bigrational::*`) |
| Expression parsing | Yes (`symbolic::parse`) |
| AST construction | Included in parse; no separate construction benchmark |
| Symbolic simplification | Yes (`symbolic::simplify`) |
| Polynomial expansion | Yes (`symbolic::expand`) |
| Polynomial factorization | Yes (`symbolic::poly_factor`) |
| Identity rule application | Yes (`symbolic::identity_apply`) |
| Nth-root evaluation | Yes (`symbolic::eval_nth_root`) |
| Rational exponent evaluation | Yes (`symbolic::eval_rational_power`) |
| Numeric display formatting | Yes (`display::format_rational`) |
| Partial radical simplification | Not implemented; not benchmarked |
| Equation solving | Yes (`symbolic::solve_quadratic`); linear systems not benchmarked |
| Step-generation latency | Not implemented; not benchmarked |
| Set operations | Yes (`set::parse`, `set::union`, `set::intersection`, `set::difference`, `set::membership`, `set::subset`, `set::serialize_roundtrip`) |
| Serialization/deserialization | Set round-trip benchmarked (`set::serialize_roundtrip`); expression/step serialization only indirectly covered by parse/print |

## 5. Methodology limits

- Shared 2-vCPU cloud VM without frequency control; run-to-run spread can be
  large, especially for symbolic expand and BigInt division.
- Simple timing harness with no confidence interval, no warm-up control, no
  allocation measurement, and no Criterion statistics.
- Single-run local v0.0.1, v0.0.2, v0.2.0, and v0.4.0 baselines; earlier
  v0.3.1/v0.4.0 archives use five-run sampling.
- Do not compare measurements from substantially different environments or
  profiles. Record the environment with any new result.
- Optimization requires measurement before and after, with correctness tests
  passing. No optimization is claimed in v0.0.1 or v0.0.2.
