#!/usr/bin/env python3
"""Check the pages of the book against its continuity sheet.

The sheet (docs/continuity.toml) says, for each chapter, what it assumes, the
terms it presents, what the book's project gains, the commands of the device
at its end and what it promises of later chapters. This tool reads the
Portuguese pages (docs/src) and reports where a revised page and the sheet
disagree, so that a page revised alone still agrees with the others. The
rules are in docs/architecture/book.md.

Commands:
    python docs/tools/continuity.py check           report every problem as
                                                    `file:line: what is wrong`,
                                                    and fail when there is one
    python docs/tools/continuity.py show <chapter>  what the other chapters
                                                    assume and promise of a
                                                    chapter: read it before
                                                    revising the chapter

A chapter the sheet does not mark as revised is counted and never an error.
"""

from __future__ import annotations

import argparse
import re
import sys
import tomllib
from dataclasses import dataclass
from pathlib import Path

import extract_cases

DOCS = Path(__file__).resolve().parent.parent
SHEET = "continuity.toml"
SUMMARY = "SUMMARY.md"
PROJECT_PAGE = "projeto.md"
GLOSSARY_PAGE = "glossario.md"

# The kind of a chapter, as the sheet and as the box of the page say it.
KINDS = {"practice": "prática", "concept": "conceito", "closing": "fechamento"}
# The lines the box of each kind has, in this order. "Termos." comes last,
# when the page uses a word of the project.
FORMS = {
    "practice": ["O projeto até aqui.", "Neste capítulo.", "Depois."],
    "concept": ["Explica a prática.", "Você precisa de:", "Neste capítulo.", "Depois."],
    "closing": ["Neste capítulo."],
}
TERMS_LINE = "Termos."
PIECES = ("aparelho", "protocolo", "condutor")
SHEET_KEYS = {"pages", "ordinary", "forms", "retired", "chapters"}
CHAPTER_KEYS = {"kind", "assumes", "presents", "programs", "commands", "promises", "revised", "other_senses"}
PROGRAM_KEYS = {"name", "piece", "study", "goes_to"}

CHAPTER_FILE = re.compile(r"ch(\d\d)-[\w-]+\.md")
ENTRY = re.compile(r"^(?P<indent>\s*)(?:[-*] )?\[(?P<title>.+)\]\((?P<file>[^()\s]+)\)\s*$")
NUMBERED = re.compile(r"(\d+)\. (.+)")
FENCE = re.compile(r"^\s*(`{3,}|~{3,})\s*([\w,]*)")
LINK = re.compile(r"\[([^\]]*)\]\(([^)\s]+)\)")
INLINE_CODE = re.compile(r"(`+)(?:(?!\1).)+\1")
HTML_TAG = re.compile(r"<[^>]+>")
HEADING_ID = re.compile(r"\{#([\w-]+)\}\s*$")
BOX_HEADER = re.compile(
    r"> \*\*Onde estamos\*\* · \[(?P<part>[^\]]+)\]\((?P<file>[^)\s]+)\) · "
    r"Capítulo (?P<number>\d+) de (?P<total>\d+) · (?P<kind>\w+)\s*$"
)
BOX_LABEL = re.compile(r"> \*\*(.+?)\*\*")
FOOTNOTE_MARK = re.compile(r"\[\^[^\]\s]+\](?!:)")
MAIN = re.compile(r"^void(?:!\w+(?:\.\w+)?)? main\(", re.MULTILINE)
# A page named in the text and not linked. "Capítulo 9 de 35" is the box, and
# "Capítulos 5 a 12" is a range, the subtitle of the page of a part. A number
# is read whole: "Capítulo 10 de 35" is not a mention of Chapter 1.
MENTIONS = [
    re.compile(r"Capítulos \d+(?:, \d+)*(?: e \d+)?(?!\d| a \d)"),
    re.compile(r"Capítulo \d+(?!\d| de \d)"),
    re.compile(r"Apêndices? [A-F]\b"),
    re.compile(r"Partes? (?:III|II|IV|I|V)\b"),
]
RANGE = re.compile(r"Capítulos \d+ a \d+")


@dataclass(frozen=True, order=True)
class Problem:
    file: str
    line: int
    text: str

    def __str__(self) -> str:
        return f"{self.file}:{self.line}: {self.text}"


@dataclass(frozen=True)
class Entry:
    """A line of the table of contents."""

    line: int
    nested: bool
    title: str
    file: str


@dataclass(frozen=True)
class Block:
    """A fenced block of a page: its language, the line of its fence, its
    lines and the mark that comes before it ("Não compila", "Gera trap")."""

    lang: str
    line: int
    body: tuple[str, ...]
    mark: str


@dataclass(frozen=True)
class Table:
    """A table of a page: the line and the cells of its heading, its rows as
    (line, cells), and the id of the section it is in."""

    line: int
    head: tuple[str, ...]
    rows: tuple[tuple[int, tuple[str, ...]], ...]
    section: str | None


