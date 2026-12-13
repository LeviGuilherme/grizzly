# Risk prototype

A throwaway study that answers the four questions of the roadmap's risk prototype (`specs/roteiro.md`) before the stages that depend on them: the cost of the always-on checks, whether the pools each function changes can be inferred, whether a program fits the Arduino Uno, and whether the stack analysis closes. The answers are in the report, `specs/008-risk-prototype/report.md`.

Nothing here is part of the compiler. The compiler's build, tests and CI never read this folder, and it is removed once the author has decided the changes the report proposes.

| Folder | What it answers |
| --- | --- |
| `cost/` | The cost of the checks: Grizzly programs of stages 1 and 2, their hand-written C versions and `measure.py` |
| `analyzer/` | Pool inference and stack analysis: a small Rust package over hand-written case descriptions (`specs/008-risk-prototype/contracts/case-format.md`) |
| `avr/` | The size on the Arduino Uno: blink and serial echo in plain C and in the form the compiler would emit, and `measure.py` |
| `results/` | The tables the scripts write and the report quotes |

How to reproduce every number: `specs/008-risk-prototype/quickstart.md`.
