---
id: 70
title: A side that is not kept is not in the program, and a template that looks at its type is written out for each use
status: accepted
date: '2026-12-30'
version: v0.8.0
subsystems: [compiler, editors]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0070: A side that is not kept is not in the program, and a template that looks at its type is written out for each use

## Context

One package may serve several targets, and Grizzly has no preprocessor. Chapter 31 leaves code out with the same `if` as always, when its condition is known while compiling, and Chapter 32 adds the constants, the options of the package and, inside a template, the type. The same chapter lets a template go through the fields and the variants of its type.

Two things had to be decided: how much of a side left out is checked, and who answers for an error that exists only for some types.

## Decision

- **A condition is known** when it is made of constants, of calls that may run while compiling ([ADR-0069](0069-a-constant-is-computed-by-walking-the-typed-tree-and-the-c.md)), of `std.target`, `std.build` and `options`, and of what a type is. An `if` keeps one side and a `switch` one case. Variables of the function never count, even when their value is plain, so that a change in one line does not make the errors of another appear.
- **A side left out is parsed, and its names are looked up**: names of items, of variables and of what a module has must exist in some target. Fields, methods and types wait for the compilation that keeps the side, and `grizzly check --all-targets` and `--all-options` do all of them. Nothing of the side reaches the C.
- **A template that asks its type is checked in each copy.** In the template, a side whose condition depends on a parameter has only its names checked, and the body of a `for` over `T.fields` or `T.variants` too. In a copy, the side kept is checked with the types, and the `for` is written out once for each field, as separate blocks: `field.name` is a text, `value.get(field)` is the field in place, and `continue` and `break` leave the block. The C is the one of the same lines written by hand, which `tests/by_hand.rs` holds.
- **An error of a copy is told where the template is used**, as `E0702`, with the field and its type, and the line of the template in a note. A name that does not exist is still an error of the template.
- **A program only looks.** It cannot add a field, an item or a declaration, and it sees the fields that the module of the template sees: private fields stay private.
- **The editor sees every side**: a side left out, and the body of a `for` in the template, are checked once more for the names alone, with no error, so that hover, completion and rename work in them.

## Alternatives Considered

- **Leave a side out before its names are read**, as attributes of conditional compilation do in Rust: a mistake in a name stays hidden until someone compiles for that target.
- **Check every side in full**: the driver of a chip names registers and modules that a computer does not have, and a template would refuse the sides made for other types.
- **A value for each field while the program runs** (`Field` as a struct, a table of fields in the program): the size of the tables, a test of the type in each turn, and no way to give the field with its type.
- **Attributes of the program that generate code**, as the derive of other languages: a second language inside the first, whose errors are in code nobody wrote.

## Consequences

A template that goes through fields makes one piece of C for each field and each type, so a large struct makes a large function, as the same lines by hand would. An error that depends on the type appears only when someone uses the template with that type; the tests of a library should use each kind. A new constant of a type (`T.name`, `T.kind`, `T.size`, `T.align`) needs its place in `src/check/of_types.rs`, in the evaluator when it is computed late, and in the editor.
