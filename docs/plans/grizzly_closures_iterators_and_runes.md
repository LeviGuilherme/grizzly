---
plan_id: grizzly_closures_iterators_and_runes
project: grizzly
title: Closures, iterators and runes
version: v0.6.0
status: completed
author: LeviGuilherme
created_at: '2026-12-24T03:41:58'
updated_at: '2026-12-24T06:51:12'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-031
- FEAT-032
- FEAT-096
- BUG-045
- BUG-046
- BUG-047
- BUG-048
- BUG-050
- BUG-051
- BUG-052
- BUG-053
- BUG-054
- BUG-055
spec_dir: specs/024-closures-iterators-and-runes
milestones:
- name: Book
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Functions as values
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Closures
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Closures that are kept
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Interfaces
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Iterators
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Runes
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: hex-dump
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Docs and close
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
status_log:
- at: '2026-12-24T03:41:58'
  by: LeviGuilherme
  status: active
  note: Plan created
- at: '2026-12-24T04:11:48'
  by: LeviGuilherme
  note: 'Milestone ''Book'' completed: Approved by the owner on 2026-12-24 with the three proposals; chapters 21 and 22 written'
- at: '2026-12-24T04:11:49'
  by: LeviGuilherme
  note: Milestone 'Functions as values' completed
- at: '2026-12-24T04:11:49'
  by: LeviGuilherme
  note: Milestone 'Closures' completed
- at: '2026-12-24T04:19:29'
  by: LeviGuilherme
  note: Milestone 'Closures that are kept' completed
- at: '2026-12-24T04:41:00'
  by: LeviGuilherme
  note: Milestone 'Interfaces' completed
- at: '2026-12-24T04:55:27'
  by: LeviGuilherme
  note: 'Milestone ''Iterators'' completed: The chain costs the same as the hand-written loop with the same state; against a loop that leaves with break instead of the done flag it is about 10% slower, a weak point for the fifth plan.'
- at: '2026-12-24T05:04:12'
  by: LeviGuilherme
  note: 'Milestone ''Runes'' completed: in a first measure, a walk of 100 MB takes from 8% less to 9% more than chars() of Rust, which is the noise of the machine; the library no longer writes grz_site before a call that cannot trap'
- at: '2026-12-24T05:09:46'
  by: LeviGuilherme
  note: Milestone 'hex-dump' completed
- at: '2026-12-24T05:47:30'
  by: LeviGuilherme
  note: 'Backlog items added: BUG-045, BUG-046, BUG-047, BUG-048'
- at: '2026-12-24T06:42:10'
  by: LeviGuilherme
  note: 'Backlog items added: BUG-050, BUG-051, BUG-052, BUG-053, BUG-054, BUG-055'
- at: '2026-12-24T06:51:12'
  by: LeviGuilherme
  note: 'Milestone ''Docs and close'' completed: 908 cases with Clang and with GCC; the machine code of 9 of 12 programs of the performance suite is the one of dev, and smaller in the other 3; the defects BUG-050 to BUG-055 of v0.5.1 found and fixed on the way'
- at: '2026-12-24T06:51:12'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

# Closures, iterators and runes

The complete detail lives in `specs/024-closures-iterators-and-runes/`: the rules in `spec.md`, the technical plan in `plan.md`, the evidence in `research.md` and the work in `tasks.md`.

## Goal and decisions

The second of the five plans of stage 6 (v0.6.0): functions as values, closures that borrow or carry what they capture, interfaces with parameters and methods with a body, the iterators of Chapter 22, a type for a letter of a text, and the reading by blocks and formats that complete `hex-dump`. It asks for no memory and gives no new error code.

Proposed, for the owner to confirm with the approval: a `Closure<F, N>` is moved and what it carries is only read; `{b:c}` writes `�` for a byte from 128 up; letters are `'ã'`, `rune.from(n)` and `t.push(r)`.

## Detail

