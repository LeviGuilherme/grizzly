---
name: product
description: Product directions not yet in the vision documents, the book or a decision record. Read before designing or changing user-facing behaviour.
updated: 2026-12-20
---

- 2026-12-20: The owner weighed an external analysis of v0.4.0 and declined, so they are not proposed again without new facts: a declared append-only pool (Chapter 24 already infers a pool that never removes), associated types in interfaces, a native or QBE backend, and reordering the stages (`import c` earlier, the translation of stage 10 after the intermediate representation). Also declined: a handle type tied to one variable of a struct with a pool (`a.Nodes.Id`), since Chapter 24 takes the `handle` trap there on purpose, and origins kept per field through generic collections until a real program needs them. Compiling a task as a state machine stays dropped (ADR-0017) until the task numbers of stage 7 (IMP-022). The licence stays FSL-1.1-ALv2; the owner reopens it only when the v1.0.0 launch is discussed.
