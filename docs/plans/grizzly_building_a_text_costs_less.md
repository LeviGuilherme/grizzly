---
plan_id: grizzly_building_a_text_costs_less
project: grizzly
title: Building a text costs less
kind: feature
version: v0.7.0
status: planned
author: LeviGuilherme
created_at: '2026-12-28T01:14:20'
updated_at: '2026-12-28T01:14:25'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-094
milestones:
- name: Short copies and append in the caller
  done: true
  done_at: '2026-12-28'
  by: LeviGuilherme
status_log:
- at: '2026-12-28T01:14:20'
  by: LeviGuilherme
  status: planned
  note: Plan created
- at: '2026-12-28T01:14:25'
  by: LeviGuilherme
  note: Milestone 'Short copies and append in the caller' completed
---

# Plan: building a text costs less (IMP-094)

Approved by the owner on 2026-12-27. Backlog: IMP-094. Target: v0.7.0, one pull request on the short path. The language and the book do not change.

## Why

text_build is the one program where Grizzly is behind both Rust and Blood. On today's `dev` each item costs 248 instructions, and 74 of them are calls to the C library to copy 5 or 6 bytes and to zero 16.

## What changes

1. **Short copies in place.** The copy of the library (`mem.copy`) and the printing into a text copy up to 16 bytes with two reads and two writes, which may share bytes, instead of calling the C library; longer copies call it as today. It is what the runtime already does to compare short texts.
2. **A short formatted text is written whole.** `format` into a text with a capacity of up to 64 bytes fills a buffer that starts as zeros and copies it once, with a size the C compiler knows, where today it zeroes the text and then copies a length only the run knows.
3. **`append` of a text with an allocator is placed in its caller**, with the mark of ADR-0061. Measured alone it gained nothing, because the call to the C library hid it; after 1 it does.

## Measured (locally, Linux x86_64, Clang, the best of 20 runs, interleaved)

| Program | dev | With the three changes | Executable |
| --- | --- | --- | --- |
| text_build | 207 ms | 155 ms | 17 784 to 17 728 bytes |

Instructions for each item: 248 before, about 150 after. The acceptance suite passes and every program of the performance suite prints the same output. The whole suite is running on a hosted runner, on the branch and on `dev`, beside Blood and Rust; its table goes in the pull request.

## Where this leaves text_build

On a hosted runner text_build took Grizzly 0.193 s, Rust 0.189 s and Blood 0.105 s. A quarter less puts Grizzly ahead of Rust and still behind Blood. What is left against Blood is writing the digits straight into the line, with no small text in between (IMP-095), which is a change to the library that starts in the book and comes as a plan of its own.

## Tests and records

- A `pass/` case that copies and appends texts of every length from 0 to 40 bytes, overlapping copies included, and formats into short and long texts.
- The runtime and compiler pages; IMP-094 closed.

## Risks

- A wrong short copy would corrupt texts silently: the case above walks every length around the limits (0, 1, 2, 3, 4, 7, 8, 15, 16, 17), and the sanitizers run it in CI.
