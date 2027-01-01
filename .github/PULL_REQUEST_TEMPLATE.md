## Summary

What does this change do, and why?

## Related issues

Closes #

## Milestone and release

- Milestone / version branch:
- Target crate and version (if applicable):

## Checklist

- [ ] The design document or audit/roadmap entry is updated for behavior
      changes.
- [ ] Public items have Rustdoc with examples.
- [ ] Tests cover the new behavior and relevant mathematical laws.
- [ ] `cargo fmt --all --check` passes.
- [ ] `cargo clippy --workspace --all-targets --all-features -- -D warnings`
      passes.
- [ ] `cargo test --workspace` passes.
- [ ] `cargo build --workspace --examples --benches` passes.
- [ ] `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features`
      passes.
- [ ] `bash crates/tusi/scripts/check-version.sh` passes.
- [ ] Workspace crate versions stay below `1.0.0`.
- [ ] No `unsafe` code and no unfinished markers.
- [ ] `CHANGELOG.md` is updated.
- [ ] Benchmark results are archived if performance changed.

## Notes for reviewers

Trade-offs, limitations, or open questions.
