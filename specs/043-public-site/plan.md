# Implementation Plan: The public site

**Branch**: `feat/043-public-site` | **Date**: 2027-01-01 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/043-public-site/spec.md`

## Summary

A home, a blog and a page of comparisons around the book and the specification that the project already publishes, and a guide for who comes from other languages. Everything that the pages say is built, run or measured by CI.

## Technical Context

**Language/Version**: Python 3.12 for the tools; HTML and CSS by hand; the pieces in C, C++, Rust, Go, Blood and Grizzly

**Primary Dependencies**: `markdown`, pinned in `docs/tools/requirements.txt`, for the articles. None in the compiler

**Storage**: N/A

**Testing**: `unittest` for the tools; the pages in a browser, on two widths and two themes; the pieces in CI

**Target Platform**: GitHub Pages

**Project Type**: site and documentation

**Performance Goals**: SC-003

**Constraints**: ADR-0049, ADR-0050, ADR-0054, ADR-0056; no address of the book changes

**Scale/Scope**: three new pages and a feed, 16 new pieces in 6 languages, one appendix in 4 languages, one ADR

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | One tool for the site, beside the one of the book, called by it. |
| II. Simplicity First | No framework and no JavaScript needed. The pieces of the safety set are used where they are. |
| III. Architecture Style: pipeline | The compiler does not change. |
| IV. Development Cycle | The check of a piece exists, and fails, before the piece is on the page. |
| Product requirements (TECH_SPEC) | The installers stay the same, with one address more. |
| Architecture decisions | Adds one ADR for the site and its addresses, and one for the move of the repository. |

## Project Structure

```text
site/            home, style and the articles of the blog
bench/pairs/     one folder for each piece, and the outcomes
docs/tools/site.py   builds the three into docs/site/
```

**Structure Decision**: `site/` at the root, because it is not the book and is in English.

## Complexity Tracking

`markdown` is a new dependency of the tools: the articles are prose, and a converter written here would be one more thing to keep.

## Dev Cycle Protocol

### Backlog items and release

FEAT-115, FEAT-113, FEAT-111 and ADJ-028 close, in release v0.8.0. With them, every item of the release is closed.

### Tests (quality-assurance)

- `docs/tools/test_site.py`: the tables from a report, the feed, a broken link, an old address that disappeared.
- `bench/test_pairs.py`, and the pieces on a hosted runner with the six languages.
- **Manual tests**: one new, the site read on a phone and on a computer, in light and dark, run by the session in a browser.

### Documentation (architecture-docs, user-docs)

- A page `docs/architecture/site.md`, `docs/architecture/benchmarks.md`, the README, `AGENTS.md`, and the two ADRs.

### CI, release and observability (devops-release)

- The Book workflow builds and publishes the site. One job builds and runs the pieces when they change, and at each release.

### Security, migration and rollback

- No data of the reader is collected, and nothing comes from another server.
- Rollback: revert the merge; the book goes back to the root alone, with the same addresses.

## Milestones

1. **The guide**: Appendix G and its translations.
2. **The pieces**: 24 pieces in 6 languages, with their outcomes in CI.
3. **The site**: the home, the comparison page, the blog and the feed, with the addresses kept.
4. **The repository**: the ADR of the move and the addresses of the domain.
5. **Docs and close**: documents, protocol checks, pull request.
