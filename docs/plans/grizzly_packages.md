---
plan_id: grizzly_packages
project: grizzly
title: Packages
kind: feature
version: v0.5.0
status: completed
author: LeviGuilherme
created_at: '2026-12-20T03:22:15'
updated_at: '2026-12-20T06:09:04'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-024
- FEAT-025
- FEAT-030
- IMP-006
spec_dir: specs/019-packages
milestones:
- name: Project file and src
  done: true
  done_at: '2026-12-20'
  by: LeviGuilherme
- name: Folder dependencies
  done: true
  done_at: '2026-12-20'
  by: LeviGuilherme
- name: Git dependencies and the lock
  done: true
  done_at: '2026-12-20'
  by: LeviGuilherme
- name: Incremental and parallel builds
  done: true
  done_at: '2026-12-20'
  by: LeviGuilherme
- name: Docs and installers
  done: true
  done_at: '2026-12-20'
  by: LeviGuilherme
status_log:
- at: '2026-12-20T03:22:15'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-20T03:26:38'
  by: LeviGuilherme
  status: active
  note: Plan updated
- at: '2026-12-20T04:15:12'
  by: LeviGuilherme
  status: in_progress
  note: Approved by the owner on 2026-12-20 with the five proposed answers of the clarifications (Git through the installed git, caret versions with one version per package, lock with source, version, commit and SHA-256, the fields of this release with later ones refused, IMP-006 moved to v0.6.0); gate 3 reports installer/toolchain/llvm.env as before (accepted); implementation started.
- at: '2026-12-20T06:08:53'
  by: LeviGuilherme
  status: completed
  note: Merged into dev in PR 112
- at: '2026-12-20T06:09:03'
  by: LeviGuilherme
  note: 'Milestone ''Project file and src'' completed: Merged into dev in PR 112'
- at: '2026-12-20T06:09:03'
  by: LeviGuilherme
  note: 'Milestone ''Folder dependencies'' completed: Merged into dev in PR 112'
- at: '2026-12-20T06:09:04'
  by: LeviGuilherme
  note: 'Milestone ''Git dependencies and the lock'' completed: Merged into dev in PR 112'
- at: '2026-12-20T06:09:04'
  by: LeviGuilherme
  note: 'Milestone ''Incremental and parallel builds'' completed: Merged into dev in PR 112'
- at: '2026-12-20T06:09:04'
  by: LeviGuilherme
  note: 'Milestone ''Docs and installers'' completed: Merged into dev in PR 112'
---

# Packages

## Goal and decisions

The second of the four plans of stage 5 of the roadmap (`specs/roteiro.md`), release v0.5.0, in the order the owner chose on 2026-12-20. A folder with `grizzly.toml` becomes a package, as Chapters 14 and 34 of the book describe: code in `src/`, output in `build/`, dependencies from a folder or a Git repository with a version, locked in `grizzly.lock` with content hashes, copied by `grizzly vendor` (FEAT-024, FEAT-025), and builds that check and compile again only the modules a change reaches, in parallel (FEAT-030). The stage's program, Chapter 13's `probe` as a package with Chapter 14's `ansi`, runs as the book shows. The book changes first (ADR-0004).

Decisions (research R1 to R8): a TOML subset in the crate; Git through the installed `git`, never HTTPS in the compiler (ADR-0002); caret versions with one version per package; a SHA-256 per dependency in the lock, written in the crate; per-module interface summaries with room for the pools and `fn` types of stage 6, so IMP-006 moves to v0.6.0; new codes `E0306` to `E0309`. Two new ADRs: 0031 (packages) and 0032 (incremental builds).

## Detail

Specification, plan, research, data model, contracts and tasks: `specs/019-packages/`.
