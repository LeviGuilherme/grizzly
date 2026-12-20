---
id: 34
title: The language server is the compiler, and the debuggers show Grizzly through Python formatters
status: accepted
date: '2026-12-20'
version: v0.5.0
subsystems: [compiler, editors, runtime]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0034: The language server is the compiler, and the debuggers show Grizzly through Python formatters

## Context

Chapter 2 promises that the editor and the build never disagree, and Chapter 34 that the debugger shows Grizzly values, not C. Before stage 5 the editor had only the TextMate colors, and GDB and LLDB showed the generated C: `grz_sl_u8` structs with a pointer and a length, enums as integers, temporaries named `grz_t3`. The front end checks an 11-module package in 3 ms (ADR-0032), and both debuggers already read the C's names and lines from the debug information.

## Decision

- **The language server is the compiler**: `grizzly lsp` (`src/lsp.rs`) speaks LSP over standard input and output with `Content-Length` framing and the JSON of ADR-0033. It keeps the open texts, and 150 ms after the last change checks the package with those texts in place of the files. It answers from the last check that parsed and an index of names (`src/names.rs`: every declaration and every use with its span), recorded while the checker runs: diagnostics, definition, hover (the signature and the `///` comment), completion (members after `.`, the items of a module, the locals in scope), rename, code actions from the edits of ADR-0033 and formatting from `fmt`. Positions are converted between UTF-16 and characters per line.
- The VS Code extension starts `grizzly lsp` through `vscode-languageclient` (setting `grizzly.path`, else the `PATH`) and keeps the TextMate colors when the server cannot start.
- **The debuggers show Grizzly**: `src/rt/debug/grizzly_gdb.py` and `grizzly_lldb.py`, installed in `share/grizzly/debug/`, format values by the C names the emitter already gives: slices (`str` and printable byte slices as text), arrays, `T?`, `T!E`, enums by their variant, `u8` and `i8` as numbers (they gained the names `grz_u8` and `grz_i8`). The development build (`-DGRZ_DEBUG`) keeps a string `grz_dbg_<enum>` with each enum's variants for the scripts and, on ELF, embeds the GDB script in `.debug_gdb_scripts`. A GDB frame filter hides the `grz_t*` temporaries. LLDB loads its script by `command script import`, which the VS Code extension adds to the CodeLLDB and C/C++ debug configurations. The release build does not change.

## Alternatives Considered

- **A separate server program**: two front ends that drift apart, which is what Chapter 2 rules out.
- **Incremental parsing per keystroke**: not needed while a whole check takes milliseconds; checking per module is IMP-057.
- **DWARF written by the compiler**: possible only with the LLVM path (v1.4.0); the C compiler's debug information already maps lines.
- **Shorter names for temporaries**: they would still be visible in the debugger.

## Consequences

A rule added to the checker reaches the editor with no other change. A check of a very large package per change may become slow; the 150 ms pause and IMP-057 answer that. The formatters depend on the C names of the emitter, so a change to those names changes the scripts: `tests/debugger.rs` runs GDB and LLDB on a program and checks the values they print, `tests/lsp.rs` drives the server with an editor's messages, and `editors/test/lsp.mjs` drives it with the extension's client library.
