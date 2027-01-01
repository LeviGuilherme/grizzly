---
plan_id: grizzly_the_editor_writes_structures_with_tab
project: grizzly
title: The editor writes the structure of a statement with Tab
version: v0.8.0
status: completed
author: LeviGuilherme
created_at: '2027-01-01T02:25:44'
updated_at: '2027-01-01T02:37:54'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-128
milestones:
- name: A
  done: true
  done_at: '2027-01-01'
  by: LeviGuilherme
- name: B
  done: true
  done_at: '2027-01-01'
  by: LeviGuilherme
status_log:
- at: '2027-01-01T02:25:44'
  by: LeviGuilherme
  status: planned
  note: Plan created
- at: '2027-01-01T02:25:48'
  by: LeviGuilherme
  note: 'Backlog items added: IMP-128'
- at: '2027-01-01T02:37:54'
  by: LeviGuilherme
  note: Milestone 'A' completed
- at: '2027-01-01T02:37:54'
  by: LeviGuilherme
  note: Milestone 'B' completed
- at: '2027-01-01T02:37:54'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

# The editor writes the structure of a statement with Tab

Stage 8 (v0.8.0). Backlog: IMP-128 (IMP-127 is taken by an open pull request). No change to the language, the rules of the book, the checks or the generated code.

## Goal

Typing `if` and pressing Tab writes the whole structure, with the cursor in the condition; Tab again goes to the body. The same for the other structures of the language.

Today `grizzly lsp` offers `if`, `while`, `for` and the other keywords as plain words (`src/complete.rs`, `KEYWORDS`): Tab completes the word and nothing else. The extension has no snippets.

## Decisions

1. **The language server gives the structures**, as completion items with `insertTextFormat` 2 (snippet), and not a snippets file of the VS Code extension. The server knows where the cursor is, so `struct` is not offered inside a function nor `while` inside a `struct`, and every editor with a language client gets them. The alternative, a `snippets` contribution in `package.json`, works only in VS Code and offers everything everywhere.
2. **The structure takes the place of the plain word** where it can start, so `if` and Tab has one answer. Everywhere else the plain word stays as it is today.
3. **Only the word is completed when there is already something after the cursor on the line** (`whil| (x) {`), so that fixing a word does not write a second structure.
4. **A client that does not say it supports snippets** (`completionItem.snippetSupport`) gets the plain words, as today.

## Structures

`‹ ›` is a place Tab stops at, in order; the last stop is the body.

| Where | Word | What is written |
| --- | --- | --- |
| In a function | `if` | `if (‹condition›) { }` |
| | `else`, after the `}` of an `if` | `else { }` |
| | `while` | `while (‹condition›) { }` |
| | `for` | `for (‹i› in ‹0..n›) { }` |
| | `switch` | `switch (‹value›) { }` |
| | `select` | `select { case ‹operation› { } }` |
| In a `switch` | `case`, `default` | `case ‹pattern›: ‹ ›`, `default: ‹ ›` |
| In a `select` | `case`, `default` | `case ‹operation› { }`, `default { }` |
| In a file | `struct`, `enum`, `interface` | `struct ‹Name› { }` and the same for the others |
| | `extend` | `extend ‹Type› : ‹Interface› { }` |
| | `type` | `type ‹Name› = ‹u32› in ‹0..10›;` |
| | `main` | `void main() { }`, when the file has none |
| | `test` | `@test` and `void ‹name›() { }` |

Each opens in lines, in the style of `grizzly fmt`, with the indentation of the line it is written on.

**Every variant of an enum** (added by the owner on 2027-01-01, after the approval): at a `case` of a `switch` over an enum, the first item of the list writes a `case` for each variant that no other `case` handles, with the names of its data, and Tab goes from one body to the next. The `switch` itself opens empty, so that its first `case` is this one.

**Enter** (added by the owner on 2027-01-01, after the approval): the cursor goes to the column where `grizzly fmt` has the new line. The rules of VS Code see one line at a time and miss the lines inside a call or a condition and the ones after them, so the server answers `textDocument/onTypeFormatting` from the brackets open in the file. The style gives no step to what comes after `case X:` on a line of its own, and neither does Enter.

## Design

- `src/complete.rs`: `Item` gains an optional snippet; a table of structures; a function that says, from the tokens before the cursor, what can start there (a statement, a `case`, an item of a file, or nothing), as `is_new_name` and `struct_around` already do.
- `src/lsp.rs`: reads `snippetSupport` in `initialize`; `completion` writes `insertText` and `insertTextFormat`. The list of names, its order and hover do not change.
- `editors/vscode/package.json`: the suggestions taken from the words of the file are off for `.grz` files. Where a name is being declared, as the one of a `for`, the server offers nothing, and a word of the file would take the Tab.
- No third-party dependency and no `unsafe`.

## Tests

- `tests/lsp.rs`: each structure in its place; absent in the others (after `.`, in a value, in a type, in a text, in a comment); only the word when the line goes on; plain words for a client without snippets.
- Each structure, with its stops filled, goes through the parser and `grizzly fmt` leaves it unchanged, so a change to the syntax breaks the test.
- `tests/fmt_corpus.rs`: every line of every program of the repository is where Enter would put the cursor, with the rest of the file written and not written yet.
- `editors/test/lsp.mjs`: the structure of `if` through the extension's client library.
- In the real VS Code editor (code-server) with the built `.vsix`: `if`, Tab, condition, Tab, body; and the same for `for`. Added to MT-EDIT-002.

## Documentation

`docs/architecture/tools.md`, the README of the extension, and one sentence in Chapter 2 of the book, where it says what the editor does, with its translations.

## Release, security, rollback

Goes out with v0.8.0: the structures come from the `grizzly` command, so the compiler is what has to be updated. No data, secret or format changes; rollback is reverting the pull request.

## Order

Gate 3 puts open bugs first, and BUG-088 (medium) is open on `dev`; its fix is in pull request 223, not merged yet. That pull request also touches `src/complete.rs`, in other lines.

## Milestones

- A: the structures in the server, with the tests.
- B: the check in VS Code, and the documentation.

## Backlog items

### IMP-128: The editor writes the structure of a statement with Tab
- **Priority**: medium
- **Found**: 2027-01-01, owner's request, 2027-01-01
- **Description**: Asked by the owner on 2027-01-01: after Tab, if, while, for and the other structures of the language come with their basic syntax. The language server offered them as plain words. It gives each one as a completion with its structure, only where it can start: statements in a function, case and default in a switch or a select, and the declarations of a file.