@dataclass
class Page:
    name: str
    lines: list[str]
    fenced: list[bool]  # the lines of a fenced block, its fences included

    def text_lines(self):
        """(number, line) of every line outside the fenced blocks."""
        return [(i + 1, line) for i, line in enumerate(self.lines) if not self.fenced[i]]

    def title_line(self) -> int:
        return next((i + 1 for i, line in enumerate(self.lines) if line.startswith("# ")), 1)

    def box(self) -> list[tuple[int, str]]:
        """The quote right under the title: (number, line)."""
        at = self.title_line()
        while at < len(self.lines) and not self.lines[at].strip():
            at += 1
        found = []
        while at < len(self.lines) and self.lines[at].startswith(">"):
            found.append((at + 1, self.lines[at]))
            at += 1
        return found

    def ids(self) -> set[str]:
        """The fixed ids of the sections of the page."""
        return {
            match.group(1)
            for _, line in self.text_lines()
            if line.startswith("#") and (match := HEADING_ID.search(line))
        }

    def blocks(self) -> list[Block]:
        found: list[Block] = []
        mark, at = "", 0
        while at < len(self.lines):
            fence = FENCE.match(self.lines[at])
            if not fence:
                if self.lines[at].strip():
                    mark = self.lines[at].strip().strip("*")
                at += 1
                continue
            start, body = at, []
            at += 1
            while at < len(self.lines) and not self.lines[at].lstrip().startswith(fence.group(1)):
                body.append(self.lines[at])
                at += 1
            at += 1
            found.append(Block(fence.group(2), start + 1, tuple(body), mark))
            mark = ""
        return found

    def tables(self) -> list[Table]:
        found: list[Table] = []
        section: str | None = None
        lines = self.text_lines()
        at = 0
        while at < len(lines):
            number, line = lines[at]
            if line.startswith("#"):
                match = HEADING_ID.search(line)
                section = match.group(1) if match else None
            if not line.startswith("|"):
                at += 1
                continue
            rows = []
            while at < len(lines) and lines[at][1].startswith("|"):
                rows.append((lines[at][0], cells(lines[at][1])))
                at += 1
            if len(rows) >= 2:
                found.append(Table(rows[0][0], rows[0][1], tuple(rows[2:]), section))
        return found


@dataclass
class Chapter:
    number: int
    file: str
    title: str  # as its page says it, without the number
    line: int  # in the table of contents
    part: Entry | None
    sheet: dict

    @property
    def revised(self) -> bool:
        return self.sheet.get("revised") is True

    def programs(self) -> list[dict]:
        """Its programs that are of a piece of the project."""
        return [program for program in self.sheet.get("programs", []) if program.get("piece")]


@dataclass
class Book:
    docs: Path
    pages: dict[str, Page]
    entries: list[Entry]
    chapters: dict[int, Chapter]
    sheet: dict
    sheet_lines: list[str]

    def page_name(self, name: str) -> str:
        return f"{self.docs.name}/src/{name}"

    @property
    def sheet_name(self) -> str:
        return f"{self.docs.name}/{SHEET}"

    def sheet_line(self, pattern: str) -> int:
        """The line of the sheet that starts with `pattern`, or 1."""
        found = re.compile(pattern)
        return next((i + 1 for i, line in enumerate(self.sheet_lines) if found.match(line)), 1)

    def chapter_line(self, number: int | str) -> int:
        return self.sheet_line(rf"\[chapters\.{number}\]")

    def revised_pages(self) -> list[tuple[Page, Chapter | None]]:
        """The pages the check reads in full: the revised chapters, and the
        pages outside the chapters that the sheet names."""
        found: list[tuple[Page, Chapter | None]] = [
            (self.pages[chapter.file], chapter)
            for chapter in self.chapters.values()
            if chapter.revised and chapter.file in self.pages
        ]
        found += [(self.pages[name], None) for name in self.sheet.get("pages", []) if name in self.pages]
        return found


# --------------------------------------------------------------------------
# Reading
# --------------------------------------------------------------------------


def cells(line: str) -> tuple[str, ...]:
    return tuple(cell.strip() for cell in line.strip().strip("|").split("|"))


def read_page(path: Path) -> Page:
    lines = path.read_text(encoding="utf-8").split("\n")
    fenced: list[bool] = []
    open_fence: str | None = None
    for line in lines:
        fence = FENCE.match(line)
        if open_fence is None:
            open_fence = fence.group(1) if fence else None
            fenced.append(fence is not None)
        else:
            fenced.append(True)
            if line.lstrip().startswith(open_fence):
                open_fence = None
    return Page(path.name, lines, fenced)


def prose(line: str) -> str:
    """A line as a reader sees its words: without the code, the addresses of
    the links and the tags."""
    line = INLINE_CODE.sub(lambda match: " " * len(match.group(0)), line)
    line = LINK.sub(lambda match: match.group(1), line)
    return HTML_TAG.sub(" ", line)


