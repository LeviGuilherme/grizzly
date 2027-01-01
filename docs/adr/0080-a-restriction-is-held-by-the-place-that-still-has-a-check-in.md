---
id: 80
title: A restriction is held by the place that still has a check in the C
status: accepted
date: '2027-01-01'
version: v0.8.0
subsystems: [compiler, language]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0080: A restriction is held by the place that still has a check in the C

## Context

Chapter 30 promises that a package forbids to itself recursion, allocators, `float`, `panic` and traps, and firmware and real-time code ask for it function by function. "No trap is possible" has to mean what the program does, and the proofs of the compiler (`bounds`, `fields`) get better at each version.

## Decision

- **`forbid` in `[package]` and `@no_traps` on a function** are two ways to ask the same question. What is found is one code, `E0905`.
- **A possible trap is a place whose check is still in the generated C**, as in the list of `check --traps`, followed through the calls, those to the library and to dependencies included. The rule and the program cannot disagree, since they read the same text.
- **A contract is known inside its function, and a call not proved to meet it is a place of the caller.** That is how a function says what it needs to have no trap.
- **What the compiler cannot follow counts as a trap**: a call through a `fn` or a `dyn`. An interface may ask for `@no_traps`, and then every implementation is held and the call is accepted.
- **The end of the stack is not one of the traps**: `recursion` forbidden is what makes the stack a number known before the program runs.
- **The other four are read from the typed tree**, in the code of the package only, for every target and instance, and not in its tests.
- **Nothing in the program changes** with a restriction: it refuses or it accepts.

## Alternatives Considered

- **A proof of its own for the rule**: two answers to one question, and one of them wrong some day.
- **To refuse every call of the library**: no program could use a slice. The library is read as any code.
- **To take the checks out in a function that promises no trap**: a check that stays is a place that was not proved, and taking it out is how C has undefined behaviour.

## Consequences

A better proof accepts more programs, and a worse one would refuse programs that were accepted, so a proof that leaves is a change of the language. `bounds` learned the walk of a slice by blocks and the sum that a contract limits, which took out checks of programs that ask for nothing. The check needs the C of the program, which `grizzly check` writes only when a package or a function asks for the rule.
