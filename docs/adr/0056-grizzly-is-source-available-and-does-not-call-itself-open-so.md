---
id: 56
title: Grizzly is source-available and does not call itself open source
status: accepted
date: '2026-12-27'
version: v0.7.0
subsystems: [repository, distribution]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0056: Grizzly is source-available and does not call itself open source

## Context

The compiler, the tools, the documentation and the tests are licensed under FSL-1.1-ALv2, and the runtime embedded in every compiled program under MIT-0 (`NOTICE`). The FSL allows any use except offering the software in a commercial product or service that competes with it, and each release becomes Apache-2.0 two years after it is published.

The README already called Grizzly source-available, but the vision said "Open source with no revenue for now". The FSL is not an open source license by the Open Source Definition, because it restricts one kind of use. A project that calls itself open source under it is corrected in public at once, and the correction replaces the conversation about the language.

On 2026-12-26 the owner confirmed the license: anyone may read, use, study and modify the source, and the owner keeps control over competing commercial offers during the first years.

## Decision

- The license does not change.
- The project calls itself **source-available** everywhere: the vision, the README, the book, the site and every announcement. It does not call itself open source or open.
- Wherever the license is described, three facts are stated: any use is allowed except a competing commercial product or service; each release becomes Apache-2.0 two years after its publication; and the runtime is MIT-0, so compiled programs and the generated C carry no obligation toward the project.

## Alternatives Considered

- **Move the compiler to Apache-2.0 now and protect the project by its trademark**: the widest adoption (companies, distributions, venues that take only open source), at the price of the control over competing commercial offers that the owner wants while the language establishes itself.
- **Keep the FSL and keep saying open source**: false by the definition readers use.

## Consequences

Venues restricted to open source projects are not used to announce Grizzly, and some companies and distributions will not adopt a release before its conversion to Apache-2.0. The conversion gives a plain answer about the project's future: every release is Apache-2.0 after two years, whatever happens to the project.

The book's introduction addresses "open source developers" and says the compiler, the specification and the book are open; aligning it is backlog item ADJ-022.