def plural(word: str) -> str:
    """The usual plural of a Portuguese word."""
    if word.endswith("ão"):
        return word[:-2] + "ões"
    if word.endswith("al"):
        return word[:-2] + "ais"
    if word.endswith("el"):
        return word[:-2] + "eis"
    if word.endswith("m"):
        return word[:-1] + "ns"
    if word.endswith(("r", "z")):
        return word + "es"
    if word.endswith("s"):
        return word
    return word + "s"


def word_pattern(term: str, other_forms: list[str]) -> re.Pattern[str]:
    """`term` as whole words, in any case, in the singular, in the plural and
    in the other forms the sheet gives it. In a term of several words, the
    words up to the first "de" take the plural."""
    words = term.split(" ")
    stop = next((i for i, word in enumerate(words) if word in ("de", "da", "do")), len(words))
    many = " ".join([plural(word) for word in words[:stop]] + words[stop:])
    forms = sorted({term, many, *other_forms}, key=len, reverse=True)
    return re.compile(r"(?<![\w-])(?:" + "|".join(map(re.escape, forms)) + r")(?![\w-])", re.IGNORECASE)


def load(docs: Path = DOCS) -> tuple[Book | None, list[Problem]]:
    """Read the sheet, the table of contents and the pages. Returns the book
    and the problems of the sheet and of the table of contents; with a sheet
    that cannot be read there is no book."""
    sheet_name = f"{docs.name}/{SHEET}"
    path = docs / SHEET
    if not path.exists():
        return None, [Problem(sheet_name, 1, "the sheet is missing")]
    text = path.read_text(encoding="utf-8")
    try:
        sheet = tomllib.loads(text)
    except tomllib.TOMLDecodeError as error:
        at = re.search(r"at line (\d+)", str(error))
        return None, [Problem(sheet_name, int(at.group(1)) if at else 1, f"the sheet does not parse: {error}")]

    src = docs / "src"
    pages = {page.name: read_page(page) for page in sorted(src.glob("*.md")) if page.name != SUMMARY}
    book = Book(docs, pages, [], {}, sheet, text.split("\n"))
    problems = read_summary(book, src / SUMMARY)
    problems += check_sheet(book)
    return book, problems


def read_summary(book: Book, path: Path) -> list[Problem]:
    """The table of contents: its entries, its chapters and its problems."""
    problems: list[Problem] = []
    name = book.page_name(SUMMARY)
    if not path.exists():
        return [Problem(name, 1, "the table of contents is missing")]
    entries_of_sheet = book.sheet.get("chapters", {})
    part: Entry | None = None
    for at, line in enumerate(path.read_text(encoding="utf-8").split("\n"), 1):
        match = ENTRY.match(line)
        if not match:
            continue
        entry = Entry(at, bool(match.group("indent")), match.group("title"), match.group("file"))
        book.entries.append(entry)
        if not entry.nested:
            part = entry
        if entry.file not in book.pages:
            problems.append(Problem(name, at, f"{entry.file} does not exist"))
        file = CHAPTER_FILE.fullmatch(entry.file)
        if not file:
            continue
        number = int(file.group(1))
        typed = NUMBERED.fullmatch(entry.title)
        if typed is None:
            problems.append(Problem(name, at, f"the title of Chapter {number} does not start with its number"))
        elif int(typed.group(1)) != number:
            problems.append(Problem(name, at, f"the number typed is {typed.group(1)}, and the file is {entry.file}"))
        if not entry.nested:
            problems.append(Problem(name, at, f"Chapter {number} is outside a part"))
        of_sheet = entries_of_sheet.get(str(number))
        if of_sheet is None:
            problems.append(Problem(name, at, f"Chapter {number} has no entry in the sheet"))
        book.chapters[number] = Chapter(
            number,
            entry.file,
            typed.group(2) if typed else entry.title,
            at,
            part if entry.nested else None,
            of_sheet if isinstance(of_sheet, dict) else {},
        )
    return problems


