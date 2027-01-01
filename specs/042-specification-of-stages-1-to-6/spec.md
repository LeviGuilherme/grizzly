# Feature Specification: The specification of stages 1 to 6

**Feature Branch**: `feat/042-specification-of-stages-1-to-6`

**Created**: 2027-01-01

**Status**: Approved

**Input**: The first half of the sixth plan of stage 8 (`specs/037-boards/spec.md`), release v0.8.0:

- **FEAT-108**: the specification paragraphs of stages 1 to 6.
- **ADJ-036**: the translations say conference where the book says check.
- **IMP-130** (new): a test of the orders of tasks passes its limit of time on a slow macOS machine.

The book stays the source of truth (ADR-0004), and the format, the tool and the site of the specification are the ones of ADR-0065.

## What exists today

| | Written | Missing |
| --- | --- | --- |
| Rules | 288, of stages 7 and 8 | The ones of Chapters 1 to 24 and of the appendices |
| Error codes | The ones of stages 7 and 8 | 30 with no rule, and 27 with a part |
| Traps | The ones of tasks and chips | 9 with no rule, and 4 with a part |
| Grammar | The rules of stages 7 and 8 | 69 rules |
| Cases named by a rule | Stages 7 and 8 | 774 cases of stages 1 to 6 |

## Clarifications

### Questions for the owner

Confirmed by the owner with the approval, on 2027-01-01.

- Q: Does each case of stages 1 to 6 get a rule? → A: each one is named by a rule, or is in `cases.toml` with the reason, as in stages 7 and 8. It is what shows a rule that was forgotten.
- Q: Does the library (`std.text`, `std.list`, `std.map` and the others) get a rule for each function? → A: no. The language specifies what the compiler knows: the collections with their capacity, who owns their elements, when they trap and what gives them back. The functions of each module are in `grizzly doc std`, which is made from the code.

## The rules

1. Each rule of the language in Chapters 1 to 24 and Appendices A, B, D and E has one paragraph, with its identifier, its chapter and its cases.
2. The pages are ordered by subject and not by chapter, before the ones of stage 7: **The text of a program**, **Values and types**, **Statements**, **Functions**, **Ownership and references**, **Structs**, **Enums and optionals**, **Errors**, **Modules and packages**, **Templates and interfaces**, **Closures and iteration**, **Collections and memory**, **Pools and resources**, **Tests** and **The command**.
3. `missing` in `docs/spec/pending.toml` ends empty for errors, traps and grammar, and so does `partial`. The page "Not written yet" leaves the site, and the tool refuses an item without a rule from then on.
4. `stages` in `docs/spec/cases.toml` has the eight stages.
5. Where writing a paragraph shows that the book is silent, or says two things, the book is corrected first, with a case. Where the compiler does something else than the book, it is a bug: a case that fails, and the correction, in this plan when it is small and in the backlog when it is not.
6. An identifier never changes, so the names of the 288 rules stay.
7. In the translations of the book, a check is `check`, `vérification` and `comprobación`, and `docs/po/fixes.toml` keeps it so for new text.
8. The test of the orders does the same work and keeps its limit. What changes is the time that it takes on macOS, where each order pays for a new process.

## User Scenarios & Testing

### User Story 1 - Someone who writes a tool finds the rule (Priority: P1)

**Independent Test**: for 20 questions chosen from the error codes and from the operators, the answer is one paragraph, with a case that shows it.

**Acceptance Scenarios**:

1. **Given** any error code of Appendix C, **When** it is searched in the site, **Then** there is at least one rule that says when it happens.
2. **Given** a rule of stages 1 to 6, **When** its case is opened, **Then** the case is a program that the rule explains.

### User Story 2 - The project knows what the language is (Priority: P1)

**Independent Test**: `python3 docs/tools/spec.py check` passes with no pending item.

**Acceptance Scenarios**:

1. **Given** a new error code without a rule, **When** the check runs, **Then** it fails.
2. **Given** a new case in any stage that no rule names, **When** the check runs, **Then** it fails.

### Edge Cases

- A behaviour that only the compiler decides today, such as the limit of a depth: it is written in the book, or said with "is not specified".
- A case that proves several rules is named by each of them.
- Chapter 4 and Chapter 18 say the same rule in two places: one paragraph, with the two chapters.

## Success Criteria

- **SC-001**: `missing` and `partial` are empty, and the eight stages are in `stages`.
- **SC-002**: every case of the suite is named by a rule or has a reason, and at most 1 in 10 has only a reason.
- **SC-003**: each difference found between the book and the compiler has a case and is corrected, or is a bug in the backlog with its severity.
- **SC-004**: no paragraph of the book's translations says `conference`, `conférence` or `conferencia` for a check.
- **SC-005**: on the machines of GitHub with macOS, the test of the orders takes at most half of its limit.

## Out of this plan

- A specification in other languages: English only (ADR-0065).
- The page of the guarantees (FEAT-116, v0.9.0), which points to these paragraphs.