Nine milestones, in the order of the dependencies: the book first, then functions, closures, closures that are kept, interfaces, iterators, runes, `hex-dump`, and the documents. The cost of a chain of iterators is measured in its own milestone, not at the end.

## Backlog items

### BUG-045: grizzly panics on a Text with no room, as Text<0>
- **Severity**: low
- **Found**: 2026-12-24, v0.5.1, compiler fuzzer, stage 6 plan 2
- **Description**: A collection of the library whose instance is refused (u8[0] is E0201) is used as a sequence by the check that follows, which panics. The error also named a line of the library instead of the line that writes the type.

### BUG-046: A Text literal takes memory for its whole capacity while compiling
- **Severity**: low
- **Found**: 2026-12-24, v0.5.1, compiler fuzzer, stage 6 plan 2
- **Description**: Text<N> t = "..." made one node per byte of N, so a large N ended the compiler for lack of memory and a common one wrote N assignments of zero in the C.

### BUG-047: grizzly panics when {} receives a call that gives no value
- **Severity**: medium
- **Found**: 2026-12-24, v0.5.1, compiler fuzzer, stage 6 plan 2
- **Description**: io.println("{}", f()) with a void f was accepted by the checks and panicked in the emission; it is E0201, as for the other uses of a void value.

### BUG-048: A template that uses itself twice with new types never ends
- **Severity**: low
- **Found**: 2026-12-24, v0.5.1, compiler fuzzer, stage 6 plan 2
- **Description**: The limit of 64 levels of E0707 is reached only after 2^64 instances when each level asks for two. Seen with two closures in a recursive template.

### BUG-050: A value changes or moves while the same line still uses a reference to it
- **Severity**: critical
- **Found**: 2026-12-24, v0.5.1, while testing the closures of v0.6.0
- **Description**: The checker looked at the references used on later lines only. A value moved to another owner while a reference to it was in use, and a change made by a later part of the same expression ('{}, {}' with v[0..1] and grow(&v), or xs[f(&xs)]), were accepted, and the program read freed memory. Every part of an expression now waits for the next ones with its references held (E0501).

### BUG-051: A reference to a value with no name reads memory that was released, or the value is never released
- **Severity**: critical
- **Found**: 2026-12-24, v0.5.1, while testing the closures of v0.6.0
- **Description**: A slice or a reference taken from the result of a call, as mk()[0..2] or word().runes(), pointed to a copy that ended before it, or to a resource nobody released. The value is now kept until the end of its block and released there, and a reference that would live longer is E0504. A switch over a call or over a moved variable also lost where its parts come from.

### BUG-052: The new value of a variable refers to the value it replaces
- **Severity**: high
- **Found**: 2026-12-24, v0.5.1, while testing the closures of v0.6.0
- **Description**: w = { .l = {}, .s = w.l[0..1] } was accepted and left w.s pointing to the old field. It is E0509 now.

### BUG-053: The order in which the parts of an expression are computed depends on the C compiler
- **Severity**: high
- **Found**: 2026-12-24, v0.5.1, while testing the closures of v0.6.0
- **Description**: Chapter 4 promises left to right. A plain variable was read after the calls that come later in the same line, so f(x, change(&x)) could give the new x. Every part is now stored before the next one is computed.

### BUG-054: Formatting a text into itself reads memory that was released
- **Severity**: high
- **Found**: 2026-12-24, v0.5.1, while testing the closures of v0.6.0
- **Description**: t.format('{} {}', t[0..1], n) on a text with an allocator read the old block after the text grew. The old block now stays until everything is written, and the text's end is read after the values are computed.

### BUG-055: A cut at the end of a text stops the program with the utf8 trap
- **Severity**: medium
- **Found**: 2026-12-24, v0.5.1, while testing the closures of v0.6.0
- **Description**: The check looked at the byte after the last one of the text, which the text never wrote, so t[0..t.len()] of a text with an allocator could stop with 'trap: utf8' depending on what was in memory.
