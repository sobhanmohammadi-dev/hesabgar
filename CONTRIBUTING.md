# Contributing to hesabgar

Thank you for your interest. This project is under active pre-1.0
development. Read the engineering documents in `docs/engineering/` and the
Tusi contributing guide in `crates/tusi/CONTRIBUTING.md` before making a
large change.

## Development setup

Use Rust 1.85 or newer (edition 2024). From the repository root:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo build --workspace --examples --benches
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features
bash crates/tusi/scripts/check-version.sh
cargo package --manifest-path crates/tusi/Cargo.toml --allow-dirty --no-verify
cargo package --manifest-path crates/hesabgar-core/Cargo.toml --allow-dirty --no-verify
cargo package --manifest-path crates/hesabgar-workspace/Cargo.toml --allow-dirty --no-verify --list
cargo +1.85.0 check --workspace --all-targets --locked
```

The `.cargo/config.toml` file sets the resolver to prefer Rust 1.85
compatible dependency versions. Keep `Cargo.lock` compatible with Rust 1.85
when adding desktop dependencies. Full packaging of `hesabgar-workspace` waits
until its internal `hesabgar-core` dependency is published, so CI checks its
package file list instead.

Do not use `cargo test --all-targets` for timing: it runs the custom
`harness = false` benchmark binaries in debug mode. Use
`cargo bench --workspace` for performance measurements.

## Engineering rules

- Understand existing code and tests before modifying or replacing it.
- Mathematical correctness comes before speed, UI, or code simplicity.
- Every operation must have documented domains, restrictions, and error
  behavior. Never claim unsupported capability.
- Keep the mathematical core independent of desktop, mobile, web, graphics,
  and OS APIs. `tusi`, `hesabgar-core`, and `hesabgar-workspace` must not
  depend on GUI crates; only `apps/hesabgar-desktop` may use `egui`/`eframe`.
- Prefer no new runtime dependency. Justify any new dependency.
- Do not silence warnings with blanket allowances.
- Do not add `unsafe` code.
- Add tests for new behavior and regression tests for fixed bugs.
- Update documentation and `CHANGELOG.md` alongside public behavior
  changes.
- Measure before optimizing; update benchmark archives when performance
  changes.

## Branching, versioning, and commits

- Milestones use version branches: `v0.0.1`, `v0.0.2`, `v0.1.0`, ...
- Create the next version branch only after the previous milestone passes
  its completion gate.
- Keep the version below `1.0.0`. Never create a `1.0.0` branch, tag, or
  release.
- Use focused working branches for substantial independent tasks.
- Commit small, coherent, verified changes with Conventional Commit
  messages, for example:
  - `feat(tusi): add exact rational arithmetic`
  - `fix(parser): reject unmatched parentheses`
  - `test(solver): verify linear equation transformations`
  - `docs(engineering): record repository audit`
- Do not rewrite shared history, force-push, or discard uncommitted work
  without explicit authorization.
- Do not push branches or tags to the remote unless explicitly authorized.

## License

The repository root is Apache-2.0. Tusi is dual licensed `MIT OR
Apache-2.0`. Contributions are accepted under the license of the files
they modify.
