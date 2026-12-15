# Risk prototype: report

The four questions of the roadmap's risk prototype (`specs/roteiro.md`), answered after stage 2 with the compiler of v0.2.0. The code that produced every number was in `prototype/risk/`, removed once the author decided the changes; it stays in the history, last at commit d25e158. The measured results and the environment are in `results/` next to this report; how to reproduce is in `quickstart.md`.

| Question | Verdict | Proposed change, in one line |
| --- | --- | --- |
| 1. The cost of the always-on checks | Holds with a change | Mark the trap as a cold path that never returns; record a ratio target in `TECH_SPEC.md` |
| 2. Inferring the pools each function changes | Holds with a change | Say in Chapter 24 that calls through `fn` values and interfaces count every candidate; module interfaces carry the inferred sets |
| 3. A program on the Arduino Uno | Holds with a change | The small target must make all three choices of Chapter 30, and index checks must use the target's `usize` |
| 4. Closing the stack analysis | Holds with a change | Say in Chapter 26 how indirect calls and C callbacks count; frame sizes come from the C compiler |

## 1. The cost of the always-on checks

**Promise.** Chapter 30: the position and overflow checks stay on every target, "in most loops the compiler proves they are not needed and removes them, and the ones left cost one comparison each". `TECH_SPEC.md` leaves the target to this report.

**Method.** Each Grizzly program and a hand-written C version doing the same work, both compiled by Clang 18 with `-std=c11 -g -O2` (the Grizzly one through `grizzly build` with `GRIZZLY_CFLAGS=-O2`, because `grizzly build` alone compiles at `-O0` for the debugger). Outputs are compared before timing. 30 runs per version, alternating, median and interquartile range. A third version compiles the same generated C with the runtime's `grz_trap` marked `noreturn` and `cold`. The book's programs keep their functions; their printing is moved out of the loop so the run measures the work (`prototype/risk/cost/programs/`).

**Results** (`results/cost.md`; a second run, `results/cost-second-run.md`, gives every ratio within 0.02):

| Program | Checks left (bounds, overflow, div) | Ratio to C | Ratio with a cold trap | Size ratio (`.text`) |
| --- | --- | --- | --- | --- |
| hailstone (Ch. 3) | 0, 3, 2 | 1.99 | 1.50 | 2.76 |
| probe (Ch. 5) | 4, 3, 0 | 1.43 | 1.41 | 1.98 |
| ring-buffer (Ch. 7) | 2, 6, 2 | 2.42 | 1.05 | 2.85 |
| loop, index proven in range | 0, 0, 0 | 1.00 | 1.00 | 1.98 |
| loop, index read at run time | 1, 1, 1 | 1.05 | 1.04 | 2.30 |