def check_sheet(book: Book) -> list[Problem]:
    """What the sheet says that cannot be: a key it does not have, a chapter
    that does not exist, a page that is missing."""
    problems: list[Problem] = []
    sheet, name = book.sheet, book.sheet_name

    def wrong(line: int, text: str) -> None:
        problems.append(Problem(name, line, text))

    def chapter_number(value) -> int | None:
        return value if isinstance(value, int) and not isinstance(value, bool) and value in book.chapters else None

    for key in sorted(set(sheet) - SHEET_KEYS):
        wrong(book.sheet_line(rf"\[?{re.escape(key)}\b"), f"{key} is not a key of the sheet")
    for page in sheet.get("pages", []):
        if page not in book.pages:
            wrong(book.sheet_line("pages"), f"pages: {page} is not a page of the book")
    for word, entry in sheet.get("retired", {}).items():
        line = book.sheet_line(rf'"?{re.escape(word)}"?\s*=')
        if not isinstance(entry, dict) or not isinstance(entry.get("now"), str):
            wrong(line, f"[retired] {word}: it does not say what the book says now (now)")
            continue
        for page in entry.get("shown_in", []):
            if page not in book.pages:
                wrong(line, f"[retired] {word}: {page} is not a page of the book")

    presented: dict[str, int] = {}
    for key, entry in sheet.get("chapters", {}).items():
        at = book.chapter_line(key)
        where = f"[chapters.{key}]"
        if not key.isdigit() or int(key) not in book.chapters:
            wrong(at, f"{where} names no chapter of the table of contents")
            continue
        number = int(key)
        for other in sorted(set(entry) - CHAPTER_KEYS):
            wrong(at, f"{where}: {other} is not a key of a chapter")
        if entry.get("kind") not in KINDS:
            said = f'"{entry["kind"]}"' if "kind" in entry else "missing"
            wrong(at, f"{where}: kind is {said}; a chapter is a practice, a concept or a closing")
        for assumed in entry.get("assumes", []):
            if chapter_number(assumed) is None or assumed >= number:
                wrong(at, f"{where}: assumes Chapter {assumed}, which does not come before it")
        for promise in entry.get("promises", []):
            later = promise.get("chapter") if isinstance(promise, dict) else None
            if chapter_number(later) is None or later <= number:
                wrong(at, f"{where}: promises something of Chapter {later}, which does not come after it")
            elif not isinstance(promise.get("what"), str) or not promise["what"]:
                wrong(at, f"{where}: the promise of Chapter {later} does not say what")
        for program in entry.get("programs", []):
            if not isinstance(program, dict) or not isinstance(program.get("name"), str):
                wrong(at, f"{where}: a program has no name")
                continue
            for other in sorted(set(program) - PROGRAM_KEYS):
                wrong(at, f"{where}: {other} is not a key of a program")
            if "piece" in program and program["piece"] not in PIECES:
                wrong(at, f'{where}: the piece of {program["name"]} is "{program["piece"]}"; the pieces are {", ".join(PIECES)}')
            if "goes_to" in program and (chapter_number(program["goes_to"]) is None or program["goes_to"] <= number):
                wrong(at, f'{where}: the code of {program["name"]} goes to Chapter {program["goes_to"]}, which does not come after it')
        for term in entry.get("presents", []):
            if term in presented:
                wrong(at, f'"{term}" is presented by Chapter {presented[term]} and by Chapter {number}')
            presented.setdefault(term, number)
    return problems


# --------------------------------------------------------------------------
# The words of the book
# --------------------------------------------------------------------------


class Words:
    """The terms and the words of the project, as the checks look for them."""

    def __init__(self, book: Book):
        self.book = book
        self.ordinary = set(book.sheet.get("ordinary", []))
        self.forms = book.sheet.get("forms", {})
        self.retired = book.sheet.get("retired", {})
        self.presented = {
            term: chapter.number for chapter in book.chapters.values() for term in chapter.sheet.get("presents", [])
        }
        self._patterns: dict[str, re.Pattern[str]] = {}

    def pattern(self, term: str) -> re.Pattern[str]:
        if term not in self._patterns:
            self._patterns[term] = word_pattern(term, self.forms.get(term, []))
        return self._patterns[term]

    def uses(self, page: Page, term: str, skip: set[int] = frozenset()) -> list[int]:
        """The lines of `page`, outside its code, that have `term`."""
        pattern = self.pattern(term)
        return [number for number, line in page.text_lines() if number not in skip and pattern.search(prose(line))]

    def looked_for(self, term: str, chapter: Chapter | None) -> bool:
        """Whether a check looks for `term` on the page of `chapter`: not a
        word of everyday Portuguese, not code, and not a word the sheet says
        the page uses in another sense."""
        if term in self.ordinary or term.startswith("`"):
            return False
        return chapter is None or term not in chapter.sheet.get("other_senses", [])

    def of_project(self) -> list[str]:
        """The words of the project: the terms of its table of the glossary."""
        glossary = self.book.pages.get(GLOSSARY_PAGE)
        if glossary is None:
            return []
        return [term for table in term_tables(glossary) if table.section == "projeto" for _, term, _ in terms_of(table)]


def term_tables(page: Page) -> list[Table]:
    return [table for table in page.tables() if table.head and table.head[0] == "Termo"]


def terms_of(table: Table) -> list[tuple[int, str, str]]:
    """(line, term, meaning) of each row of a table of terms."""
    return [(line, row[0].strip("*"), row[1] if len(row) > 1 else "") for line, row in table.rows]


def chapters_linked(book: Book, text: str) -> list[int]:
    """The chapters `text` links to."""
    by_file = {chapter.file: chapter.number for chapter in book.chapters.values()}
    return [by_file[target.split("#")[0]] for _, target in LINK.findall(text) if target.split("#")[0] in by_file]


def code_spans(text: str) -> list[str]:
    return [match.group(0).strip("`") for match in INLINE_CODE.finditer(text)]


