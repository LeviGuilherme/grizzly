---
id: 19
title: Finish in Rust, translate faithfully to Grizzly, then build the new parts in Grizzly
status: accepted
date: '2026-12-14'
version: v0.3.0
subsystems: [compiler]
supersedes: []
superseded_by: []
amends: [2]
amended_by: []
---

# ADR-0019: Finish in Rust, translate faithfully to Grizzly, then build the new parts in Grizzly

## Context

[ADR-0002](0002-compiler-written-in-rust-with-no-dependencies.md) made the first compiler a single Rust crate and said it is rewritten in Grizzly after stage 9 (EPIC-010), as a stress test of the language. The performance path ([ADR-0017](0017-performance-equal-to-c-and-rust-and-tasks-equal-to-go-are-pr.md), [ADR-0018](0018-two-code-generation-paths-c-stays-and-llvm-ir-as-text-is-add.md)) adds four large pieces of compiler work: an intermediate representation, a range analysis over it, the LLVM IR path and the performance of the task runtime. They can be written in Rust before the rewrite, or in Grizzly after it. The owner decided on 2026-12-13 that the new compiler work is written in Grizzly.

Everything the rewrite needs arrives by stage 9: enums with data (stage 3), `List`, `Text` and `Map` (4), pools (6), `std.fs` (2) and `std.process` (9).

## Decision

1. **Finish the compiler in Rust**, stages 3 to 9, with the C path only. v1.0.0 is that compiler: the complete language of the book. The improvements already scheduled on the typed tree (IMP-005, IMP-012, IMP-013, IMP-014) stay in the Rust compiler, because they are translated with it. Until the translation, the Rust compiler keeps to constructs with a direct Grizzly equivalent.
2. **Translate it faithfully to Grizzly** (stage 10). The translation changes nothing. It is proven by equivalence (for every case of every stage, the same C byte for byte and the same diagnostics as the Rust compiler) and by a fixed point (the compiler built by itself builds itself again to identical C).
3. **Build the new parts in Grizzly, once**: the intermediate representation (stage 11), the range analysis over it (12), the LLVM IR path (13) and the task runtime performance work (14).
4. **The Rust compiler is frozen** as the oracle of the translation release and removed in the next one. From then on a build from source starts from the compiler's own generated C, published as a single unit with each release, so it needs only a C compiler. ADR-0002's rule (stable Rust, no `unsafe`, no dependencies) holds until that removal.

## Alternatives Considered

- **Build the representation, the analysis and the LLVM path in Rust first**: the goal's later steps would arrive sooner, but that code would be written twice or make the translation several times larger, and it would delay the complete language.
- **Translate and redesign together**: one step less, and no equivalence proof, because the output of the two compilers would differ by design.
- **Keep the Rust compiler for good**: no translation risk, but Grizzly would never be shown to build a large program of its own, which is what EPIC-010 exists to show, and two compilers would be maintained.
- **Write the compiler in Grizzly before the language is complete**: the compiler needs collections, pools and process control, which arrive in stages 4 to 9.

## Consequences

v1.0.0 does not wait for the performance path; it carries the step of ADR-0017 that the C path can reach. The translation is a large release with no visible change, and its only acceptance is the two proofs. If the translation finds the language hard to use for a program of this size, the finding goes to the book first ([ADR-0004](0004-the-book-defines-the-language-and-is-the-acceptance-test.md)), not into a private workaround. After the Rust compiler is removed, `cargo` is no longer needed to build Grizzly, the suite runner is `grizzly test`, and the C path becomes part of how the compiler itself is built, which is one more reason it stays. The sequence in full is in `specs/performance-path.md`.
