# Feature Specification: The public site

**Feature Branch**: `feat/043-public-site`

**Created**: 2027-01-01

**Status**: Approved

**Input**: The second half of the sixth plan of stage 8 (`specs/037-boards/spec.md`), release v0.8.0:

- **FEAT-115**: the site of the language at grizzly-lang.org, with a home, the book and a blog.
- **FEAT-113**: a public page of the same code in other languages and in Grizzly, side by side.
- **FEAT-111**: a guide in the book for people who come from C and the other C-like languages.
- **ADJ-028**: when the repository moves to the grizzly-lang organization.

## What exists today

- GitHub Pages publishes the book in four languages and the specification, at `leviguilherme.github.io/grizzly`. The first page only sends the reader to a language.
- The domain `grizzly-lang.org` is registered, and its DNS points nowhere of the project.
- Appendix F is for who comes from C. Nothing is for who comes from C++, C#, Java, Go or JavaScript.
- `bench/safety/` has eight classic defects in Grizzly, C, C++, Rust, Go and Blood, with what happens to each one, measured.

## Clarifications

### Questions for the owner

Confirmed by the owner with the approval, on 2027-01-01.

- Q: When does the repository move to `grizzly-lang`? → A: right after v0.8.0 is released and before v0.9.0 starts. The site uses only addresses of `grizzly-lang.org`, which do not change with the move, and GitHub redirects the old addresses of the repository. A move in the middle of this release would stop the work until every access is given again.
- Q: In which language are the home, the comparison page and the blog? → A: English, as every file of the repository that is not the book. The home links to the book in the four languages.
- Q: Do the addresses of the book change? → A: no. The book stays at `/pt/`, `/en/`, `/fr/` and `/es/`, and the specification at `/spec/`. With the domain set, GitHub sends each old address to the same page of the new one.
- Q: Does the guide for the other languages enter Appendix F? → A: no. Appendix F is about taking a project in C to Grizzly. A new Appendix G has one part for each language.
- Q: When does the site open? → A: with the release of v0.8.0. Until then it is read at `/dev/`. Nothing is announced (EPIC-015).

## The rules

### The site

1. The first page has the sentence of the message (ADR-0049), the line that installs, a first program with what it prints, what makes the language different in at most four short parts, the tables of the latest evaluation as they are (ADR-0050), and the name of each program measured as a link to its source, with the commands to run it (the owner, 2027-01-01), and the links: the book in the four languages, the specification, the comparison page, the blog and the repository.
2. The tables come from the newest `bench/results/<version>-evaluation.json` when the site is built. Nobody copies a number.
3. The program of the first page is a case of the suite, so it compiles and prints what the page says.
4. The blog has one file for each article, in Markdown with a title, a date and a summary; a page that lists them, a page for each one, and an Atom feed. The first article is the one of v0.8.0.
5. `https://grizzly-lang.org/install.sh` is the installer of the released version, and the page has the link of the one for Windows. Where the project has an address of GitHub Pages, it has the one of the domain.
6. The footer names Levix Digital as the home of the project, and says the licenses as `NOTICE` does. The words "open source" are not on the site (ADR-0056).
7. The pages are static, with no tracker, no cookie and nothing from another server. They are read on a phone and with the keyboard, on a dark blue ground with the colors of the aurora (the owner, 2027-01-01), and work with JavaScript off.
8. A link of the site to a page that does not exist fails the build.
9. The site is built by `docs/tools/` and published by the Book workflow: the one of `main` at the root, the one of `dev` at `/dev/`.

### The same code, side by side

10. The page has 24 pieces, in four groups: everyday code, memory, errors, and concurrency and hardware. Each one is at most 25 lines, in C, C++, Rust, Go and Blood, beside the one in Grizzly, with the lines that differ marked.
11. Under each pair is what happened when it was built and run: compiled and printed, refused with the code and the line, stopped with the line, or went on in silence.
12. Each piece is a file, `bench/pairs/<name>/`, and the outcome of each language is measured and kept in a file with the version of each compiler. CI builds and runs them again on Linux, and fails when an outcome is another.
13. Each language is written as who uses it writes, with the flags that its projects use. A language that catches the defect is shown catching it.
14. The eight defects of `bench/safety/` are eight of the pieces, and are not copied.
15. A piece that a language cannot express says so, with the reason.

### The guide

16. Appendix G, "Vindo de outras linguagens", has one part for C++, C#, Java, Go and JavaScript. Each one has: what is written the same, what is written in another way, what does not exist and what takes its place, in tables with short examples, and the chapters that this reader may read fast.
17. Each example of Grizzly in it is extracted and compiled as the ones of the book.
18. The introduction sends the reader to Appendix F or G by the language that they know.

### The repository

19. An ADR says when it moves, who does each step, and what changes: the addresses in the installers, in `grizzly toolchain`, in the README, in the extension and in the workflows, the access of each tool, and section 3 of `AGENTS.md`. The move is not in this plan.

## User Scenarios & Testing

### User Story 1 - Someone hears the name and wants to know what it is (Priority: P1)

**Independent Test**: the built site is opened in a browser of 390 and of 1280 pixels.

**Acceptance Scenarios**:

1. **Given** the first page, **When** it opens on a phone, **Then** the sentence, the install line and the program are read without moving the page sideways.
2. **Given** an evaluation with a program where Grizzly is behind, **When** the page is built, **Then** that line is there.

### User Story 2 - Someone who writes C wants to see the difference (Priority: P1)

**Independent Test**: each piece is built and run by CI with the compilers installed.

**Acceptance Scenarios**:

1. **Given** the piece of the integer that overflows, **When** it is opened, **Then** C goes on in silence and Grizzly names the line.
2. **Given** a new version of a compiler that changes an outcome, **When** CI runs, **Then** it fails and names the piece.

### User Story 3 - Someone who writes Java or Go wants to start (Priority: P2)

**Independent Test**: each row of Appendix G with code compiles.

**Acceptance Scenarios**:

1. **Given** who knows Go, **When** they read their part, **Then** they know what takes the place of `defer`, of a goroutine and of `nil`, and which chapters to read slowly.

### Edge Cases

- A link that someone kept: `leviguilherme.github.io/grizzly/en/ch06-....html` and the ones of `/dev/` open the same page.
- `main` without the tools of the site, before the release: the root stays as it is today.
- The domain is not set yet: the site works at the old address, since its links are relative.
- Blood is pre-alpha: its version is the one that the performance suite uses.

## Success Criteria

- **SC-001**: the site built from the branch has no broken link, and every address of the book of v0.7.0 exists in it.
- **SC-002**: 24 pieces, 6 languages, and each outcome measured; the ones not expressible have a reason.
- **SC-003**: the first page weighs at most 100 KB with everything, and has no request to another server.
- **SC-004**: every number of the site comes from a file of `bench/results/` or `bench/pairs/`.
- **SC-005**: Appendix G in the four languages, with its examples compiled.

## What the owner does

Nobody else can: after the merge, the four `A` records and the `www` of the domain at the registrar, and the name of the domain in the Pages settings of the repository. The pull request has the values. The redirection of the company's subdomain is set in the same place.

## Out of this plan

- The playground (FEAT-114) and the page of the guarantees (FEAT-116), of v0.9.0; the hard questions (FEAT-117), of v1.0.0.
- Any announcement (EPIC-015).