# --------------------------------------------------------------------------
# The checks
# --------------------------------------------------------------------------


def check_boxes(book: Book) -> list[Problem]:
    """2. A revised chapter opens with the box "Onde estamos", and the box
    says where the chapter is."""
    problems: list[Problem] = []
    total = len(book.chapters)
    for chapter in book.chapters.values():
        page = book.pages.get(chapter.file)
        if page is None or not chapter.revised:
            continue
        name = book.page_name(page.name)
        box = page.box()
        if not box:
            problems.append(Problem(name, page.title_line(), 'the page has no box "Onde estamos" under its title'))
            continue
        first, header = box[0]
        kind = chapter.sheet.get("kind")
        said = BOX_HEADER.match(header)
        if said is None:
            problems.append(Problem(name, first, "the first line of the box is not "
                                    "`**Onde estamos** · [the part](its page) · Capítulo N de T · prática, conceito or fechamento`"))
        else:
            part = chapter.part
            if part is not None and (said.group("part"), said.group("file")) != (part.title, part.file):
                problems.append(Problem(name, first, f'the box names "{said.group("part")}" ({said.group("file")}), '
                                        f'and the chapter is in "{part.title}" ({part.file})'))
            if int(said.group("number")) != chapter.number:
                problems.append(Problem(name, first, f'the box says Chapter {said.group("number")}, and this is Chapter {chapter.number}'))
            if int(said.group("total")) != total:
                problems.append(Problem(name, first, f'the box says the book has {said.group("total")} chapters, and it has {total}'))
            if kind in KINDS and said.group("kind") != KINDS[kind]:
                problems.append(Problem(name, first, f'the box says "{said.group("kind")}", and the sheet says the chapter '
                                        f'is a {kind} ("{KINDS[kind]}")'))
        form = FORMS.get(kind, [])
        labels = [(line, match.group(1)) for line, text in box[1:] if (match := BOX_LABEL.match(text))]
        for line, label in labels:
            if label not in form and label != TERMS_LINE:
                problems.append(Problem(name, line, f'"{label}" is not a line of the box of a {kind}: '
                                        f'its lines are {", ".join(form + [TERMS_LINE])}'))
        found = [label for _, label in labels]
        for label in form:
            if label not in found:
                problems.append(Problem(name, first, f'the box of a {kind} lacks the line "{label}"'))
        order = form + [TERMS_LINE]
        before: str | None = None
        for line, label in labels:
            if label not in order:
                continue
            if before is not None and order.index(label) < order.index(before):
                problems.append(Problem(name, line, f'the line "{label}" comes after "{before}": '
                                        f'the lines of the box of a {kind} are {", ".join(order)}, in this order'))
                break
            before = label
    return problems


def terms_line(page: Page) -> tuple[int, str] | None:
    """The line "Termos." of the box of a page."""
    for line, text in page.box():
        match = BOX_LABEL.match(text)
        if match and match.group(1) == TERMS_LINE:
            return line, text
    return None


def check_terms(book: Book, words: Words) -> list[Problem]:
    """3. A revised chapter does not use a term before the chapter that
    presents it without saying where it is explained, and its box explains
    the words of the project it uses."""
    problems: list[Problem] = []
    project = [word for word in words.of_project() if word not in words.retired]
    for chapter in book.chapters.values():
        page = book.pages.get(chapter.file)
        if page is None or not chapter.revised:
            continue
        name = book.page_name(page.name)
        explained = terms_line(page)
        in_box = prose(explained[1]) if explained else ""
        for term, presenter in words.presented.items():
            if presenter <= chapter.number or not words.looked_for(term, chapter) or term in project:
                continue
            uses = words.uses(page, term)
            if not uses or words.pattern(term).search(in_box):
                continue
            line = page.lines[uses[0] - 1]
            targets = [target for _, target in LINK.findall(line)]
            said_where = (
                FOOTNOTE_MARK.search(line)
                or any(target.split("#")[0] == GLOSSARY_PAGE for target in targets)
                or presenter in chapters_linked(book, line)
            )
            if not said_where:
                problems.append(Problem(name, uses[0], f'"{term}" is used before Chapter {presenter}, which presents it: '
                                        "at its first use, explain it in a footnote or link it to the glossary or to that chapter"))
        skip = {explained[0]} if explained else set()
        for word in project:
            if not words.looked_for(word, chapter) or words.presented.get(word) == chapter.number:
                continue
            uses = words.uses(page, word, skip)
            if uses and not words.pattern(word).search(in_box):
                problems.append(Problem(name, uses[0], f'"{word}" is a word of the project, and the box does not explain it: '
                                        f'say what it is in the line "{TERMS_LINE}" of the box'))
    return problems


