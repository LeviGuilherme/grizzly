---
id: 82
title: The site is built around the book, from files the project already checks
status: accepted
date: '2027-01-01'
version: v0.8.0
subsystems: [book, site, benchmarks]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0082: The site is built around the book, from files the project already checks

## Context

The project had its book and its specification in public, and no page that says what Grizzly is. The first address only sent the reader to the book in their language. The language has a domain of its own, `grizzly-lang.org`. ADR-0049 asks for a public page of the same code side by side, and ADR-0050 asks that every claim has a public number. A page whose code and numbers are copied by hand is wrong at the next release, and nobody sees it.

## Decision

- **Three pages around the book**: a first page, a page of the same code beside C, C++, Rust, Go and Blood, and a blog with an Atom feed. They are in English. The book stays at `/pt/`, `/en/`, `/fr/` and `/es/`, and the specification at `/spec/`.
- **The code and the numbers come from files that something else checks**: the program of the first page is a case of the suite, the tables are the newest `bench/results/<version>-evaluation.json` whole, with the programs where Grizzly is behind, and a program in an article of the blog is named by its path.
- **The outcome of each piece is measured.** `bench/pairs.py` builds and runs the 24 pieces in the six languages and keeps what happened in `bench/pairs/outcomes.json`. The Pairs workflow runs them again and fails when one is another. The eight defects of `bench/safety/` are used where they are.
- **It is always night**: a dark blue ground with the aurora of the logo over it, whatever the theme of the system. The ink for paper is black on white.
- **Whoever reads can run it**: the name of each program opens its folder in the version measured, each piece opens its files, and the commands are on the page. A coding agent has a sentence to follow and `llms.txt`.
- **The pages are static**: no script, no cookie, and nothing from another server. The choice of a language on the page of comparisons is a radio button and CSS. The code is colored when the site is built.
- **`docs/tools/website.py` builds it, in Python, with one package more** (`markdown`), inside `book.py build`. The build fails on a link that goes nowhere, on a request to another server, on a first page over 100 KB, and on an address of a release that is gone (`site/addresses.txt`, where each release adds its pages).
- **The Book workflow publishes it**: `main` at the root and `dev` at `/dev/`.

## Alternatives Considered

- **A generator of static sites** (Hugo, Zola, Astro): one more tool with its versions and its templates, and the code, the tables and the checks would still be programs of ours around it.
- **The first page as a page of the book in mdBook**: it would carry the sidebar, the search and the scripts of the book, and the four languages would each need it.
- **A light and a dark theme, as the first design had**: twice the colors to check, and the site would look like the brand in only one of them.
- **Demonstrations that the reader moves**, as the site of Blood has: they need JavaScript, and the ones that run real code need the compiler in the browser (FEAT-114).
- **The pieces written in the page**: shorter to write, and wrong the first time a compiler changes.
- **The first page sending the reader to the language of the browser, as before**: the address that everybody shares would keep saying nothing. The book in the four languages is one click away.

## Consequences

A new release shows its own numbers with no change to the site. A new version of Rust, Go or Clang may change a message and fail the Pairs workflow: then `pairs.py --save` keeps the new outcome, and the page says the versions. Who kept the first address as the one of the book finds the first page there, with the book one click away. Each release runs `website.py --published`, or its new pages could disappear later without a notice. The checks are `docs/tools/test_website.py`, `bench/test_pairs.py` and MT-SITE-001.
