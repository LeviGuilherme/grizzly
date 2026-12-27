---
id: 55
title: Contributions open in phases, and the owner keeps the principles
status: accepted
date: '2026-12-27'
version: v0.7.0
subsystems: [repository]
supersedes: []
superseded_by: []
amends: [13]
amended_by: []
---

# ADR-0055: Contributions open in phases, and the owner keeps the principles

## Context

[ADR-0013](0013-contributions-through-reviewed-pull-requests-and-the-protocol.md) opened Grizzly to contributions through reviewed pull requests, and `CONTRIBUTING.md` welcomed bug reports, test cases, documentation and code.

The language is still being defined: the book gains a stage with each release until v1.0.0, and after it the compiler is translated to Grizzly (v1.1.0) and the Rust compiler is removed (v1.2.0). The project has one maintainer. A change to the compiler or to the language that arrives from outside while the design still moves either slows the stages or is refused, and code written for the Rust compiler is about to be replaced.

On 2026-12-26 the owner decided to lead the initial development alone and to open the evolution of the language to the community once it is stable and adopted, with the principles of the language staying with the owner.

## Decision

- **Phase 1, until v1.2.0 is released.** From outside, the project takes evidence, not changes to the compiler or the language:
  - reports of defects, as issues, with the program that shows them;
  - reports of a program that compiles and breaks a guarantee of the language;
  - failing cases for the acceptance suite and programs for the performance suite and the safety set, in any of their languages, as pull requests on the short path.

  A pull request from outside that changes the compiler, the runtime, the tools, the installers, the book or the language is not accepted in this phase; the idea is welcome as an issue.
- **Phase 2, from v1.2.0.** Contributions of code and proposals for the language come through reviewed pull requests and the Dev Cycle Protocol, as ADR-0013 describes.
- **In both phases** the owner decides what merges, and the principles of the language change only by the owner's decision: the non-goals of `docs/product/VISION.md`, the book as the definition of the language (ADR-0004) and the compiler with no `unsafe` and no dependencies (ADR-0002).
- The contributor agreement and the checks of ADR-0013 apply to every pull request in both phases.

## Alternatives Considered

- **Stay open to code from the first public release**, as ADR-0013 reads: one maintainer would review outside changes to a compiler whose language changes at every stage, and most would be refused.
- **Never take code from outside**: simple to state, but the owner wants the community to evolve the language once it is stable.
- **Open at v1.0.0**: the language is complete then, but the compiler is about to be translated and reorganized, so contributions would target code that is replaced within two releases. From v1.2.0 a contributor writes Grizzly.

## Consequences

`CONTRIBUTING.md` and the README say what the project takes today and name the release that opens the second phase. The rulesets, the `conformance` check and the contributor agreement do not change.

The opening is tied to a release of the roadmap, so it moves if the roadmap moves; the public text names the release, not a date. The two public invitations of the launch (break a guarantee, bring a benchmark) are the contributions of the first phase.

The book's introduction still says that contributions are welcome without the phases; aligning it is backlog item ADJ-022.