def check_links(book: Book) -> list[Problem]:
    """4. In a revised page, a page that is named is linked, and a link goes
    to a page that exists and to a section with a fixed id."""
    problems: list[Problem] = []
    ids = {name: page.ids() for name, page in book.pages.items()}
    for page, _ in book.revised_pages():
        name = book.page_name(page.name)
        for number, line in page.text_lines():
            if not line.startswith("#"):
                bare = RANGE.sub("", INLINE_CODE.sub("", LINK.sub("", line)))
                taken: list[tuple[int, int]] = []
                for pattern in MENTIONS:
                    for match in pattern.finditer(bare):
                        if any(start <= match.start() < end for start, end in taken):
                            continue
                        taken.append(match.span())
                        problems.append(Problem(name, number, f'"{match.group(0)}" is not a link'))
            for _, target in LINK.findall(INLINE_CODE.sub("", line)):
                if re.match(r"[a-z][a-z0-9+.-]*:", target):
                    continue
                file, _, anchor = target.partition("#")
                if file and not file.endswith(".md"):
                    continue
                if file and file not in book.pages:
                    problems.append(Problem(name, number, f"the link to {target} points to a page that does not exist"))
                elif anchor and anchor not in ids[file or page.name]:
                    problems.append(Problem(name, number, f"the link to {target} points to a section with no fixed id: "
                                            f"write `{{#{anchor}}}` at the end of its heading"))
    return problems


def check_programs(book: Book) -> list[Problem]:
    """5. In a revised chapter, a program runs as it is shown, and what is
    refused or traps shows what the compiler or the program says."""
    problems: list[Problem] = []
    for chapter in book.chapters.values():
        page = book.pages.get(chapter.file)
        if page is None or not chapter.revised:
            continue
        name = book.page_name(page.name)
        blocks = page.blocks()
        for at, block in enumerate(blocks):
            if block.lang != "c,grizzly":
                continue
            code = "\n".join(block.body)
            # A `main` that uses what it does not define is a piece: it takes
            # the place of the `main` of the program the page is writing,
            # which has its import already.
            whole = MAIN.search(code) and not extract_cases.missing(code)
            if whole and "io." in code and "import std.io;" not in code:
                problems.append(Problem(name, block.line, "the program uses `io.` without `import std.io;`"))
            shown = blocks[at + 1] if at + 1 < len(blocks) and blocks[at + 1].lang == "console" else None
            if block.mark == "Não compila" and not (shown and any(line.startswith("error[") for line in shown.body)):
                problems.append(Problem(name, block.line, '"Não compila" without the message of the compiler after it'))
            if block.mark == "Gera trap" and not (shown and any(line.startswith("trap: ") for line in shown.body)):
                problems.append(Problem(name, block.line, '"Gera trap" without the trap after it'))
    return problems


def check_retired(book: Book, words: Words) -> list[Problem]:
    """6. A revised page does not have a word the book retired, and an older
    name is explained only while some page still uses it."""
    problems: list[Problem] = []
    for word, entry in words.retired.items():
        now = entry.get("now", "") if isinstance(entry, dict) else ""
        shown_in = entry.get("shown_in", []) if isinstance(entry, dict) else []
        for page, chapter in book.revised_pages():
            if page.name in shown_in or (chapter and word in chapter.sheet.get("other_senses", [])):
                continue
            for line in words.uses(page, word):
                problems.append(Problem(book.page_name(page.name), line,
                                        f'"{word}" is a word the book no longer uses: it says "{now}"'))
        if shown_in and not any(words.uses(page, word) for name, page in book.pages.items() if name not in shown_in):
            for shown in shown_in:
                uses = words.uses(book.pages[shown], word) if shown in book.pages else []
                if uses:
                    problems.append(Problem(book.page_name(shown), uses[0],
                                            f'"{word}" is still explained here, and no other page uses it any more: remove it'))
    return problems


def check_term_tables(book: Book, words: Words) -> list[Problem]:
    """7. The terms of the sheet are in the table of their part and in the
    glossary, and both say the same."""
    problems: list[Problem] = []
    glossary = book.pages.get(GLOSSARY_PAGE)
    glossary_name = book.page_name(GLOSSARY_PAGE)
    in_glossary: dict[str, tuple[int, str]] = {}
    of_language: list[tuple[int, str]] = []
    for table in term_tables(glossary) if glossary else []:
        for line, term, meaning in terms_of(table):
            in_glossary[term] = (line, meaning)
            if table.section == "linguagem":
                of_language.append((line, term))

    in_parts: dict[str, tuple[str, int, str]] = {}
    tables_of_parts: dict[str, Table | None] = {}
    for chapter in book.chapters.values():
        part = chapter.part
        if part is None or part.file in tables_of_parts or part.file not in book.pages:
            continue
        tables = term_tables(book.pages[part.file])
        tables_of_parts[part.file] = tables[0] if tables else None
        chapters_of_part = {other.number for other in book.chapters.values() if other.part == part}
        for line, term, meaning in terms_of(tables[0]) if tables else []:
            in_parts[term] = (part.file, line, meaning)
            if words.presented.get(term) not in chapters_of_part:
                problems.append(Problem(book.page_name(part.file), line,
                                        f'the term "{term}" is not presented by a chapter of this part in the sheet'))

    for term, number in words.presented.items():
        part = book.chapters[number].part
        if part is not None and part.file in tables_of_parts and in_parts.get(term, ("",))[0] != part.file:
            table = tables_of_parts[part.file]
            problems.append(Problem(book.page_name(part.file), table.line if table else 1,
                                    f'the term "{term}", of Chapter {number}, is not in the table of the terms of the part'))
        if term not in in_glossary:
            problems.append(Problem(glossary_name, 1, f'the term "{term}", of Chapter {number}, is not in the glossary'))
    for term, (file, line, meaning) in in_parts.items():
        if term in in_glossary and in_glossary[term][1] != meaning:
            problems.append(Problem(glossary_name, in_glossary[term][0],
                                    f'"{term}" does not say what the page of its part says ({file}:{line})'))
    for line, term in of_language:
        if term not in in_parts:
            problems.append(Problem(glossary_name, line, f'the term "{term}" is in the glossary and in the table of no part'))
    return problems


