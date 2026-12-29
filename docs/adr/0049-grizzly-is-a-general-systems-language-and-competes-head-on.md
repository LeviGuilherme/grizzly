---
id: 49
title: Grizzly is a general systems language and competes head-on
status: accepted
date: '2026-12-26'
version: v0.7.0
subsystems: [book, benchmarks]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0049: Grizzly is a general systems language and competes head-on

## Context

The vision opened with "a systems and embedded programming language written like C and checked like Rust" and named embedded and firmware developers as the only primary users. In December 2026 Blood appeared with the same promise as Grizzly (ownership checked at compile time, no garbage collector, no lifetime parameters), a wide library and a large following, aimed at tools, services and applications. One answer was to narrow Grizzly's message to what Blood does not reach: firmware, the chips that only have a C compiler, and guarantees that hold. The owner refused it: Grizzly does not choose its ground by where the others are absent.

## Decision

- Grizzly is a general systems programming language. Its opening sentence, the same wherever the project presents itself (the vision, the README, the book, the package description, the agent instructions), is: "Grizzly is a C-like systems programming language, as fast and light as C and as safe and robust as Rust."
- Systems and service developers are primary users beside embedded and firmware developers. Firmware is one of the territories of the language, not its reason to exist.
- The message carries two more claims wherever the project presents itself at length: a programmer of any C-like language (C, C++, C#, Java, Go, JavaScript) reads Grizzly on the first day and learns it fast, and a project in C migrates easily, one module at a time, with the rest untouched. Both are held to ADR-0050: the first by the guide for people who come from those languages, by the public page of the same code side by side and by the public study of programs written by coding agents (FEAT-111, FEAT-113, IMP-048), the second by a public migration of an existing C project (IMP-085). Calling C and being called from C arrive with stage 8; until then the README, which describes what is delivered, does not claim the migration.
- The vision names the languages Grizzly takes on (C, C++, Rust, Go, Blood, Rattle), each with what it does well and where Grizzly intends to be better. A language that appears later is added the same way.
- Grizzly aims to be ahead of every one of them, or equal where equal is the limit, on speed, size, safety and robustness, and says in public where it is not there yet (ADR-0050).

## Alternatives Considered

- **A message narrowed to firmware, the reach of C and proven guarantees**: easier to defend today, but it concedes tools and services, where most systems code is written, and makes the language's place depend on what other languages leave free.
- **No named competitors**: avoids going out of date, but a reader cannot tell what Grizzly is better than, and the stage evaluation already measures against named languages (ADR-0022).

## Consequences

Every difference a reader can check becomes a duty: the gaps against the other languages are backlog items (ADJ-018, ADJ-019, FEAT-109, FEAT-110, FEAT-111, FEAT-112, FEAT-113, FEAT-114, IMP-084, IMP-085) and Blood joins the suites (IMP-083). The scope and the stages of the roadmap do not change with this decision. The Non-Goals of the vision stay: the language still has no garbage collector, no macros and no lifetime annotations, and competing head-on is done inside them.
