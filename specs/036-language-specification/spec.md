# Feature Specification: The language specification

**Feature Branch**: `feat/036-language-specification`

**Created**: 2026-12-28

**Status**: Approved

**Input**: Release v0.7.0:

- **FEAT-107**: the language specification as a second book, with numbered paragraphs.
- The paragraphs of the rules of stage 7 (Chapters 25 and 26), which FEAT-107 asks of every stage from now on.

FEAT-108, the paragraphs of stages 1 to 6, moves to v0.8.0 (owner, 2026-12-28).

## What exists today

The book teaches the language and defines it (ADR-0004). Someone who writes a tool, or asks what exactly a line means, has to find the sentence in a text ordered for learning. The rules are held by 1,232 cases of the acceptance suite, but nothing says which case proves which rule.

Not in this plan: the paragraphs of stages 1 to 6 (FEAT-108); translations of the specification; the functions of the library that are not part of the language (`std.net`, `std.process`, `std.serial`, `std.http`), which `grizzly doc` describes; a link from the messages of the compiler to a paragraph.

## Clarifications

### Decided before

- A specification in the format of a site, beside the book, starting in v0.7.0 (owner, 2026-12-26).
- v0.7.0 has the site and the rules of stage 7 (owner, 2026-12-28).
- English only, ordered by subject; the book wins where the two differ (FEAT-107, ADR-0004).

### To confirm with the approval of the plan

- Q: Where is it read? → A: `/spec/` beside the released book and `/dev/spec/` beside the one being written, with a link from the book's Appendix E and from the README.
- Q: What does a reader see where nothing is written yet? → A: a page that lists the subjects, error codes and grammar rules still without paragraphs, and says that the book is the place to read them. The list only gets shorter.
- Q: May a paragraph have no case? → A: only when it says why, as for what no program can show. The reason is printed with it.

## The rules

### The document

1. `docs/spec/` is an mdBook in English, with the theme and the colours of the book. Its pages follow the subjects: how to read it, lexical structure, types, expressions, statements, declarations, single owner, modules, generics, concurrency, traps, errors. A subject with no paragraph has no page.
2. A rule is a paragraph with an identifier of lower-case words and dots, such as `task.group.join`. The page shows it beside the paragraph, as a permanent link.
3. An identifier is never given to another rule. One that goes away stays in the list of retired ones.
4. The wording is fixed: "shall" for what a program must do, with the error code when it does not; "traps" with the kind; "is not specified" for what may change from one run to another, which is listed on a page of its own. No behaviour is undefined.
5. Each rule names the chapter of the book it comes from and the cases of the suite that prove it, or says why there is none.

### The tool

6. `docs/tools/spec.py` is the preprocessor that turns the mark of a rule into its paragraph, builds the site and, with `--check`, holds the document to these rules: identifiers are unique and not reused; the chapters and the cases it names exist; the error codes and traps it names exist.
7. Every error code and trap of Appendix C and every rule of the grammar of Appendix E is in a paragraph or in the list of what is not written yet. An item in both fails, and so does an item in neither.
8. A case of the stages whose paragraphs are written (today, stage 7) is named by some rule, or is in the list of cases that hold something else, such as a defect of the compiler.
9. Each Grizzly block of the specification parses with the grammar, as the ones of the book do.

### The site and the stages

10. The Book workflow checks, builds and publishes it with the book.
11. A stage closes only with the paragraphs of its own rules written, which `AGENTS.md` says and rule 7 checks.

### The paragraphs of stage 7

12. Tasks and groups; what one task may use of another; channels and `select`; time in tasks; stacks; `Atomic`, `Mutex` and the order of locks; global variables; what the compiler notes of a function and `@pure`; supervised groups; the traps `stack`, `deadlock` and `poisoned`; the parts of `slice.split`.
13. Where writing a paragraph shows that the book is silent, ambiguous or different from the compiler, the book is fixed first, and a difference is a bug in the backlog.

## User Scenarios & Testing

### User Story 1 - Find the exact rule (Priority: P1)

**Acceptance**: **Given** a reader who wants to know what `send` does when no one receives any more, **Then** the page of channels has one paragraph that says it, with a link to share and the case that proves it.

### User Story 2 - A rule cannot be forgotten (Priority: P1)

**Acceptance**: **Given** a pull request that adds an error code and no paragraph, **Then** the check fails and names the code.

### User Story 3 - Know what is missing (Priority: P2)

**Acceptance**: **Given** a reader looking for a rule of stage 3, **Then** the specification says that it is not written yet and sends them to the book.

## Success Criteria

- **SC-001**: `spec.py --check` passes, and fails for each of the defects of rules 6 to 9, each with a test.
- **SC-002**: Every case of `tests/etapa-7/` is named by a rule or by the list of rule 8.
- **SC-003**: Every error code that stage 7 brought (`E0511`, `E0512`, `E0513`, and the use of `E0501` between tasks) and the traps `stack`, `deadlock` and `poisoned` are in paragraphs.
- **SC-004**: Building the book does not change, and the site has both, with every link working.
