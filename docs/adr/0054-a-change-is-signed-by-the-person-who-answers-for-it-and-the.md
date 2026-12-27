---
id: 54
title: A change is signed by the person who answers for it, and the project says how it is built
status: accepted
date: '2026-12-27'
version: v0.7.0
subsystems: [repository]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0054: A change is signed by the person who answers for it, and the project says how it is built

## Context

`AGENTS.md` forbade naming an AI, an agent or an assistant as author, co-author, reviewer or source anywhere in the repository: commits, pull requests, code comments, the documentation and the book. The rule was narrowed to authorship once (backlog item ADJ-011), so that the product could discuss AI systems as a field where Grizzly is used.

Grizzly is built with coding agents, under the Dev Cycle Protocol and Spec Kit. The history of the repository is public and shows the pace of the work, so a reader will ask how it is built. On 2026-12-26 the owner decided that the project says so openly. A rule that reads as a ban on the subject contradicts that decision, and it reads oddly to anyone who opens `AGENTS.md`, which is public.

One part of the rule holds for a reason that has nothing to do with hiding: a change is answered for by a person. A tool cannot answer for a change, hold its copyright or agree to the contributor agreement.

## Decision

- Every change is signed by the person responsible for it. Whether it was written by hand or with a coding agent does not change who answers for it, so branch names, commit messages and trailers, author and committer, tags, pull requests, issues, comments, release notes and code comments name no tool, agent or assistant as author, co-author, reviewer or source: no `Co-Authored-By` trailers, no session or thread links, no "Generated with" footers, no attribution blocks or markers.
- The rule is the same for every contributor, however they work. Nothing in a commit or a pull request tells how a change was written.
- How the project is built is described openly in the README, in the section "How Grizzly is built": coding agents, the path a change follows, the owner's gates and the evidence kept in the repository. That section is not attribution. No other document, the book included, credits a tool as the author or the source of a text.
- What keeps the rule in practice stays: automatic attribution is turned off in `.claude/settings.json`, a pull request is read back after it is created or edited and anything a tool appended is removed, and the commits and the diff are checked before every push.

## Alternatives Considered

- **Keep the rule and say nothing about the method**: the history is public, so the question comes anyway, and silence reads as hiding. An answer found by a reader costs more than one given by the project.
- **Credit the tools in commits**, with `Co-Authored-By` trailers or footers: it makes an author of something that cannot answer for the change, and it marks each contributor by how they work.
- **Describe the method only outside the repository**, in an article: the repository is where a reader looks first, and a rule there that forbids the subject would contradict the article.

## Consequences

`AGENTS.md` states the rule as authorship and points to the README section. The README gains "How Grizzly is built", which names the Dev Cycle Protocol and Spec Kit and links the specifications, plans, decisions and evaluations a reader can check.

The constitution in `.specify/memory/constitution.md` is generated and carries the protocol's own wording of the rule; `AGENTS.md` is where this project's reading of it is written, as it was after ADJ-011. The protocol's attribution check still runs on every pull request description and accepts the README section.

The claim made in public is now bound to the method: each sentence of the README section has to stay true, and it is edited in place when the process changes.
