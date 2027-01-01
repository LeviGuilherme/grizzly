"""Writes the skill for writing Grizzly (IMP-047, research.md R8 of
specs/020-diagnostics-and-tools) from the book.

    python docs/tools/skill.py [--check]

editors/skill/grizzly/ is a skill in the open SKILL.md format: SKILL.md,
with what the language is, the commands and the loop of check, fix and test,
and references/ with the pages of the book a program is written from, in
English from docs/po/en.po: the summary of each chapter, Chapter 34 (the
command) and the appendices (words, operators, errors, attributes, the
grammar and the differences from C). The strings inside the examples are
translated the way the English book translates them. --check writes nothing
and exits with 1 when a file is not what this script would write.
"""

import argparse
import os
import re
import sys
from collections import namedtuple

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import code_i18n  # noqa: E402
import explain  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
BOOK = os.path.join(ROOT, "docs", "src")
OUT = os.path.join(ROOT, "editors", "skill", "grizzly")

# reference file -> page of the book
PAGES = {
    "command.md": "ch34-comando.md",
    "words.md": "ap-a-palavras.md",
    "operators.md": "ap-b-operadores.md",
    "errors.md": "ap-c-erros.md",
    "attributes.md": "ap-d-atributos.md",
    "grammar.md": "ap-e-gramatica.md",
    "from-c.md": "ap-f-vindo-do-c.md",
}

Entry = namedtuple("Entry", "msgid msgstr")
LINK = re.compile(r"\[([^\]]+)\]\(([^)\s]+)\)")
SEPARATOR = re.compile(r"^\|[\s|:-]+\|$")
BLOCK = re.compile(r"^(\s*)(#+ |- |\d+\. |> )(.*)$")
CHAPTER = re.compile(r"^\s*- \[(?:\d+\. )?(.+)\]\((ch(\d+)-[^)]+)\)$", re.M)
# A heading may end with its fixed id, which is not part of its text.
FIXED_ID = re.compile(r"^(.*?)( \{#[\w-]+\})$")
SUMMARY_HEADING = re.compile(r"\n## Resumo(?: \{#[\w-]+\})?\n")


class Missing(Exception):
    pass


class Book:
    def __init__(self, english=None):
        """The book in English: the catalog of docs/po/en.po and the strings
        of its programs, or `english`, a small catalog of Portuguese ->
        English with no strings of programs (the tests give one)."""
        if english is None:
            self.en = explain.catalog()
            entries = [Entry(k, v) for k, v in self.en.items()]
            self.strings = code_i18n.literal_map(entries)
            self.lines = code_i18n.load_lines("en")
        else:
            self.en, self.strings, self.lines = english, {}, {}
        self.pages = {page: target for target, page in PAGES.items()}

    def text(self, source, page):
        """One block of prose in English."""
        stripped = source.strip()
        if not stripped or not re.search(r"[A-Za-zÀ-ÿ]", stripped):
            return source
        if stripped not in self.en:
            raise Missing(f"{page}: no English for: {stripped[:80]}")
        return self.links(self.en[stripped])

    def links(self, text):
        """A link to another page of the skill stays; one to the rest of the
        book becomes its text."""
        def keep(m):
            target = m.group(2).split("#")[0]
            if target in self.pages:
                return f"[{m.group(1)}]({self.pages[target]})"
            if target.startswith("../spec/"):
                # Beside the book on the site, and not in the skill.
                return f"[{m.group(1)}](https://leviguilherme.github.io/grizzly/{target[3:]})"
            if target.endswith(".md") or target.startswith("images/"):
                return m.group(1)
            return m.group(0)
        return LINK.sub(keep, text)

    def cells(self, row, page):
        parts = re.split(r"(?<!\\)\|", row.strip())[1:-1]
        return "| " + " | ".join(self.text(c, page).strip() for c in parts) + " |"

    def page(self, name, lines=None):
        """A page of the book (or some of its lines) in English."""
        if lines is None:
            with open(os.path.join(BOOK, name), encoding="utf-8") as f:
                lines = without_box(f.read().split("\n"))
        text = code_i18n.rewrite_markdown("\n".join(lines), self.strings, self.lines)
        out = []
        fence = None
        for line in text.split("\n"):
            m = code_i18n.FENCE.match(line)
            if fence is None and m:
                fence = m.group(2)
                out.append(line)
                continue
            if fence is not None:
                if line.strip().startswith(fence):
                    fence = None
                    out.append(line)
                elif m is None and code_i18n.literal_content(line) is None:
                    out.append(code_i18n.replace_strings(line, self.strings)[0])
                else:
                    out.append(line)
                continue
            if line.lstrip().startswith("<") or line.lstrip().startswith("!["):
                continue
            m = BLOCK.match(line)
            if m:
                words, fixed_id = m.group(3), ""
                heading = FIXED_ID.match(words) if m.group(2).startswith("#") else None
                if heading:
                    words, fixed_id = heading.groups()
                out.append(m.group(1) + m.group(2) + self.text(words, name) + fixed_id)
            elif line.startswith("|"):
                out.append(line if SEPARATOR.match(line) else self.cells(line, name))
            else:
                out.append(self.text(line, name))
        return "\n".join(out).strip() + "\n"


def without_box(lines):
    """The lines of a page without the box `Onde estamos` under its title,
    which says where the reader is in the book."""
    start = next((i for i, line in enumerate(lines) if line.strip() and not line.startswith("# ")), None)
    if start is None or not lines[start].startswith("> **Onde estamos**"):
        return lines
    end = start
    while end < len(lines) and lines[end].startswith(">"):
        end += 1
    return lines[:start] + lines[end + 1:]


