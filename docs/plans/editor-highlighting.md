---
plan_id: editor-highlighting
project: grizzly
title: Syntax highlighting in editors and in the book
kind: feature
version: v0.2.0
status: draft
author: LeviGuilherme
created_at: '2026-12-10T23:15:35'
updated_at: '2026-12-10T23:15:35'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-056
spec_dir: specs/005-editor-highlighting
milestones:
- name: Tests first
  done: false
- name: Implementation
  done: false
- name: Polish
  done: false
status_log:
- at: '2026-12-10T23:15:35'
  by: LeviGuilherme
  status: draft
  note: Plan created
---

# Syntax highlighting in editors and in the book

## Goal and decisions

Color Grizzly code in editors and in the book (FEAT-056, release v0.2.0): one TextMate grammar for VS Code and other TextMate editors, a VS Code extension attached to every release, and a highlight.js definition for the book, whose Grizzly blocks are fenced as `grizzly` instead of `c`. Decisions: spec Clarifications Q1 to Q6, proposed to the owner on 2026-12-10. No ADR.

## Detail

Specification, plan and tasks: `specs/005-editor-highlighting/`.
