---
id: 79
title: A mention of a chapter becomes a link when the book is built
status: accepted
date: '2026-12-31'
version: v0.8.0
subsystems: [book]
supersedes: []
superseded_by: []
amends: [75]
amended_by: []
---

# ADR-0079: A mention of a chapter becomes a link when the book is built

## Context

ADR-0075 gave the box `Onde estamos` and the new word of the device to a chapter only when its batch revises it, and asked every revised page to link the chapters it names. With two chapters revised, the reader who opened any other one still did not know where they were, and the glossary had to explain two words for one piece. The book names a chapter, an appendix or a part 349 times without a link in the pages not revised yet. Writing each link in the Portuguese text would change every one of those sentences, and a changed sentence loses its translations in three languages. The batch that revises the chapter would change most of them again.

## Decision

- **Every chapter has its box now**, before its text is revised, and explains in it the words of the project and the terms of later chapters it uses. The box of a practice says what the continuity sheet says of its code: a study, or the chapter that takes it up.
- **The device has one name on every page**, `aparelho`. A word the book retired is refused on every page, except on the pages the sheet lists as waiting for their revision.
- **A mention that is not a link becomes one when the site is built.** `docs/tools/page_links.py` runs inside mdBook, after the translation, and links the mentions of each language to the pages. The source and the catalogs keep the sentence as it is. A revised page still writes its links by hand, where it can say what is there and choose the section.
- **Each translation has the mentions the Portuguese has**: `page_links.py check` compares them, sentence by sentence.
- **The output a page shows is compared with the one the program gives.** `docs/tools/transcripts.py` runs the programs of the pages in the four languages, on the Book workflow and, for Portuguese, on the workflow of every pull request.

## Alternatives Considered

- **Links written in the source of every chapter now**: some 349 sentences translated again in three languages, and read again by hand, in chapters that will be rewritten.
- **Links made in the page by JavaScript**: a reader without it, a printed copy and a search engine would not have them, and no check would see a wrong one.
- **The box only when the chapter is revised**, as ADR-0075 says: seven batches with most of the book silent about where the reader is.
- **The transcripts checked by the acceptance suite**: it compiles the programs of the pages, and does not know the commands, the typed input and the files a transcript shows.

## Consequences

A reader finds the box on every page, and a chapter named is one click away in the four languages. The box of a chapter not revised may repeat what its first paragraphs say, until its batch rewrites them. The first run of the comparison of the outputs found no difference; a command it does not know how to run is counted and not compared. The checks are `docs/tools/test_page_links.py`, `test_transcripts.py` and `test_continuity.py`, and MT-BOOK-001 covers how the pages read.
