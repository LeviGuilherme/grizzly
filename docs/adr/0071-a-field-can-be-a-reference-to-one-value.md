---
id: 71
title: A field can be a reference to one value
status: accepted
date: '2026-12-30'
version: v0.8.0
subsystems: [compiler]
supersedes: []
superseded_by: []
amends: [35]
amended_by: []
---

# ADR-0071: A field can be a reference to one value

## Context

[ADR-0035](0035-a-reference-to-one-value-is-a-result-or-a-local-and-a-map-re.md) let `ref T` be the result of a function and the type of a local, and left a reference field for a decision of its own. The book contradicted itself: Chapter 6 refused the field, and the interrupt handler of Chapter 30, the driver that owns its serial port, is a struct with `ref Uart uart`. A task (`task.Job`) and a handler (`task.Handler`) are structs, so what they are lent has to be in a field. A slice, a `ref dyn` and what a closure captures already were.

## Decision

- **`ref T` and `const ref T` are the type of a field** (Chapter 6, rule 1). The struct holds references, as one with a slice does: it does not outlive the origin (`E0504`), it freezes or locks it while it is used (`E0501`), it has no zero value (`E0212`), and a public one is a `pub ref struct` (`E0507`). A reference to a slice (`ref u32[]`, `ref str`) is `E0103`: a slice already is a reference. An optional reference, an element of an array and a constant stay refused.
- **The value is given as to a local**: `.uart = &port` for a `ref`, `.uart = port` for a `const ref`. The field names one place for its life, and `s.uart = v` writes to that place.
- **What the field refers to is reached only through the field**, so for the rules it is as if it were in it: `borrow::place_of` goes through the reference, and a reference to `s.uart` conflicts with a call that changes `s`. What is lent from there lives where the field points, and may outlive the struct.
- **A copy of the struct lends again**: the original cannot be used while the copy will be, as with a `ref dyn` field. So two tasks never get the same `ref T` by copying a job.
- **The C** is a pointer field, and the emitter treats what it points to as a place.

## Alternatives Considered

- **Keep the rule of Chapter 6, and give the handler a `ref dyn` of an interface of the driver**: an interface and two addresses for each driver, and each access to a register behind a call through a table.
- **Make the reference inside `handle`, with `unsafe hardware.at`**: every handler would have an `unsafe` of its own, and nothing would keep `main` from using the port at the same time.
- **A copy that moves**, as a struct with a resource: a struct of references would need a second reading of `a = b`, which slices do not have.

## Consequences

The handler of Chapter 30 is written as the book shows. The same analysis exposed a defect of references that are a result: a method called on one (`same(&c).add(3)`) changed a copy (BUG-086). A program that never writes a reference field has the same C as before.
