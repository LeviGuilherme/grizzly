# Implementation Plan: Integer bit methods

**Branch**: `feat/002-bit-methods` | **Date**: 2026-12-10 | **Spec**: `specs/002-bit-methods/spec.md`

## Summary

Every integer type gets `bit`, `with_bit`, `field` and `with_field` (Chapter 4). They are checked in phase 3 like `len()`, become a typed node, and are emitted as calls to new runtime functions that do the mask and shift with no undefined behaviour and trap on positions or values out of range.

## Technical Context

**Language/Version**: stable Rust (2021 edition), no `unsafe`
**Primary Dependencies**: none
**Storage**: N/A
**Testing**: `cargo test`: unit tests and the acceptance suite (`tests/etapa-1`, `tests/book`)
**Target Platform**: Linux, macOS and Windows, with GCC or Clang
**Project Type**: command-line tool, a single crate
**Performance Goals**: not a goal
**Constraints**: generated C with no warnings under `-Wall -Wextra`; no reachable undefined behaviour; left-to-right evaluation
**Scale/Scope**: four methods, one typed node, eight runtime functions per integer type at most

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | The rule lives in `check` (types and constant ranges) and the runtime (run-time ranges); `emit` only translates |
| II. Simplicity First | No new module and no new phase; reuses the method-call path of `len()` and the existing traps `bounds` and `convert` |
| III. Architecture Style: pipeline | Phase 3 produces a new typed node; phase 4 reads it; the signature table is untouched |
| IV. Development Cycle | Cases in `pass/`, `fail/` and `trap/` before the code; decisions recorded in the spec's Clarifications |
| Product requirements | Emission profile (001 FR-053), traps located on the Grizzly line, diagnostics in the book's format |
| Architecture decisions | Follows ADR-0001 to ADR-0006; no new ADR |

## Project Structure

```text
src/
├── check.rs       # method call on an integer: types, constant ranges, E0401 / E0214 / E0207 / E0205
├── tast.rs        # new node: BitMethod { kind, receiver, args }
├── emit.rs        # receiver and arguments to temporaries, then one runtime call
└── rt/grz_rt.h    # grz_bit_*, grz_with_bit_*, grz_field_*, grz_with_field_* per integer type
tests/etapa-1/
├── pass/p17_bits.grz
├── trap/t08_bit_position.grz, t09_field_value.grz
└── fail/f23_bit_position.grz, f24_field_range.grz, f25_field_value.grz, f26_unknown_method.grz
```

## Design

- **Checking** (`check.rs`): when the receiver of a method call has an integer type and the method is one of the four, check the argument count (`E0205`), the argument types (positions and widths: any integer; `with_bit` value: `bool`; `with_field` value: the receiver's type, with literals typed by it), and, for constant arguments, the ranges: position or field outside the type, negative or of width 0 is `E0401` on the argument; a constant value that does not fit the field is `E0214`. Any other method on an integer is `E0207`. Result types: `bool` for `bit`, the receiver's type for the others.
- **Typed tree** (`tast.rs`): one node `BitMethod` with the method, the receiver and the arguments, all already typed.
- **Emission** (`emit.rs`): the receiver and the arguments go to temporaries in order (FR-007), then one runtime call with the Grizzly file and line. Positions are widened to `int64_t` or `uint64_t` like shift counts.
- **Runtime** (`grz_rt.h`): for each integer type, in the unsigned type `U`: `bit` checks `0 <= pos < W` (trap `bounds`) and returns `((U)x >> pos) & 1`; `field` checks `width >= 1` and `start + width <= W` (trap `bounds`) and returns `((U)x >> start) & mask(width)`; `with_field` also checks `0 <= value <= mask(width)` (trap `convert`) and returns `(x & ~(mask << start)) | (value << start)`, converted back to `T`. `mask(width)` is computed without shifting by `W`.
- **Not abstracted**: no general method table for primitive types; `len()` and these four are the only primitive methods until stage 2 adds methods in general.

## Dev Cycle Protocol

### Backlog items and release

FEAT-050, in release `v0.1.0` (Core).

### Tests (quality-assurance)

Acceptance cases listed in the structure above, each run with warnings as errors and with sanitizers; the Chapter 4 example becomes a book case when the extractor finds it complete, otherwise `p17_bits.grz` reproduces it with the book's values. Unit tests for the runtime mask at width equal to the type's width. No manual test. Acceptance criteria: SC-001 and SC-002 of the spec.

### Documentation (architecture-docs, user-docs)

`docs/architecture/runtime.md`: the bit functions. README Features: bits by name. No ADR.

### CI, release and observability (devops-release)

No workflow change. Part of `v0.1.0`, not released yet; no version change. No telemetry.

### Security, migration and rollback

None: no secrets, data or network. Rollback is reverting the merge on `dev`.
