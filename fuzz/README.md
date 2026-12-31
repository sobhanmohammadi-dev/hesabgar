# Fuzz targets

These targets use `cargo-fuzz` and `libfuzzer-sys`. They are excluded from
the workspace and are not built by normal workspace commands.

Targets:

- `parse_expression`: parses UTF-8 input, then checks canonical print/reparse,
  serialization round-trip, node-ID consistency, and validation panic safety.
- `parse_relation`: parses relations and equations, checks relation
  print/reparse, and calls relation validation.
- `deserialize_expression`: calls `Context::deserialize` on raw input and on
  `tusi-expr-v1:`-prefixed input, then checks serialization round-trip.

Run locally with a nightly toolchain and `cargo-fuzz`:

```bash
cargo install cargo-fuzz
cargo +nightly fuzz run parse_expression
cargo +nightly fuzz run parse_relation
cargo +nightly fuzz run deserialize_expression
```

The fuzz targets were not executed in the offline development session
because `cargo-fuzz` and a nightly toolchain were not available. The parser
property tests in `crates/tusi/tests/properties.rs` cover similar
round-trip and panic-safety checks under `cargo test`.