def check_project_page(book: Book) -> list[Problem]:
    """7. The programs and the commands of the page of the project are the
    ones of the sheet."""
    problems: list[Problem] = []
    with_programs = [chapter for chapter in book.chapters.values() if chapter.programs()]
    with_commands = [chapter for chapter in book.chapters.values() if "commands" in chapter.sheet]
    name = book.page_name(PROJECT_PAGE)
    page = book.pages.get(PROJECT_PAGE)
    if page is None:
        if with_programs or with_commands:
            problems.append(Problem(name, 1, "the page of the project is missing, and the sheet has programs and commands"))
        return problems
    by_file = {chapter.file: chapter for chapter in book.chapters.values()}

    def table_of(section: str, first: str) -> Table | None:
        """The table of a section whose first column has this heading."""
        return next((table for table in page.tables() if table.section == section and table.head[0] == first), None)

    def named(cell: str) -> list[Chapter]:
        return [by_file[target.split("#")[0]] for _, target in LINK.findall(cell) if target.split("#")[0] in by_file]

    practices = table_of("caminho", "Capítulo")
    if practices is None:
        if with_programs:
            problems.append(Problem(name, 1, "the page has no table of the practices: a table whose first column is "
                                    '"Capítulo", in a section with the id `caminho`'))
    else:
        rows: dict[int, tuple[int, tuple[str, ...]]] = {}
        for line, row in practices.rows:
            for chapter in named(row[0]):
                rows[chapter.number] = (line, row)
                if not chapter.programs():
                    problems.append(Problem(name, line, f"the row of Chapter {chapter.number} has no program in the sheet"))
        for chapter in with_programs:
            if chapter.number not in rows:
                problems.append(Problem(name, practices.line, f"Chapter {chapter.number} has programs in the sheet "
                                        "and no row in the table of the practices"))
                continue
            line, row = rows[chapter.number]
            row = row + ("",) * (4 - len(row))
            programs = chapter.programs()
            for program in programs:
                if program["name"] not in code_spans(row[2]):
                    problems.append(Problem(name, line, f'the program `{program["name"]}` of Chapter {chapter.number} is not in its row'))
            pieces = [piece for piece in PIECES if any(program["piece"] == piece for program in programs)]
            said = row[1].lower()
            agrees = said == "as três" if len(pieces) == 3 else all((piece in said) == (piece in pieces) for piece in PIECES)
            if not agrees:
                problems.append(Problem(name, line, f'the row of Chapter {chapter.number} says "{row[1]}", '
                                        f'and the sheet says {", ".join(pieces)}'))
            studies = [program for program in programs if program.get("study")]
            if len(studies) == len(programs) and row[3] != "Estudo":
                problems.append(Problem(name, line, f'the row of Chapter {chapter.number} does not say "Estudo", '
                                        "and the sheet says its program is a study"))
            elif studies and "estudo" not in row[3].lower():
                problems.append(Problem(name, line, f'the row of Chapter {chapter.number} does not say which program is a study '
                                        f'(`{studies[0]["name"]}` in the sheet)'))
            for program in programs:
                later = program.get("goes_to")
                if later is not None and later not in [other.number for other in named(row[3])]:
                    problems.append(Problem(name, line, f"the row of Chapter {chapter.number} does not link to Chapter {later}, "
                                            "where the sheet says its code goes"))

    commands = table_of("comandos", "Capítulos")
    if commands is None:
        if with_commands:
            problems.append(Problem(name, 1, "the page has no table of the commands: a table whose first column is "
                                    '"Capítulos", in a section with the id `comandos`'))
        return problems
    shown: dict[int, tuple[int, tuple[str, ...]]] = {}
    for line, row in commands.rows:
        for chapter in named(row[0]):
            shown[chapter.number] = (line, row)
            if "commands" not in chapter.sheet:
                problems.append(Problem(name, line, f"the row names Chapter {chapter.number}, which has no commands in the sheet"))
    for chapter in with_commands:
        if chapter.number not in shown:
            problems.append(Problem(name, commands.line, f"Chapter {chapter.number} has commands in the sheet "
                                    "and no row in the table of the commands"))
            continue
        line, row = shown[chapter.number]
        spans = code_spans(row[-1])
        for command in chapter.sheet["commands"]:
            if command not in spans:
                problems.append(Problem(name, line, f"the command `{command}` of Chapter {chapter.number} is not in its row"))
    return problems


