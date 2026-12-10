---
plan_id: installer
project: grizzly
title: Installer for Linux, macOS and Windows
kind: feature
version: v0.1.0
status: completed
author: LeviGuilherme
created_at: '2026-12-10T20:20:31'
updated_at: '2026-12-10T20:31:27'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-051
spec_dir: specs/003-installer
milestones:
- name: Linux and macOS
  done: true
  done_at: '2026-12-10'
  by: LeviGuilherme
- name: Windows
  done: true
  done_at: '2026-12-10'
  by: LeviGuilherme
- name: Release and documentation
  done: true
  done_at: '2026-12-10'
  by: LeviGuilherme
status_log:
- at: '2026-12-10T20:20:31'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-10T20:22:51'
  by: LeviGuilherme
  status: active
  note: Plan updated
- at: '2026-12-10T20:30:54'
  by: LeviGuilherme
  note: Milestone 'Linux and macOS' completed
- at: '2026-12-10T20:30:55'
  by: LeviGuilherme
  note: Milestone 'Windows' completed
- at: '2026-12-10T20:31:27'
  by: LeviGuilherme
  note: Milestone 'Release and documentation' completed
- at: '2026-12-10T20:31:27'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

## Goal and decisions

Make Grizzly installable without Rust (FEAT-051): a graphical `setup.exe` on Windows, built with Inno Setup by the release workflow, and a one-line `install.sh` on Linux and macOS that checks the archive against `SHA256SUMS`. The owner chose the graphical installer on Windows on 2026-12-10 (spec Clarifications Q1); the other points (Q2 to Q7) are confirmed at approval. Decision recorded in ADR 0008. Depends on PR 11 (release workflow) for the release step.

## Detail

Specification, plan and tasks: `specs/003-installer/`.
