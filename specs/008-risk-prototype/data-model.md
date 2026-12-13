# Data model: Risk prototype

## Question

| Field | Meaning |
| --- | --- |
| id | `cost`, `pools`, `size`, `stack` |
| promise | the sentence of the book or vision under test, with chapter |
| measurements | the measurements that answer it |
| verdict | `holds`, `holds with a change`, `does not hold` |
| proposed change | text for the book, `TECH_SPEC.md` or the roadmap; empty when the verdict is `holds` |

## Measurement (cost and size)

| Field | Meaning |
| --- | --- |
| program | name and source path of each version |
| environment | machine, operating system, C compiler and version, flags, compiler commit |
| runs | number of runs (at least 30 for time) |
| result | median and interquartile range of time, `.text` size; for AVR, program and working memory |
| ratio | Grizzly / C for each result |
| checks | per kind (bounds, overflow, convert, div), the count left in the generated C |

Rule: a measurement whose two versions print different outputs is invalid and is not recorded.

## Analyzer case

| Field | Meaning |
| --- | --- |
| functions | name, frame size in bytes, pools it changes directly, `@pure` mark |
| calls | direct calls, calls through an `fn` type, calls through an interface method |
| values | which functions are taken as values of each `fn` type |
| implementations | which functions implement each interface method |
| tasks | name and entry function |
| expected | for each function, its set of changed pools; for each task, its stack in bytes or `cannot` with the reason |

States of an answer: `answered` (matches the expected one), `different` (a defect in the analysis or in the case), `cannot` (with the reason: recursion, unresolved indirect call). A case expects either a value or `cannot`.

## Report

One section per question, in the order `cost`, `pools`, `size`, `stack`, then the list of proposed changes; shape in `contracts/report.md`.
