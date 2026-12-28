---
id: 65
title: The specification says each rule in a paragraph with its cases, and the book still wins
status: accepted
date: '2026-12-28'
version: v0.7.0
subsystems: [book, acceptance, repository]
supersedes: []
superseded_by: []
amends: [4]
amended_by: []
---

# ADR-0065: The specification says each rule in a paragraph with its cases, and the book still wins

## Context

The book defines the language and teaches it (ADR-0004). Someone who writes a tool, or asks what a line means, has to find one sentence in a text ordered for learning, and nothing says which of the 1,232 cases of the suite proves it. ADR-0004 refused a separate reference because a second source drifts from the first. The owner asked for a specification that grows with the language, read on the site (2026-12-26), and for v0.7.0 to have the site and the rules of stage 7 (2026-12-28).

## Decision

- **A second mdBook in `docs/spec/`**, in English only, ordered by subject, published at `/spec/` beside each version of the book. The book still defines the language: where the two differ, the specification is wrong.
- **One rule, one paragraph**, with a permanent identifier such as `task.group.join`. An identifier is never given to another rule.
- **Each rule names its chapters and the cases that prove it**, or says why no program can show it. That is what keeps it from drifting: the suite holds the compiler to the case, and the rule points to the case.
- **Nothing is left out in silence.** `docs/tools/spec.py check` fails when an error code, a trap or a rule of the grammar is neither in a paragraph nor in the list of what is not written yet, which the site shows. For a stage whose rules are written, each case is named by a rule or is in a list with the reason.
- **What may change from one run to another is said with "is not specified"** and gathered on one page. No behaviour is undefined.
- **A stage closes only with its own rules written.** Stages 1 to 6 come in v0.8.0 (FEAT-108).

## Alternatives Considered

- **Identifiers inside the book**: one source, but a text ordered for learning, in four languages, cannot be read as a reference.
- **Numbers, as in the C standard**: they change when a paragraph enters the middle.
- **A generator that writes the rules from the compiler**: it would describe whatever the compiler does.
- **Spec Kit's specifications**: they say what a delivery changes, and not what the language is.

## Consequences

Writing the 116 rules of stage 7 found two behaviours of Chapter 26 with no case (`f57` and `p45` of `tests/etapa-7/`) and no difference between the book and the compiler. Each new error code, trap, grammar rule or case of a written stage now asks for a line in `docs/spec/`, which CI checks. Checked by `docs/tools/test_spec.py` and by `spec.py check` in CI.
