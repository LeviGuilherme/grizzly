<!--
Read CONTRIBUTING.md first. The "Contribution" check reads this description:
keep the "Path:" line and fill in what your path needs.
- full: features, refactors, interfaces, CI, several modules. Brings specs/NNN-slug/ and docs/plans/.
- short: small fixes, documentation, tests. Names the backlog item.
- release: dev into main only.
-->

Path: full

Backlog: <!-- FEAT-000, BUG-000, IMP-000 or ADJ-000 -->

Spec: <!-- specs/NNN-slug, on the full path -->

## Summary

<!-- What changes and why, in a few sentences. -->

## Checklist

- [ ] The spec, plan and tasks are complete, with no open clarification (full path)
- [ ] An ADR records each decision with alternatives; a new module in `src/` has its phase in `tests/architecture.rs`
- [ ] Tests cover the change (a regression test per bug) and `cargo test` passes
- [ ] Documentation is edited in place (`docs/architecture/`, README, the book)
- [ ] Manual tests in `tests/MANUAL_TESTS.md` are added or updated when needed

<!-- First contribution: keep the sentence below. -->
I agree to the Contributor License Agreement in CONTRIBUTING.md.
