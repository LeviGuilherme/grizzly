# Quickstart: Contribution governance

1. Conformance check, locally:
   `python docs/tools/check_contribution.py --body-file body.md --base origin/dev --head HEAD`
   prints each failure and exits with 1, or prints "Conformance check passed." and exits with 0.
2. Its tests: `python -m unittest docs/tools/test_check_contribution.py`.
3. Architecture test: `cargo test --test architecture`; adding `use crate::emit;` to `src/parser.rs` makes it fail naming both modules.
4. Rulesets: import both files of `.github/rulesets/` (CONTRIBUTING.md, "For maintainers"), then run MT-GOV-001.
