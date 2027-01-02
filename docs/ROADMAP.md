# Roadmap

The releases of the product in delivery order, from the MVP onwards. Each release has a goal and the backlog items (`docs/BACKLOG.md`) it delivers; the roadmap is the only place that says which item goes into which release. Discovery starts from the open items of the current release (the first one not released), after the bugs that come first.

Each release: `## vX.Y.Z: <name>` with the fields `Status` (planned, in_progress, released), an optional `Target`, `Released` (the date, once released), `Goal` and `Items` (backlog ids separated by commas, `-` when empty). Edit this file with `plan-memory/roadmap.py` or by hand, and check it with `roadmap.py validate`.

## v0.1.0: Core
- **Status**: released
- **Released**: 2026-12-11
- **Goal**: Write, compile and run single- and multi-module programs with primitive types, structs and arrays; hello-world and hailstone run as the book shows, on Linux, macOS and Windows.
- **Items**: FEAT-001, FEAT-002, FEAT-003, FEAT-004, FEAT-005, FEAT-006, FEAT-007, FEAT-050, FEAT-051, FEAT-055, FEAT-056, BUG-002, BUG-003

## v0.2.0: References and single owner
- **Status**: released
- **Released**: 2026-12-13
- **Goal**: Work with slices, text and references under single ownership; probe and ring-buffer run.
- **Items**: FEAT-008, FEAT-009, FEAT-010, FEAT-011, FEAT-012

## v0.3.0: Cases and errors
- **Status**: released
- **Released**: 2026-12-15
- **Goal**: Model cases and errors and test code in Grizzly; command-parser and config-reader run; the risk prototype reports its four answers.
- **Items**: FEAT-013, FEAT-014, FEAT-015, FEAT-016, FEAT-017, FEAT-018, FEAT-019, BUG-004, IMP-004, ADJ-001, IMP-009, IMP-010, IMP-011, IMP-015, IMP-016, IMP-017, IMP-018, BUG-005, IMP-012, IMP-025, BUG-006, ADJ-005, BUG-007, ADJ-008, ADJ-009, ADJ-010

## v0.4.0: Generics and collections
- **Status**: released
- **Released**: 2026-12-20
- **Goal**: Write generic code and use the standard collections with explicit allocators; registry runs.
- **Items**: FEAT-020, FEAT-021, FEAT-022, FEAT-023, IMP-005, IMP-013, IMP-014, IMP-020, IMP-021, BUG-008, BUG-009, BUG-010, BUG-011, BUG-013, IMP-042, IMP-043, BUG-012, BUG-014, BUG-015, BUG-016, BUG-017, BUG-018, BUG-019, ADJ-011

## v0.5.0: Packages and tools
- **Status**: released
- **Released**: 2026-12-22
- **Goal**: Build packages with dependencies and use the language server, doc, fix and fuzzing.
- **Items**: FEAT-024, FEAT-025, FEAT-026, FEAT-027, FEAT-028, FEAT-029, FEAT-030, FEAT-057, FEAT-058, IMP-044, FEAT-082, FEAT-083, ADJ-012, IMP-046, FEAT-084, IMP-047, FEAT-089, IMP-052, FEAT-091, ADJ-014, BUG-020, BUG-021, BUG-022, BUG-023, IMP-059, BUG-024, BUG-025, BUG-026, BUG-027, BUG-029

## v0.5.1: The editor
- **Status**: released
- **Released**: 2026-12-23
- **Goal**: The language server answers for every name of every program: completion, hover, definition and rename without a failure.
- **Items**: BUG-031, BUG-032, BUG-033, BUG-034, BUG-035, BUG-036, BUG-037, BUG-038, BUG-039

## v0.6.0: Closures and pools
- **Status**: released
- **Released**: 2026-12-25
- **Goal**: Use closures, iterators and pools with handles; hex-dump and task-graph run.
- **Items**: FEAT-031, FEAT-032, FEAT-033, FEAT-034, ADJ-002, IMP-006, BUG-028, BUG-030, IMP-060, IMP-061, IMP-036, IMP-037, IMP-053, IMP-062, FEAT-093, FEAT-095, FEAT-096, BUG-040, IMP-033, FEAT-097, FEAT-098, FEAT-099, FEAT-100, FEAT-101, BUG-041, BUG-042, BUG-043, BUG-044, IMP-063, BUG-045, BUG-046, BUG-047, BUG-048, BUG-049, IMP-066, BUG-050, BUG-051, BUG-052, BUG-053, BUG-054, BUG-055, IMP-068, BUG-056, BUG-057, IMP-069, IMP-070, IMP-071, IMP-072, IMP-073, IMP-074, BUG-059, IMP-075, IMP-076, BUG-058, BUG-060, BUG-061, BUG-062, BUG-063, IMP-077, BUG-065

