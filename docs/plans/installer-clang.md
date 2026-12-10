---
plan_id: installer-clang
project: grizzly
title: Installers bring the Clang C compiler
kind: feature
version: v0.1.0
status: active
author: LeviGuilherme
created_at: '2026-12-10T21:31:01'
updated_at: '2026-12-10T21:31:07'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-055
spec_dir: specs/004-installer-clang
milestones:
- name: Compiler
  done: false
- name: Windows
  done: false
- name: macOS and Linux
  done: false
- name: Documentation
  done: false
status_log:
- at: '2026-12-10T21:31:01'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-10T21:31:07'
  by: LeviGuilherme
  status: active
  note: Plan updated
---

## Goal and decisions

Make the installers bring a C compiler (FEAT-055): the Windows `setup.exe` downloads a pinned LLVM-MinGW (Clang) during installation when no compiler is found, checked by SHA-256, and the compiler driver uses it; `install.sh` offers the system's Clang on macOS and Linux after asking. The owner chose the download during installation over embedding it or a `grizzly toolchain` command on 2026-12-10 (spec Clarifications Q1); Q2 to Q8 are confirmed at approval. Decision recorded in ADR 0009. Depends on PR 14.

## Detail

Specification, plan and tasks: `specs/004-installer-clang/`.
