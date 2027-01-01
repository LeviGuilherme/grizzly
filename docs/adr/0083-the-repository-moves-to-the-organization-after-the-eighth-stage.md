---
id: 83
title: The repository moves to the organization after the eighth stage, and the domain is the address that stays
status: accepted
date: '2027-01-01'
version: v0.8.0
subsystems: [site, distribution]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0083: The repository moves to the organization after the eighth stage, and the domain is the address that stays

## Context

The repository is `LeviGuilherme/grizzly`, and the organization `grizzly-lang` exists and is empty. The launch (EPIC-015) makes the addresses of the project public, and a link that is public is never called back. GitHub sends the old address of a repository, its clones and its downloads to the new one. Its documentation does not say so of a site of GitHub Pages, whose address has the name of the owner. The domain `grizzly-lang.org` belongs to the project and does not depend on where the repository is. The agents, the apps and the keys that work in the repository have access to the one of today, and a move in the middle of a release stops the work until each access is given again.

## Decision

- **The repository moves right after v0.8.0 is released, and before the work of v0.9.0 starts.** Until then nothing is announced.
- **The domain is the address of everything that a person reads or types**, from v0.8.0: the site, the book, the specification and `https://grizzly-lang.org/install.sh`. None of them changes with the move.
- **The owner makes the transfer**, in the settings of the repository. Before it: the domain is verified for the organization, so nobody else can use it on GitHub Pages. After it, still the owner: the custom domain is confirmed in the Pages settings, the `www` record changes to `grizzly-lang.github.io`, and each app that writes to the repository is installed in the organization.
- **One pull request, the first of v0.9.0, changes the addresses in the files**: `install.sh`, `installer/windows/grizzly.iss`, `src/toolchain.rs`, `src/manage.rs`, `src/project.rs` and the chapter that shows its message, the README, `editors/` (the address of the repository, not the publisher), `docs/tools/spec.py`, `docs/tools/website.py`, the introduction of the book, `docs/spec/src/reading.md`, `tests/candidate/`, `tests/integration/round.py`, the rulesets named in `CONTRIBUTING.md`, and section 3 and the commands of `AGENTS.md`. The workflows name no owner. The reports of `bench/results/` and `tests/integration/results/` stay as they were written.
- **The publisher of the VS Code extension stays `leviguilherme`**, because another publisher is another extension, which nobody who has this one would receive.
- **The check of the move** is the Candidate workflow with the tag v0.8.0: it installs the released version from the new address on the three systems.

## Alternatives Considered

- **Move now, before v0.8.0**: the release would wait for every access to be given again, and a problem of the move would be a problem of the release.
- **Move at the launch**: the closed beta (ADJ-029) would be given the addresses that change.
- **Never move**: nothing breaks, and the language looks like the project of one account. Other people become maintainers of an organization more easily than of an account.

## Consequences

A release before v0.8.0 keeps the old address inside its installer and its `grizzly toolchain`, and both follow the redirect of GitHub with `curl`. The installer with only `wget` reads one redirect to find the latest release, so after the move an old copy of it asks for `--version`; the one at the domain is the new one. The redirect lasts while nobody creates `LeviGuilherme/grizzly` again, which the owner never does. Whether an old `leviguilherme.github.io/grizzly` address still opens after the move is seen only on the day, and this is why no file of the project has it since v0.8.0.
