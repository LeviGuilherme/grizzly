---
name: environment
description: Machines, cloud and CI: versions, blocked hosts, setup quirks. Read when a command, install or network call fails or behaves differently between machines.
updated: 2026-12-13
---

- 2026-12-13: The GitHub GraphQL API is blocked in cloud sessions; use the REST API. Actions logs download from blob hosts that are blocked; read job logs through the API's job log call.
- 2026-12-13: In cloud sessions the Dev Cycle Protocol is not installed as a skill; read its skills from a clone and run its engine with `dev-cycle-protocol/bin/dev-cycle <skill> <command> --dir <this repository>` (the first run downloads the engine).
- 2026-12-13: Cloud sessions lack Clang's sanitizer runtime, so the acceptance suite's sanitizer run fails to link (`libclang_rt.asan` not found); install it with `apt-get install -y libclang-rt-18-dev` before `cargo test`.
