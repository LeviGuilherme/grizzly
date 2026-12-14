---
id: 18
title: 'Two code generation paths: C stays and LLVM IR as text is added'
status: accepted
date: '2026-12-14'
version: v0.3.0
subsystems: [compiler, distribution]
supersedes: []
superseded_by: []
amends: [3, 7]
amended_by: []
---

# ADR-0018: Two code generation paths: C stays and LLVM IR as text is added

## Context

[ADR-0003](0003-emit-c11-and-rely-on-an-existing-c-compiler.md) made the compiler emit C11 and rely on an existing C compiler, and refused an LLVM back end as a heavy dependency and a native code generator for its few targets. [ADR-0007](0007-clang-as-the-reference-c-compiler-gcc-still-supported.md) made Clang the reference. The performance study (`bench/results/v0.3.0-study.md`) shows what C cannot carry: the compiler proves that references do not overlap, that an index is in range and that an addition cannot overflow, and C can express only the first of these, on parameters, with `restrict`. FEAT-059 kept two ideas for later: LLVM IR as text, and a native backend for development builds.

The performance goal of [ADR-0017](0017-performance-equal-to-c-and-rust-and-tasks-equal-to-go-are-pr.md) needs the optimizer to know what the compiler proved. The owner discussed four ways to get there on 2026-12-13 and chose one.

## Decision

- **The C11 output stays for good.** It is the path for GCC, the microcontrollers, certified C compilers, `import c`, the readable output of `emit-c`, and the bootstrap of the compiler written in Grizzly. ADR-0003 is not replaced.
- **A second path emits LLVM IR as text and hands it to Clang.** Text needs no library and no `unsafe`, so the rule of no third-party dependencies holds. Clang's optimizer, targets and debugger support are kept, and the compiler can state what C cannot: no aliasing on every reference and owned value, proven ranges, arithmetic proven not to overflow, purity, and debug information in Grizzly terms.
- **One pinned version of Clang.** LLVM IR as text changes between versions, so the path works with the one version named in the compiler. The installers download that version, checked by SHA-256, on Linux, macOS and Windows into the Grizzly installation, where the driver already looks first; the person installs one thing and never calls Clang. Clang is downloaded at installation and is not placed inside the Grizzly executable or its archives. With another Clang the driver uses the C path and says so. [ADR-0009](0009-installers-bring-clang-download-on-windows-system-compiler-elsewhere.md) is amended when the path is built; until then the installers do not change.
- **No native code generator, and LLVM is never linked into the compiler.**
- **Order.** The path is built after the compiler is written in Grizzly and has an intermediate representation ([ADR-0019](0019-finish-in-rust-translate-faithfully-to-grizzly-then-build-th.md)): stage 13 of `specs/performance-path.md`.
- **The default path** is decided by the owner with the performance table of that stage. FEAT-059 is closed as superseded by the items of this path.

## Alternatives Considered

- **A native backend that emits assembly, assembled and linked by Clang**: no dependency on an optimizer, but programs slower than Clang's at `-O2`, and three calling conventions to keep. Refused as a way to faster programs.
- **Rewrite an existing optimizing compiler for Grizzly**: the source of Clang and LLVM is open, so nothing would need to be reverse-engineered, but it is millions of lines whose hard part is the correctness of the optimizer, and it would gain nothing over using it.
- **Link LLVM as a library into the compiler**: one executable, but building Grizzly would need LLVM's build, the compiler would no longer be built with only the language's own tools, and the compiler written in Grizzly would need to call C++.
- **Emit Rust instead of C**: Rust's speed comes from LLVM, which both paths already reach. Generated Rust would have to satisfy its borrow checker, which Grizzly's pools and handles do not map to, or fall back to raw pointers, which lose the aliasing facts. It compiles more slowly and gives up GCC, certified C compilers, small microcontrollers and direct `import c`. Refused by the owner on 2026-12-13.
- **Ship Clang inside the Grizzly executable or archive**: one download, but a much larger download for everyone (the Windows toolchain alone is 182 MB), including those who already have Clang. The owner chose the download at installation.
- **Stay on C only**, passing proofs as attributes and assumptions (IMP-014): kept as the first step, and not enough, because ranges and no-overflow facts on values have no reliable form in C.

## Consequences

Two emitters are maintained and tested: every acceptance suite runs on both paths and must give the same outputs and the same traps. The LLVM path ties release builds on the host systems to one Clang version; moving to a newer one is planned work that runs every suite. On macOS Apple's command line tools are still needed for the system libraries and the linker. GCC users, microcontroller targets and anyone without the pinned Clang keep the C path, whose performance is the step of v1.0.0 in ADR-0017. The debugger can show Grizzly types and variables (FEAT-058) on the LLVM path.
