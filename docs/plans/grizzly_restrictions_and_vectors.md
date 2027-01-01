---
plan_id: grizzly_restrictions_and_vectors
project: grizzly
title: Restrictions and vectors
version: v0.8.0
status: active
author: LeviGuilherme
created_at: '2026-12-31T23:48:07'
updated_at: '2026-12-31T23:52:57'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-044
- FEAT-090
- FEAT-085
- FEAT-086
- IMP-051
- IMP-104
- BUG-088
spec_dir: specs/041-restrictions-and-vectors
milestones:
- name: Book
  done: false
- name: Small forms
  done: false
- name: Restrictions
  done: false
- name: Vectors
  done: false
- name: Quantized data
  done: false
- name: Network
  done: false
- name: Docs and close
  done: false
status_log:
- at: '2026-12-31T23:48:07'
  by: LeviGuilherme
  status: planned
  note: Plan created
- at: '2026-12-31T23:52:57'
  by: LeviGuilherme
  status: active
  note: Approved by the owner
---

The complete detail lives in `specs/041-restrictions-and-vectors/`: the rules in `spec.md`, the technical plan in `plan.md`, the evidence in `research.md` and the work in `tasks.md`.

## Goal and decisions

The fifth of the six plans of stage 8 (v0.8.0): a package or a function promises what it does not do and the compiler holds it to that, the library gains vectors and types for quantized data, and a small neural network runs on the ESP32-S3.

Confirmed by the owner with the approval: the restriction of traps looks inside the functions that are called; the 16-bit floats are types of the library and not of the language; small integers are the types with a range that exist, kept in packed arrays; `--cpu` compiles for a newer processor; and the same arithmetic of `f32` gives the same digits on every processor.

## Detail

Seven milestones: the book, small forms, restrictions, vectors, quantized data, the network, and the documents.
