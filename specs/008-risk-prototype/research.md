# Research: Risk prototype

## R1. How to compare a Grizzly program with C fairly

- **Decision**: build the Grizzly program with `grizzly build` and `GRIZZLY_CFLAGS=-O2` (which replaces the driver's `-O0`) and the hand-written C with `clang -std=c11 -g -O2`, on the same machine; also compile the generated C with the trap function marked `noreturn` and `cold`, to see how much of the cost is the C compiler not knowing that a trap ends the program; check that both print the same output for the same input; then run each at least 30 times, alternating, and report the median, the spread (interquartile range) and the ratio Grizzly / C. Program size is the `.text` section of the executable, read with `size`.
- **Rationale**: `grizzly build` compiles with `-O0` so the debugger can step through the source (`src/driver.rs`); timing that would measure the missing optimizer, not the checks. Alternating runs spreads machine noise evenly over both versions.
- **Alternatives considered**: timing `grizzly build` output (measures `-O0`, rejected); a statistics harness such as hyperfine (a new tool for one study, rejected; the script does the same with the standard library).

## R2. Which programs and loops

- **Decision**: `hailstone` (stage 1), `probe` and `ring-buffer` (stage 2), keeping the book's functions with their printing moved out of the loop (otherwise the run measures the terminal), given enough input to run for at least 100 ms; plus two loops written for this study: a sum over an array indexed by the loop variable (the compiler can prove it in range) and a sum indexed through a value read at run time (it cannot).
- **Rationale**: the roadmap asks for "programs of stages 1 and 2"; the two loops isolate what range-based elimination removes and what a remaining check costs.
- **Alternatives considered**: synthetic benchmarks only (do not answer the roadmap's question, rejected).

## R3. Counting checks

- **Decision**: count the calls to the runtime's trap paths for bounds, overflow, conversion and division in the generated C of each program, before and after the range-based elimination already in the compiler, by reading `emit-c` output; report counts per kind.
- **Rationale**: it needs no compiler change (FR-010) and shows what the elimination reaches today.
- **Alternatives considered**: instrumenting the compiler (changes `src/`, rejected).

## R4. How the analyzer sees a program

- **Decision**: a line-based description per case (`contracts/case-format.md`): functions with their frame size and the pools they change directly, direct calls, values of `fn` types and which functions they may hold, interface methods and their implementations, tasks with their entry function, and the expected answer.
- **Rationale**: pools, `fn` values, interfaces and tasks arrive in stages 4 to 7, so there is no source to parse; the question is whether the analysis closes, not whether a parser works.
- **Alternatives considered**: extending the compiler's parser (changes `src/`, rejected); writing the analyzer over C (loses the language's types, rejected).

## R5. The analysis

- **Decision**: build the call graph; resolve a call through an `fn` type to every function of that type whose value is taken anywhere in the program, and an interface call to every implementation in the program (whole-program, closed world); condense cycles with Tarjan's algorithm; the pools a function changes are the union over everything it reaches; a task's stack is the longest path of frame sizes in the condensed graph, and any cycle on the way makes it "cannot be calculated", naming the cycle. A function marked `@pure` that reaches a pool change is reported as a broken promise.
- **Rationale**: it is the reading of Chapters 24 and 26 that needs no annotation; linear in the size of the graph, so the scaling test is meaningful.
- **Alternatives considered**: per-function annotations written by the programmer (contradicts Chapter 24, kept only as the fallback the report may propose).

## R6. Arduino Uno size

- **Decision**: build with `avr-gcc -mmcu=atmega328p -Os` and read program memory (`.text` + `.data`) and working memory (`.data` + `.bss`) with `avr-size`. The "Grizzly form" is hand-written C that follows today's emission and runtime with the small-target choices of Chapter 30: a trap keeps only a number and a line, constants live in program memory, `usize` is 16 bits. Each choice is measured on and off to show what it saves.
- **Rationale**: the owner decided that building and reading the sizes is enough (Clarifications); `-Os` is the usual choice for this chip.
- **Alternatives considered**: running on a board (not needed, per the owner); the Arduino IDE core (adds its own startup code to both versions, hides the difference, rejected for the main table; its size may be noted for reference).

## R7. Where the report and the code live

- **Decision**: the report in `specs/008-risk-prototype/report.md`; the code in `prototype/risk/`, removed by a later pull request once the author has decided.
- **Rationale**: owner's decision (Clarifications); the spec folder outlives the prototype.