- Where the compiler proves an index in range, the check is gone and the loop runs as fast as C. A check that stays costs about 5% in a tight loop: "one comparison each" holds.
- Most of the cost in the programs comes from the C compiler not knowing that a trap ends the program. `grz_trap` calls `exit`, but it is not marked, so every check keeps a call path in the hot loop. With the mark, ring-buffer falls from 2.42 to 1.05.
- What is left in hailstone (1.50) is the real price of overflow checks on `3 * n + 1` in 64 bits, in a loop that does almost nothing else.
- probe's gap does not move with the cold trap. It is in the line reading (`io.read_line` against `fgets`), not in the checks; this prototype did not split it further.
- Range-based elimination does not yet use `x % len` (ring-buffer's two index checks remain) or a comparison made just before an index.
- The size ratios are mostly the embedded runtime: the programs themselves are a few hundred bytes.

**Verdict: holds with a change.** The promise holds for loops, and for whole programs once the trap is marked cold.

**Proposed changes.**
1. Runtime: declare `grz_trap` `noreturn` and `cold` (Clang and GCC attributes, `_Noreturn` in C11). It is a runtime fix, with no book change. Release: v0.3.0.
2. `TECH_SPEC.md`, Performance: "With optimization on, a program of the book runs in at most 1.5 times the time of the same program written in C, and a loop whose indexes the compiler proves in range in at most 1.05 times, measured as in the risk prototype." Release: v0.3.0.
3. Range-based elimination: an index `e % a.len()` is in range, and so is an index just compared against the length. Release: v0.4.0, with the collections that index the most.

## 2. Inferring the pools each function changes

**Promise.** Chapter 24: "In the signature of each function, the compiler notes the pools it changes. You do not write that note." Chapter 26 relies on it to know which pools each task changes.

**Method.** A whole-program analysis over hand-written descriptions of programs (`prototype/risk/analyzer`, format in `contracts/case-format.md`), because pools, `fn` values and interfaces do not exist in the compiler yet. It builds the call graph and resolves an indirect call to every function the program stores in that `fn` type, or every implementation of that interface method (a closed world). It then condenses cycles with Tarjan's algorithm and propagates pool sets from callees to callers. It also checks `@pure` promises. Generated programs of 100 to 100,000 functions measure the time.

**Results** (`results/analyzer.md`).
- All 19 hand-written cases give the expected answer: direct calls, a shared callee, direct and mutual recursion, a large cycle, `fn` values (also when the value is taken in one module and called in another), interface methods, a method with no implementation, a C callback, and `@pure` kept and broken, also through a `fn` type.
- Time. In the plain reading, each indirect call gets an edge to each candidate; the graph then grows with the product of the two. Time went from 38 ms at 10,000 functions to 5.2 s at 100,000. With one node per `fn` type and per interface method, the graph grows with the program: 0.45 ms at 1,000 functions, 9 ms at 10,000, 159 ms at 100,000 with 300,000 calls. Both give the same answers (a unit test compares them).
- Precision: a call through a `fn` value changes the pools of every function the program ever stores in that type. In case 05, `dispatch` changes both `Jobs` and `Stats` even if each call reaches one handler. A program that is safe can be refused because of a candidate that never runs there.
- Separate compilation: taking a function as a value in one module changes the pool set of callers in other modules. Incremental builds (stage 5) can only skip a module if its interface records these sets and the `fn` types it stores values into.

**Verdict: holds with a change.** The inference closes and is fast enough. The book should say how indirect calls count.

**Proposed changes.**
4. Chapter 24: a call through a `fn` value or an interface method counts the pools of every function the program stores there, and `@pure` on the type is the way to say none. Release: v0.6.0, with pools.
5. Stage 5 (FEAT-030): a module's public interface records the pools each public function changes and the `fn` types the module stores values into; a change to either recompiles its dependents. Release: v0.5.0.

## 3. A program on the Arduino Uno

**Promise.** `VISION.md`: "A blink program and a serial echo for the Arduino Uno fit the chip, with a size close to the same program in C." Chapter 30 lists what a small target leaves out.

**Method.** A blink and a serial echo in plain C, and as the compiler would emit them: hand-written C that follows today's emission and runtime, with each choice of Chapter 30 switchable (`prototype/risk/avr/grizzly-form/`). Built with `avr-gcc 7.3.0 -Os` for the ATmega328P; sizes from `avr-size`. No board, as decided.

**Results** (`results/avr.md`), program memory in bytes, of 32,768:

| Version | blink | echo | Ratio to C (blink, echo) |
| --- | --- | --- | --- |
| Plain C | 196 | 260 | 1.00, 1.00 |
| Grizzly as emitted today (trap text in RAM, 64-bit index checks) | 376 | 650 | 1.92, 2.50 |
| + constants in program memory | 358 | 632 | 1.83, 2.43 |
| + traps keep only number and line | 230 | 386 | 1.17, 1.48 |
| + 16-bit `usize` | 230 | 334 | 1.17, 1.28 |

- Both programs fit with room to spare: under 2% of program memory in every version.
- Today's emission would put the trap's text in working memory (32 to 38 of 2,048 bytes); program memory brings it to zero.
- Keeping only the number and the line is the largest saving (128 to 246 bytes).
- Index checks in 64 bits cost 52 bytes in echo on an 8-bit chip; in 16 bits they cost nothing extra.
- With the three choices the difference to C is 34 bytes (blink) and 74 bytes (echo).

**Verdict: holds with a change.** Chapter 30's choices are the right ones and are all needed. The emission must not do index arithmetic in 64 bits on a small target.

**Proposed changes.**
6. Stage 8 (FEAT-040): index and range checks use the target's `usize`, and the acceptance of the Uno target is "blink and serial echo within 1.3 times the size of plain C", measured as here. Release: v0.8.0.

## 4. Closing the stack analysis

**Promise.** Chapter 26: "the compiler knows every function of the program, and in most cases can add up how much stack a task may use". When it cannot, the stack grows on demand, or error E0512 is raised where there is no operating system.

**Method.** The same analyzer: a task's stack is the deepest path of frame sizes through what it reaches. A cycle anywhere on the way, or a call whose candidates are unknown, means it cannot add it up. The answer names the reason.

**Results** (`results/analyzer.md`).
- Every task without recursion gets its exact stack, also through `fn` values and interfaces (the deepest candidate counts: case 13 gives 448 bytes because of the 400-byte candidate).
- Two tasks of one group each get their own stack, and recursion elsewhere in the program does not block a task that does not reach it.
- It cannot add up the stack in three situations, all named in the answer:
  - direct recursion;
  - mutual recursion;
  - recursion through a `fn` value (case 14: `walk` stores `visit_children`, which calls `walk`).
- A fourth reason is a `fn` type whose values can come from C (a callback registered through `import c`): its candidates are unknown.
- Frame sizes are not known before C compilation. Clang and AVR GCC both report them with `-fstack-usage` (one line per function, checked here), so the real analysis runs after the C compiler, from its reports.

**Verdict: holds with a change.** The analysis closes in the cases the chapter calls "most". The cases where it cannot are the ones the chapter already sends to a growing stack or to E0512, plus two the chapter does not name.

**Proposed changes.**
7. Chapter 26: a call through a `fn` value or an interface counts the deepest function the program stores there; recursion through such a call is recursion; a `fn` type that receives functions from C makes the stack incalculable unless its size is declared. Release: v0.7.0, with tasks.
8. Stage 7 design (FEAT-038): frame sizes come from the C compiler's `-fstack-usage` report, so the analysis runs after C compilation. Release: v0.7.0.

## Proposed changes for the author

Each approved change becomes a backlog item in the release named; none is made by this plan. The author approved all eight on 2026-12-13.

| # | Change | Where | Release | Decision |
| --- | --- | --- | --- | --- |
| 1 | `grz_trap` marked `noreturn` and `cold` | Runtime (`src/rt/grz_rt.h`) | v0.3.0 | Approved: IMP-004 |
| 2 | Ratio target for the cost of checks | `TECH_SPEC.md`, Performance | v0.3.0 | Approved: ADJ-001 |
| 3 | Range elimination through `% len` and an earlier comparison | Compiler, `bounds` | v0.4.0 | Approved: IMP-005 |
| 4 | Indirect calls count every candidate's pools; `@pure` narrows | Book, Chapter 24 | v0.6.0 | Approved: ADJ-002 |
| 5 | Module interfaces carry pool sets and stored `fn` types | Stage 5, FEAT-030 | v0.5.0 | Approved: IMP-006 |
| 6 | Index checks in the target's `usize`; Uno size acceptance | Stage 8, FEAT-040 | v0.8.0 | Approved: IMP-008 |
| 7 | Indirect calls, recursion through them, and C callbacks in the stack rule | Book, Chapter 26 | v0.7.0 | Approved: ADJ-003 |
| 8 | Frame sizes from `-fstack-usage` | Stage 7, FEAT-038 | v0.7.0 | Approved: IMP-007 |

## How to reproduce

`specs/008-risk-prototype/quickstart.md`. Measured on dev at commit 4b444a1 (v0.2.0), on the machine in `results/environment.md`.
