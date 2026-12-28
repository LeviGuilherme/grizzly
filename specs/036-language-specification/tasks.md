# Tasks: The language specification

**Input**: [spec.md](spec.md), [plan.md](plan.md)

## Phase 1: The format and the tool

- [x] T001 `docs/tools/spec.py`: read the rules of a page, their line of proof and the lists `ids.txt`, `pending.toml` and `cases.toml` (rules 2 to 6)
- [x] T002 `check`: identifiers, chapters, cases, error codes, traps and rules of the grammar, and nothing left out in silence (rules 3 and 5 to 8)
- [x] T003 `docs/tools/test_spec.py`: a small specification that passes, and a change to it for each defect (SC-001)
- [x] T004 ADR-0065, which amends ADR-0004

## Phase 2: The site

- [x] T005 `docs/spec/book.toml` and `docs/theme/spec.css`: the theme of the book, the identifier as a link and the proof under the paragraph (rules 1 and 2)
- [x] T006 `build`: the pages with their links, the lists of every rule, of what is not specified and of what is missing, and the links checked (rules 4, 7 and 10, SC-004)
- [x] T007 `book.py build` builds it beside the book; `book.yml` and `ci.yml` check it (rule 10)
- [x] T008 `check_grammar.py` reads the blocks of the specification (rule 9)

## Phase 3: The paragraphs of stage 7

- [x] T009 Tasks and groups, what tasks may use, channels, `select` and time (rule 12)
- [x] T010 Stacks, atomics and locks, global variables, what is known of a function, supervised groups and their traps (rule 12, SC-003)
- [x] T011 Every case of `tests/etapa-7/` named by a rule or listed in `cases.toml` (rule 8, SC-002)
- [x] T012 The behaviours of Chapter 26 that had no case: `f57` and `p45` (rule 13)

## Phase 4: Docs and close

- [x] T013 `AGENTS.md`: a stage closes only with its paragraphs (rule 11)
- [x] T014 Appendix E and its translations, `README.md`, `docs/architecture/book.md`, the skill
- [x] T015 Backlog, roadmap (FEAT-108 in v0.8.0), constitution and the protocol's checks
- [ ] T016 The pull request through CI
