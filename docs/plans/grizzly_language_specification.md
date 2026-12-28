---
plan_id: grizzly_language_specification
project: grizzly
title: The language specification
kind: feature
version: v0.7.0
status: completed
author: LeviGuilherme
created_at: '2026-12-28T18:50:57'
updated_at: '2026-12-28T19:08:32'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-107
spec_dir: specs/036-language-specification
milestones:
- name: The format and the tool
  done: true
  done_at: '2026-12-28'
  by: LeviGuilherme
- name: The site
  done: true
  done_at: '2026-12-28'
  by: LeviGuilherme
- name: The paragraphs of stage 7
  done: true
  done_at: '2026-12-28'
  by: LeviGuilherme
- name: Docs and close
  done: true
  done_at: '2026-12-28'
  by: LeviGuilherme
status_log:
- at: '2026-12-28T18:50:57'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-28T18:52:41'
  by: LeviGuilherme
  status: in_progress
  note: Approved by the owner on 2026-12-28
- at: '2026-12-28T19:08:14'
  by: LeviGuilherme
  note: 'Milestone ''The format and the tool'' completed: docs/tools/spec.py and its tests'
- at: '2026-12-28T19:08:15'
  by: LeviGuilherme
  note: 'Milestone ''The site'' completed: built by book.py, published with the book'
- at: '2026-12-28T19:08:16'
  by: LeviGuilherme
  note: 'Milestone ''The paragraphs of stage 7'' completed: 116 rules; two behaviours of Chapter 26 had no case and got one'
- at: '2026-12-28T19:08:31'
  by: LeviGuilherme
  note: 'Milestone ''Docs and close'' completed: ADR-0065, the page of the book, AGENTS.md, README, Appendix E and its translations'
- at: '2026-12-28T19:08:31'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
- at: '2026-12-28T19:08:32'
  by: LeviGuilherme
  status: completed
  note: 116 rules of stage 7 on the site
---

The complete detail lives in `specs/036-language-specification/`: the rules in `spec.md` and the technical plan in `plan.md`.

## Goal and decisions

The language gets a specification that is read on the site, beside the book, with one numbered paragraph for each rule. v0.7.0 has the format, the tools, the publication and the rules of stage 7; the ones of stages 1 to 6 come in v0.8.0 (FEAT-108).

- English only, ordered by subject, at `/spec/` and `/dev/spec/`. The book wins where the two differ.
- Each rule has a permanent identifier, names its chapter and the cases of the suite that prove it.
- A tool checks that no error code, trap or grammar rule is forgotten: each is in a paragraph or in the list of what is not written yet.
- From now on a stage closes only with its own paragraphs written.

## Detail

Four milestones: the format and the tool, the site, the paragraphs of stage 7, and the documents.