def chapters():
    """(number, page, title) of each chapter, from SUMMARY.md, where a
    chapter is listed under its part with its number typed before its title.
    The title is the one of the page, without the number."""
    with open(os.path.join(BOOK, "SUMMARY.md"), encoding="utf-8") as f:
        found = CHAPTER.findall(f.read())
    if not found:
        raise Missing("SUMMARY.md: no chapter is listed")
    return [(int(num), page, title) for title, page, num in found]


def summary_of(page):
    """The lines of the chapter's `## Resumo` list."""
    with open(os.path.join(BOOK, page), encoding="utf-8") as f:
        text = f.read()
    part = SUMMARY_HEADING.split(text, 1)
    if len(part) < 2:
        return None
    body = part[1].split("\n## ", 1)[0].strip("\n").split("\n")
    items = []
    for line in body:
        if line.startswith("- ") or (items and line.startswith("  ")):
            items.append(line)
        elif items and not line.strip():
            break
    return items


def summaries(book):
    parts = ["# What each chapter teaches",
             "",
             "The summary at the end of each chapter of *The Grizzly Language* that has one.",
             ""]
    for num, page, title in chapters():
        items = summary_of(page)
        if not items:
            continue
        parts.append(f"## Chapter {num}: {book.text(title, 'SUMMARY.md')}")
        parts.append("")
        parts.append(book.page(page, items).rstrip("\n"))
        parts.append("")
    return "\n".join(parts)


def subcommands(book):
    """The table of subcommands of Chapter 34, in English."""
    with open(os.path.join(BOOK, "ch34-comando.md"), encoding="utf-8") as f:
        text = f.read()
    start = text.index("| Subcomando |")
    table = text[start:].split("\n\n", 1)[0].split("\n")
    return book.page("ch34-comando.md", table).rstrip("\n")


SKILL = """---
name: grizzly
description: Write, check, fix and test programs in Grizzly, the C-like systems language as fast and light as C and as safe and robust as Rust (.grz files, grizzly.toml packages, the grizzly command). Use when a task reads, writes or changes Grizzly code or runs the grizzly command.
---

# Grizzly

Generated from the book *The Grizzly Language* by `docs/tools/skill.py`; do not edit by hand.

Grizzly looks like C: braces, semicolons, the type before the name, `if`, `while`, `for` and `switch`. The compiler checks what C leaves to the programmer: every value has one owner, a reference never outlives what it points to, an index outside a slice and an integer that overflows stop the program with a trap that names the file and the line, and a failure the program expects is a value of type `T!E` that must be handled. There is no undefined behaviour and no `null`: an optional is `T?`. The compiler translates the program to C11 and calls a C compiler.

## The loop

1. Write the code. Before writing a construct you have not used, read its rule in `references/` (the summaries say which chapter teaches what).
2. `grizzly check --format json` checks the program without building it. Each line on stderr is one diagnostic as JSON, with its code (`E0205`), file, line and column, and the edits that fix it when the compiler knows them.
3. `grizzly help <code>` explains a code, with a program that fails and the same program fixed. `references/errors.md` lists every code.
4. `grizzly fix` applies the edits the diagnostics carry (`--dry-run` only counts them); then check again.
5. `grizzly test` runs the `@test` functions and the examples in the documentation comments; `grizzly run` builds and runs the program.
6. `grizzly fmt` gives the code the book's layout.
7. `grizzly check --traps` lists the places where the program can still stop with a trap: a check the compiler could not prove. Each one is a proof the code can make, such as a test of the length before an index, or a trap to accept.

## The commands

`grizzly <subcommand> [package or file]`. With no argument, the package of the current folder; a `.grz` file is a program of one file with no `grizzly.toml`.

{subcommands}

## References

| File | What it holds |
| --- | --- |
| `references/summaries.md` | What each chapter of the book teaches |
| `references/command.md` | The `grizzly` command, its options and the project file |
| `references/words.md` | The keywords, the basic types and the built-in functions |
| `references/operators.md` | The operators and their precedence |
| `references/errors.md` | Every error code and trap |
| `references/attributes.md` | The attributes, such as `@test` |
| `references/grammar.md` | The grammar of the language |
| `references/from-c.md` | What changes for code that comes from C |
"""


def render():
    book = Book()
    files = {"SKILL.md": SKILL.format(subcommands=subcommands(book))}
    files["references/summaries.md"] = summaries(book)
    for target, page in PAGES.items():
        files[f"references/{target}"] = book.page(page)
    return files


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    try:
        files = render()
    except Missing as error:
        print(error)
        return 1
    stale = []
    for name, text in files.items():
        path = os.path.join(OUT, name)
        current = None
        if os.path.exists(path):
            with open(path, encoding="utf-8") as f:
                current = f.read()
        if current == text:
            continue
        stale.append(name)
        if not args.check:
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "w", encoding="utf-8", newline="\n") as f:
                f.write(text)
    present = set()
    for dirpath, _, names in os.walk(OUT):
        for n in names:
            present.add(os.path.relpath(os.path.join(dirpath, n), OUT).replace(os.sep, "/"))
    extra = sorted(present - set(files))
    if args.check:
        for name in stale:
            print(f"editors/skill/grizzly/{name} is not current: run python docs/tools/skill.py")
        for name in extra:
            print(f"editors/skill/grizzly/{name} is not written by docs/tools/skill.py")
        return 1 if stale or extra else 0
    for name in extra:
        os.remove(os.path.join(OUT, name))
    print(f"skill written: {len(files)} files, {len(stale)} changed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
