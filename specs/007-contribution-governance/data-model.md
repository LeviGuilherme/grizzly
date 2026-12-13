# Data Model: Contribution governance

## Pull request facts (input of the conformance check)

| Field | Source | Rules |
| --- | --- | --- |
| path | `Path:` line of the description | One of `full`, `short`, `release`; required |
| backlog items | ids like `FEAT-012`, `BUG-003`, `IMP-003`, `ADJ-001` in the description | At least one on the short path |
| changed files | `git diff --name-status base...head` | Status A, M, D, R per file |
| author association | event | First-time values require the agreement sentence |
| base branch | event | `release` path only into `main` from `dev` |

## Failure

| Field | Meaning |
| --- | --- |
| rule | Short id (`path`, `spec`, `plan`, `clarify`, `backlog`, `adr`, `agreement`) |
| message | What is missing and how to fix it |

## Phase table (architecture test)

| Phase | Order | Modules |
| --- | --- | --- |
| foundation | 0 | `span`, `diag`, `types` |
| reading | 1 | `lexer`, `parser`, `ast`, `modules` |
| signatures | 2 | `sigs` |
| bodies | 3 | `tast`, `check`, `borrow`, `bounds` |
| emission | 4 | `emit` |
| driver | 5 | `driver`, `lib`, `main`, `bin/grz` |

A module may reference modules whose order is lower or equal.