def check(docs: Path = DOCS) -> list[Problem]:
    """Every problem of the book, in the order of its files and lines."""
    book, problems = load(docs)
    if book is None:
        return problems
    words = Words(book)
    problems += check_boxes(book)
    problems += check_terms(book, words)
    problems += check_links(book)
    problems += check_programs(book)
    problems += check_retired(book, words)
    problems += check_term_tables(book, words)
    problems += check_project_page(book)
    return sorted(set(problems))


def not_revised(book: Book) -> list[int]:
    return sorted(chapter.number for chapter in book.chapters.values() if not chapter.revised)


# --------------------------------------------------------------------------
# What is read before revising a chapter
# --------------------------------------------------------------------------


def show(book: Book, number: int) -> str:
    """What the sheet says of a chapter, and what the other chapters assume
    and promise of it."""
    chapter = book.chapters[number]
    sheet = chapter.sheet
    part = chapter.part.title if chapter.part else "no part"
    state = "revised" if chapter.revised else "not revised"
    lines = [f'Chapter {number}: {chapter.title} ({sheet.get("kind", "?")}, {part}), {state}']

    def listed(numbers) -> str:
        return ", ".join(f"Chapter {other}" for other in numbers) or "nothing"

    lines.append(f'assumes: {listed(sheet.get("assumes", []))}')
    lines.append(f'presents: {", ".join(sheet.get("presents", [])) or "nothing"}')
    for program in sheet.get("programs", []):
        fate = "a study" if program.get("study") else f'goes to Chapter {program["goes_to"]}' if "goes_to" in program else "stays"
        lines.append(f'writes: {program["name"]} ({program.get("piece", "no piece of the project")}; {fate})')
    for promise in sheet.get("promises", []):
        lines.append(f'promises of Chapter {promise["chapter"]}: {promise["what"]}')
    last = max((other for other in book.chapters.values() if other.number <= number and "commands" in other.sheet),
               key=lambda other: other.number, default=None)
    if last is not None:
        commands = ", ".join(last.sheet["commands"]) or "any text"
        lines.append(f"the commands of the device at its end: {commands} (Chapter {last.number})")
    lines.append("")
    for other in book.chapters.values():
        for promise in other.sheet.get("promises", []):
            if promise.get("chapter") == number:
                lines.append(f'Chapter {other.number} promises: {promise["what"]}')
        for program in other.sheet.get("programs", []):
            if program.get("goes_to") == number:
                lines.append(f'the code of {program["name"]}, of Chapter {other.number}, comes here')
    later = [other.number for other in book.chapters.values() if number in other.sheet.get("assumes", [])]
    lines.append(f"assumed by: {listed(later)}")
    words = Words(book)
    ahead = sorted((presenter, term) for term, presenter in words.presented.items()
                   if presenter > number and words.looked_for(term, chapter))
    if ahead:
        lines.append("presented later, so not used here without saying where: "
                     + ", ".join(f"{term} ({presenter})" for presenter, term in ahead))
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--docs", type=Path, default=DOCS, help=argparse.SUPPRESS)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("check", help="report every problem and fail when there is one").add_argument(
        "--docs", type=Path, default=argparse.SUPPRESS, help=argparse.SUPPRESS)
    shown = commands.add_parser("show", help="what the other chapters assume and promise of a chapter")
    shown.add_argument("chapter", type=int)
    shown.add_argument("--docs", type=Path, default=argparse.SUPPRESS, help=argparse.SUPPRESS)
    args = parser.parse_args(argv)

    if args.command == "show":
        book, problems = load(args.docs)
        if book is None or args.chapter not in book.chapters:
            for problem in problems:
                print(problem)
            print(f"error: the book has no Chapter {args.chapter}", file=sys.stderr)
            return 1
        print(show(book, args.chapter))
        return 0

    problems = check(args.docs)
    for problem in problems:
        print(problem)
    book, _ = load(args.docs)
    if book is not None:
        waiting = not_revised(book)
        total = len(book.chapters)
        print(f"{total - len(waiting)} of {total} chapters are revised"
              + (f"; not revised yet, and not checked: {', '.join(map(str, waiting))}" if waiting else ""))
    if problems:
        print(f"{len(problems)} problem{'s' if len(problems) != 1 else ''}: the pages and the sheet do not agree")
        return 1
    print("the pages and the sheet agree")
    return 0


if __name__ == "__main__":
    sys.exit(main())
