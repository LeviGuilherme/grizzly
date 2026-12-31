---
name: environment
description: Machines, cloud and CI: versions, blocked hosts, setup quirks. Read when a command, install or network call fails or behaves differently between machines.
updated: 2026-12-30
---

- 2026-12-13: The GitHub GraphQL API is blocked in cloud sessions; use the REST API. Actions logs download from blob hosts that are blocked; read job logs through the API's job log call.
- 2026-12-13: In cloud sessions the Dev Cycle Protocol is not installed as a skill; read its skills from a clone and run its engine with `dev-cycle-protocol/bin/dev-cycle <skill> <command> --dir <this repository>` (the first run downloads the engine).
- 2026-12-13: Cloud sessions lack Clang's sanitizer runtime, so the acceptance suite's sanitizer run fails to link (`libclang_rt.asan` not found); install it with `sudo apt-get update && sudo apt-get install -y libclang-rt-18-dev` before `cargo test` (without the update the package is not found).
- 2026-12-22: In cloud sessions `docs/tools/book.py sync` may or may not machine-translate (its endpoint sometimes redirects to a blocked host); it always updates the catalogs. Read the new entries in `docs/po/<lang>.po` and correct or translate them by hand. mdbook 0.5.4 and mdbook-i18n-helpers 0.4.0 install with `cargo install --locked`.
- 2026-12-20: CI's stable Rust can be newer than the cloud session's (clippy 1.100 against 1.97), so a new clippy lint can fail `lint` on a pull request that passed locally; `rustup update stable` first when the network allows it.
- 2026-12-20: On CI's Linux, Clang finds its linker through the `PATH`: a test that hides a program (`git`) must keep the rest of the `PATH`, never replace it with an empty folder (`tests/packages.rs`, `path_without_git`).
- 2026-12-23: GitHub cancels a macOS job that finds no hosted runner in about 15 minutes ("was not acquired by Runner"): run it again with `rerun-failed-jobs` until one is free. A release pull request from `dev` also shows the checks of the last push to `dev`, so run that workflow's cancelled job again too.
- 2026-12-25: A cloud session cannot push a tag (HTTP 403): the owner pushes the tag of a release candidate from their machine, with the three `git` commands and the commit's full hash. The final tag comes from `tag-on-merge.yml`.
- 2026-12-25: `code-server`, for MT-EDIT-002 in a cloud session, needs Node 24 (from nodejs.org) and `npm install -g --allow-scripts=code-server,argon2`; start it with `--disable-workspace-trust`, or the extension does not run.
- 2026-12-29: `release_status verify` needs GitHub's GraphQL, which a cloud session refuses: check the release with `gh api repos/LeviGuilherme/grizzly/releases/tags/<tag>` (pre-release, assets) and the run of the Release workflow. Run `code-server` for MT-EDIT-002 as an ordinary user: root ignores that the library's files are read-only.
- 2026-12-30: To run the tests of the two chips in a cloud session: open the artifacts `board-*-x86_64-linux` of a Boards run as `esp32s3/` and `atmega328p/` in one folder named by `GRIZZLY_BOARDS`, put Espressif's QEMU in `esp32s3/qemu`, put the `bin` of the Clang of the latest release first on the `PATH`, and install `qemu-system-misc`. That Clang has no sanitizers, so the `test/` cases of the suite run with the system's Clang.
- 2026-12-30: A clone without the tags makes the diagnosis of `/dev-cycle` show the last release as still waiting for its gate; fetch the tags first (`git fetch --tags origin`).