## v0.7.0: Tasks
- **Status**: released
- **Released**: 2026-12-29
- **Goal**: Split work into tasks and channels with data races and lock-order errors refused; sensor-pipeline and counter-server run.
- **Items**: FEAT-035, FEAT-036, FEAT-037, FEAT-038, FEAT-039, ADJ-003, IMP-007, IMP-022, FEAT-092, FEAT-102, FEAT-105, IMP-080, IMP-081, IMP-055, IMP-067, FEAT-107, ADJ-017, IMP-083, FEAT-109, ADJ-021, IMP-088, ADJ-032, ADJ-022, BUG-066, FEAT-119, IMP-093, BUG-067, IMP-101, IMP-098, BUG-068, BUG-070, BUG-071, BUG-072, BUG-069, IMP-094, IMP-102, BUG-073, IMP-082, IMP-103, BUG-074, IMP-105

## v0.8.0: Hardware and C
- **Status**: planned
- **Goal**: Program the ESP32-S3 and the Arduino Uno and mix Grizzly with C; uart-driver and heartbeat run.
- **Items**: FEAT-040, FEAT-041, FEAT-042, FEAT-043, FEAT-044, FEAT-054, IMP-008, FEAT-060, IMP-045, FEAT-085, FEAT-086, IMP-049, IMP-051, FEAT-090, ADJ-015, ADJ-020, FEAT-111, FEAT-113, FEAT-115, ADJ-028, FEAT-108, IMP-104, IMP-107, IMP-108, ADJ-033, ADJ-034, IMP-109, IMP-110, BUG-079, BUG-086, BUG-081, BUG-082, IMP-112, BUG-084, BUG-083, IMP-121, BUG-080, IMP-122, BUG-087, FEAT-120, BUG-091, BUG-089, BUG-090, IMP-113, BUG-088, IMP-114, BUG-092, BUG-093, BUG-094, IMP-126, IMP-128, IMP-130, ADJ-036, BUG-096, BUG-097, IMP-129, BUG-098, BUG-099, BUG-100, BUG-101, IMP-131, ADJ-037, BUG-102, BUG-103, BUG-104

## v0.9.0: Library and publishing
- **Status**: planned
- **Goal**: Publish packages and write network services; ranger drives counter-server and the board demonstration runs.
- **Items**: FEAT-045, FEAT-046, FEAT-047, FEAT-048, FEAT-049, IMP-023, FEAT-087, IMP-050, FEAT-088, ADJ-013, FEAT-103, FEAT-104, FEAT-106, IMP-085, FEAT-114, FEAT-116, IMP-086, IMP-087, FEAT-121, ADJ-038, IMP-132, IMP-133

## v1.0.0: The complete language
- **Status**: planned
- **Goal**: The nine stages of the book accepted together on Linux, macOS and Windows, built by the compiler written in Rust on the C output; the first step of the performance goal is measured and reported.
- **Items**: IMP-024, IMP-048, ADJ-016, FEAT-112, FEAT-117, FEAT-118, ADJ-023, ADJ-024, ADJ-025, ADJ-026, ADJ-027

## v1.1.0: The compiler in Grizzly
- **Status**: planned
- **Goal**: The compiler translated faithfully to Grizzly: the same C and diagnostics as the Rust compiler for every case, a fixed point building itself, and the bootstrap C published.
- **Items**: FEAT-061, FEAT-062, FEAT-063, FEAT-064, IMP-079

## v1.2.0: Intermediate representation
- **Status**: planned
- **Goal**: The C output is emitted from an intermediate representation with every check written out, with unchanged results; the Rust compiler is removed.
- **Items**: FEAT-065, FEAT-066, FEAT-067, ADJ-004

## v1.3.0: Range analysis
- **Status**: planned
- **Goal**: Checks proven impossible are removed and the ones left are listed with the reason; every program at most 1.10 times C.
- **Items**: FEAT-068, FEAT-069, FEAT-070, FEAT-071

## v1.4.0: LLVM IR path
- **Status**: planned
- **Goal**: A second output, LLVM IR as text compiled by a pinned Clang, gives the same results as the C output; every program at most 1.03 times C and Rust.
- **Items**: FEAT-072, FEAT-073, FEAT-074, FEAT-075, FEAT-076, IMP-019

## v1.5.0: Task runtime performance
- **Status**: planned
- **Goal**: Tasks reach Go's throughput, 99th percentile of latency and memory per idle task.
- **Items**: FEAT-077, FEAT-078, IMP-099, IMP-100
