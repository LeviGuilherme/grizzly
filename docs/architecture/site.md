---
title: The Site
summary: 'The first page, the same code side by side and the blog, built around the book and the specification, and how it all is published.'
code: [site, docs/tools/website.py, bench/pairs, bench/pairs.py]
---

# The Site

The first page, the page of the same code in six languages and the blog of `grizzly-lang.org`, built around the [book](book.md) and the specification.

## Responsibilities

Saying what Grizzly is to who never heard of it, with code and numbers that the project checks somewhere else, and keeping every address that a release has published.

## Structure

- `site/layout.html`, `home.html`, `compare.html`, `style.css`, `sky.svg`: what every page has, the two pages, the only style and the aurora behind the top of each page. `llms.txt` says to a coding agent where the skill, the book and the installers are. `{{name}}` is a value that the builder fills in.
- `site/blog/<name>.md`: an article, with its title, date and summary in the first lines. A program in Grizzly comes from a file of the repository: `<!-- code: bench/pairs/status_register/status_register.grz -->`.
- `site/addresses.txt`: each page that a release has published, and where a page that is gone sends its reader (`old.html -> new.html`).
- `docs/tools/website.py`: the builder and its checks, tested by `docs/tools/test_website.py`.
- `tests/etapa-8/pass/site-home.grz`: the program of the first page and what it prints, a case of the suite.
- `bench/pairs/`: the pieces of the page of comparisons, one folder each with a file for each language; `pairs.toml` has their groups, titles and notes, and `outcomes.json` what each one did and the versions of the compilers. The eight defects are the ones of `bench/safety/` ([benchmarks](benchmarks.md)).
- `bench/pairs.py`: builds and runs the pieces; `--save` keeps the outcomes and `--check` compares them.
- `.github/workflows/book.yml` builds and publishes; `.github/workflows/pairs.yml` runs the pieces.

## Behavior

`book.py build` writes the book in the four languages and the specification into `docs/site/`, and then calls the builder, which writes the pages beside them. The tables of the first page are the newest evaluation of a release in `bench/results/`, whole; the sentence above them names the programs where Grizzly takes more time than C. The bars above them are the geometric mean of the time, of the peak memory and of the size of each language as a ratio to C. The name of a program opens its folder at the tag measured, and the name of a file of a piece opens it in the branch published. The code of the six languages is colored in Python, and the numbers of the lines are the ones of the file, so they agree with the line that a compiler names.

The pages have no script. On the page of comparisons a radio button chooses the language beside Grizzly, and CSS shows it. `install.sh` is copied to the root, so the installer at the domain is the one of the version published.

The build fails when a link or the place inside a page does not exist, when a page asks anything of another server, when it says "open source" ([ADR-0056](../adr/0056-grizzly-is-source-available-and-does-not-call-itself-open-so.md)), when the first page, its style, its icon and its sky pass 100 KB, and when a published address is gone. After the release, `website.py --published` adds its pages to the list.

An outcome of a piece is `prints`, `compile`, `run, line`, `run`, `silent` or `varies`, the last for a program in C or C++ that in up to 40 runs did more than one thing. Rust is also run with its overflow checks on, and the page says both.

A push to `main` or `dev` publishes both: `main` at the root and `dev` under `/dev/`. The links between pages are relative, so the same files work in both places.

## Interfaces

Reads `bench/results/`, `bench/pairs/`, `bench/safety/`, `install.sh` and `docs/brand/`. The domain is in the Pages settings of the repository and in the DNS, which only the owner changes; a site that a workflow publishes needs no `CNAME` file.

## Decisions

- [ADR-0082](../adr/0082-the-site-is-built-around-the-book-from-files-the-project-alr.md): the site is built around the book, from files that something else checks, with no script.
- [ADR-0083](../adr/0083-the-repository-moves-to-the-organization-after-the-eighth-stage.md): the repository moves after the eighth stage, and the domain is the address that stays.
- [ADR-0049](../adr/0049-grizzly-is-a-general-systems-language-and-competes-head-on.md) and [ADR-0050](../adr/0050-every-claim-of-the-message-has-a-public-number.md): what the message says, and the public number behind each claim.
