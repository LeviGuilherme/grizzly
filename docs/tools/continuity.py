#!/usr/bin/env python3
"""Check the pages of the book against its continuity sheet.

The sheet (docs/continuity.toml) says, for each chapter, what it assumes, the
terms it presents, what the book's project gains, the commands of the device
at its end and what it promises of later chapters. This tool reads the
Portuguese pages (docs/src) and reports where a page and the sheet disagree,
so that a page revised alone still agrees with the others. Every chapter has
its box, explains the words it uses early and leaves out the words the book
retired; the links and the programs are read only in the chapters the sheet
marks as revised. The rules are in docs/architecture/book.md.

Commands:
    python docs/tools/continuity.py check           report every problem as
                                                    `file:line: what is wrong`,
                                                    and fail when there is one
    python docs/tools/continuity.py show <chapter>  what the other chapters
                                                    assume and promise of a
                                                    chapter: read it before
                                                    revising the chapter

A chapter the sheet does not mark as revised is counted, and that is no error.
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
RETIRED_KEYS = {"now", "shown_in", "waiting"}
PROMISE_KEYS = {"chapter", "what"}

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
# The module `io` in a program: not the end of another name, as in `radio.`.
USES_IO = re.compile(r"(?<![\w.])io\.")
# What a mark promises of the output: how one of its lines starts, and what
# a problem calls it.
MARKS = {"Não compila": ("error[", "the message of the compiler"), "Gera trap": ("trap: ", "the trap")}
# A mark goes alone in its line, in bold, right before the block of the
# program or of the output it marks: the extractor of cases reads it only
# there. MARKED is what such a block opens with, and DRESS is what a line may
# have before a mark that is written in a list or in a quote.
MARKED = re.compile(r"```(?:c,grizzly|console)\s*$")
DRESS = re.compile(r"^\s*(?:>\s*)*(?:[-*+] +|\d+[.)] +)?")
# A word the line "Termos." explains is in italics there, alone or in bold
# too, with asterisks or with underscores.
ITALIC = re.compile(
    r"(?<![*\w])(\*\*\*|\*)(?!\*)([^*]+)\1(?![*\w])"
    r"|(?<![_\w])(___|_)(?!_)([^_]+)\3(?![_\w])"
)
# A page named in the text and not linked. "Capítulo 9 de 35" is the box. A
# number is read whole: "Capítulo 10 de 35" is not a mention of Chapter 1. In
# "Capítulos [5](a) e 6" each number is a mention of its own: what a link
# shows stays in the line between the two marks of LINKED when it is a
# number, a letter or a Roman number, and nothing stays of any other link.
# "Capítulos 5 a 12" is a range, as in the subtitle of the page of a part:
# its ends are both links or both plain.
LINKED = ("\x00", "\x01")
PLACE = re.compile(r"\d+|[A-Z]|[IVX]+")


@dataclass(frozen=True)
class Named:
    """How the text names a kind of page: one, several and a range."""

    what: str  # a number, a letter or a Roman number
    several: re.Pattern[str]
    one: re.Pattern[str]
    range: re.Pattern[str]

    @classmethod
    def of(cls, singular: str, plural: str, what: str, unless: str = "") -> "Named":
        each = rf"(?:{LINKED[0]}{what}{LINKED[1]}|{what}(?!\w))"
        return cls(
            what,
            re.compile(rf"{plural} {each}(?:, {each})*(?: e {each})?"),
            re.compile(rf"{singular} {what}(?!\w{unless})"),
            re.compile(rf"{plural} ({each}) a ({each})"),
        )

    def loose(self, said: str) -> list[str]:
        """What `said` names that is not a link."""
        return re.findall(rf"(?<![{LINKED[0]}\w]){self.what}(?![{LINKED[1]}\w])", said.partition(" ")[2])


MENTIONS = (
    Named.of("Capítulo", "Capítulos", r"\d+", r"| de \d"),
    Named.of("Apêndice", "Apêndices", r"[A-Z]"),
    Named.of("Parte", "Partes", r"[IVX]+"),
)
# A link whose text names a page by its number or letter goes to that page.
# A number alone names a chapter only in a link to a chapter.
NAMES_CHAPTER = re.compile(r"Capítulo (\d+)(?!\w)")
NAMES_APPENDIX = re.compile(r"Apêndice ([A-Z])(?!\w)")
NAMES_PART = re.compile(r"Parte ([IVX]+)(?!\w)")
NO_SUCH_PAGE = ""  # what a text names when the book has no such page
ROMAN = {"I": 1, "II": 2, "III": 3, "IV": 4, "V": 5}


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
        return self.sheet_line(rf'\[chapters\."?{re.escape(str(number))}"?\]')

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


def read_page(name: str, text: str) -> Page:
    lines = text.split("\n")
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
    return Page(name, lines, fenced)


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
    and the problems of the sheet and of the table of contents. There is no
    book when the sheet cannot be read, when it holds something else where
    the checks expect a list, a table or a name, or when the table of
    contents is missing: nothing else can be compared then."""
    sheet_name = f"{docs.name}/{SHEET}"
    path = docs / SHEET
    if not path.exists():
        return None, [Problem(sheet_name, 1, "the sheet is missing")]
    try:
        text = path.read_text(encoding="utf-8")
    except UnicodeDecodeError:
        return None, [Problem(sheet_name, 1, "the sheet is not written in UTF-8")]
    try:
        sheet = tomllib.loads(text)
    except tomllib.TOMLDecodeError as error:
        at = re.search(r"at line (\d+)", str(error))
        return None, [Problem(sheet_name, int(at.group(1)) if at else 1, f"the sheet does not parse: {error}")]

    src = docs / "src"
    read: dict[str, str] = {}
    problems: list[Problem] = []
    for page in sorted(src.glob("*.md")):
        try:
            read[page.name] = page.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            problems.append(Problem(f"{docs.name}/src/{page.name}", 1, "the page is not written in UTF-8"))
    if problems:
        return None, problems
    summary = read.pop(SUMMARY, None)
    pages = {name: read_page(name, content) for name, content in read.items()}
    book = Book(docs, pages, [], {}, sheet, text.split("\n"))
    problems = check_form(book)
    if problems:
        return None, problems
    if summary is None:
        return None, [Problem(book.page_name(SUMMARY), 1, "the table of contents is missing")]
    problems = read_summary(book, summary)
    problems += check_sheet(book)
    return book, problems


def says_something(value) -> bool:
    """Whether `value` is a text that says something."""
    return isinstance(value, str) and bool(value.strip())


def texts(value) -> bool:
    """Whether `value` is a list of texts, each saying something."""
    return isinstance(value, list) and all(says_something(item) for item in value)


def whole_number(value) -> bool:
    return isinstance(value, int) and not isinstance(value, bool)


def check_form(book: Book) -> list[Problem]:
    """What the sheet holds in the place of what the checks read: a word where
    a list is expected, a program with no name, a promise that does not say of
    which chapter. A sheet with one of these is not read any further."""
    problems: list[Problem] = []
    sheet, name = book.sheet, book.sheet_name

    def wrong(line: int, text: str) -> None:
        problems.append(Problem(name, line, text))

    def key_line(key: str) -> int:
        return book.sheet_line(rf"\[?{re.escape(key)}\b")

    def word_line(word: str) -> int:
        return book.sheet_line(rf'"?{re.escape(word)}"?\s*=')

    for key, what in (("pages", "names of pages"), ("ordinary", "words")):
        if not texts(sheet.get(key, [])):
            wrong(key_line(key), f"{key} is not a list of {what}")
    forms = sheet.get("forms", {})
    if not isinstance(forms, dict):
        wrong(key_line("forms"), "forms is not a table of the forms of each word")
    else:
        for word, other in forms.items():
            if not says_something(word):
                wrong(key_line("forms"), "[forms] has a word with no letters")
            elif not texts(other):
                wrong(word_line(word), f"[forms] {word}: not a list of the forms of the word")
    retired = sheet.get("retired", {})
    if not isinstance(retired, dict):
        wrong(key_line("retired"), "retired is not a table of words")
    else:
        for word, entry in retired.items():
            if not says_something(word):
                wrong(key_line("retired"), "[retired] has a word with no letters")
            elif not isinstance(entry, dict) or not says_something(entry.get("now")):
                wrong(word_line(word), f"[retired] {word}: it does not say what the book says now (now)")
            else:
                for key in ("shown_in", "waiting"):
                    if not texts(entry.get(key, [])):
                        wrong(word_line(word), f"[retired] {word}: {key} is not a list of names of pages")
    chapters = sheet.get("chapters", {})
    if not isinstance(chapters, dict):
        wrong(key_line("chapters"), "chapters is not a table of chapters")
        return problems
    for key, entry in chapters.items():
        at, where = book.chapter_line(key), f"[chapters.{key}]"
        if not isinstance(entry, dict):
            wrong(at, f"{where} is not a table")
            continue
        if not isinstance(entry.get("kind", ""), str):
            wrong(at, f"{where}: kind is not a word")
        if not isinstance(entry.get("revised", False), bool):
            wrong(at, f"{where}: revised is not true or false")
        assumes = entry.get("assumes", [])
        if not isinstance(assumes, list) or not all(whole_number(number) for number in assumes):
            wrong(at, f"{where}: assumes is not a list of numbers of chapters")
        for other, what in (("presents", "terms"), ("commands", "commands"), ("other_senses", "words")):
            if not texts(entry.get(other, [])):
                wrong(at, f"{where}: {other} is not a list of {what}")
        programs = entry.get("programs", [])
        if not isinstance(programs, list):
            wrong(at, f"{where}: programs is not a list of programs")
            programs = []
        for program in programs:
            if not isinstance(program, dict) or not says_something(program.get("name")):
                wrong(at, f"{where}: a program has no name")
                continue
            if "goes_to" in program and not whole_number(program["goes_to"]):
                wrong(at, f'{where}: goes_to of {program["name"]} is not the number of a chapter')
            if not isinstance(program.get("piece", ""), str):
                wrong(at, f'{where}: the piece of {program["name"]} is not a word')
            if not isinstance(program.get("study", False), bool):
                wrong(at, f'{where}: study of {program["name"]} is not true or false')
        promises = entry.get("promises", [])
        if not isinstance(promises, list):
            wrong(at, f"{where}: promises is not a list of promises")
            promises = []
        for promise in promises:
            if not isinstance(promise, dict) or not whole_number(promise.get("chapter")):
                wrong(at, f"{where}: a promise does not say of which chapter (chapter)")
            elif not says_something(promise.get("what")):
                wrong(at, f'{where}: the promise of Chapter {promise["chapter"]} does not say what')
    return problems


def read_summary(book: Book, text: str) -> list[Problem]:
    """The table of contents: its entries, its chapters and its problems."""
    problems: list[Problem] = []
    name = book.page_name(SUMMARY)
    entries_of_sheet = book.sheet.get("chapters", {})
    part: Entry | None = None
    for at, line in enumerate(text.split("\n"), 1):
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
            of_sheet or {},
        )
    return problems


def check_sheet(book: Book) -> list[Problem]:
    """What the sheet says that cannot be: a key it does not have, a chapter
    that does not exist, a page that is missing. Its form is right by now
    (`check_form`)."""
    problems: list[Problem] = []
    sheet, name = book.sheet, book.sheet_name

    def wrong(line: int, text: str) -> None:
        problems.append(Problem(name, line, text))

    def chapter_number(value) -> int | None:
        return value if whole_number(value) and value in book.chapters else None

    for key in sorted(set(sheet) - SHEET_KEYS):
        wrong(book.sheet_line(rf"\[?{re.escape(key)}\b"), f"{key} is not a key of the sheet")
    for page in sheet.get("pages", []):
        if page not in book.pages:
            wrong(book.sheet_line("pages"), f"pages: {page} is not a page of the book")
    for word, entry in sheet.get("retired", {}).items():
        line = book.sheet_line(rf'"?{re.escape(word)}"?\s*=')
        for other in sorted(set(entry) - RETIRED_KEYS):
            wrong(line, f"[retired] {word}: {other} is not a key of a word the book retired")
        for page in entry.get("shown_in", []) + entry.get("waiting", []):
            if page not in book.pages:
                wrong(line, f"[retired] {word}: {page} is not a page of the book")

    presented: dict[str, int] = {}
    for key, entry in sheet.get("chapters", {}).items():
        at = book.chapter_line(key)
        where = f"[chapters.{key}]"
        if not re.fullmatch(r"[1-9][0-9]*", key) or int(key) not in book.chapters:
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
            for other in sorted(set(promise) - PROMISE_KEYS):
                wrong(at, f"{where}: {other} is not a key of a promise")
            later = promise["chapter"]
            if chapter_number(later) is None or later <= number:
                wrong(at, f"{where}: promises something of Chapter {later}, which does not come after it")
        for program in entry.get("programs", []):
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

    def uses(self, page: Page, term: str) -> list[int]:
        """The lines of `page`, outside its code, that have `term`."""
        pattern = self.pattern(term)
        return [number for number, line in page.text_lines() if pattern.search(prose(line))]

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
        return [term for table in term_tables(glossary) if table.section == "projeto" for _, term, _, _ in terms_of(table)]


def term_tables(page: Page) -> list[Table]:
    return [table for table in page.tables() if table.head and table.head[0] == "Termo"]


def terms_of(table: Table) -> list[tuple[int, str, str, str]]:
    """(line, term, meaning, where it is explained) of each row of a table of
    terms."""
    return [(line, row[0].strip("*"), row[1] if len(row) > 1 else "", row[2] if len(row) > 2 else "")
            for line, row in table.rows]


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
    """2. Every chapter opens with the box "Onde estamos", and the box says
    where the chapter is and, in a practice, what becomes of its code."""
    problems: list[Problem] = []
    total = len(book.chapters)
    for chapter in book.chapters.values():
        page = book.pages.get(chapter.file)
        if page is None:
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
        problems += [Problem(name, first, text) for text in fate_of_the_code(book, chapter, box)]
    return problems


def fate_of_the_code(book: Book, chapter: Chapter, box: list[tuple[int, str]]) -> list[str]:
    """What the box of a practice does not say of the code of its programs,
    against the sheet: that a program is a study, or the chapter that takes
    its code up."""
    text = "\n".join(line for _, line in box)
    linked = chapters_linked(book, text)
    found: list[str] = []
    programs = chapter.programs()
    if any(program.get("study") for program in programs) != bool(re.search(r"\bé um estudo\b", text)):
        found.append('the sheet has a program that is a study, and the box does not say "é um estudo"'
                     if any(program.get("study") for program in programs)
                     else 'the box says "é um estudo", and the sheet has no program that is a study')
    for program in programs:
        later = program.get("goes_to")
        if later is not None and later not in linked:
            found.append(f'the code of `{program["name"]}` goes to Chapter {later} in the sheet, and the box does not link to it')
    return found


def terms_line(page: Page) -> tuple[int, str] | None:
    """The line "Termos." of the box of a page."""
    for line, text in page.box():
        match = BOX_LABEL.match(text)
        if match and match.group(1) == TERMS_LINE:
            return line, text
    return None


def explained_in(line: str) -> str:
    """The words the line "Termos." of a box explains: the ones it writes in
    italics. A word the line only uses, to say what another one is, is not
    explained by it."""
    return " · ".join(match.group(2) or match.group(4) for match in ITALIC.finditer(prose(line)))


def check_terms(book: Book, words: Words) -> list[Problem]:
    """3. A chapter does not use a term before the chapter that
    presents it without saying where it is explained, and its box explains
    the words of the project it uses."""
    problems: list[Problem] = []
    project = [word for word in words.of_project() if word not in words.retired]
    for chapter in book.chapters.values():
        page = book.pages.get(chapter.file)
        if page is None:
            continue
        name = book.page_name(page.name)
        explained = terms_line(page)
        in_box = explained_in(explained[1]) if explained else ""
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
                                        "explain it in the box, or at its first use in a footnote or with a link to the glossary or to that chapter"))
        for word in project:
            if not words.looked_for(word, chapter) or words.presented.get(word) == chapter.number:
                continue
            uses = words.uses(page, word)
            if uses and not words.pattern(word).search(in_box):
                problems.append(Problem(name, uses[0], f'"{word}" is a word of the project, and the box does not explain it: '
                                        f'say what it is in the line "{TERMS_LINE}" of the box, with the word in italics'))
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
                bare = INLINE_CODE.sub("", LINK.sub(linked_place, line))
                problems += [Problem(name, number, text) for text in mentions(bare)]
            for label, target in LINK.findall(INLINE_CODE.sub("", line)):
                if re.match(r"[a-z][a-z0-9+.-]*:", target):
                    continue
                file, _, anchor = target.partition("#")
                if file and not file.endswith(".md"):
                    continue
                if file and file not in book.pages:
                    problems.append(Problem(name, number, f"the link to {target} points to a page that does not exist"))
                    continue
                if anchor and anchor not in ids[file or page.name]:
                    problems.append(Problem(name, number, f"the link to {target} points to a section with no fixed id: "
                                            f"write `{{#{anchor}}}` at the end of its heading"))
                goes_to = file or page.name
                named = named_page(book, label, goes_to)
                if named == NO_SUCH_PAGE:
                    problems.append(Problem(name, number, f'the link "{label}" names a page the book does not have'))
                elif named is not None and named != goes_to:
                    problems.append(Problem(name, number, f'the link "{label}" goes to {goes_to}, and that page is {named}'))
    return problems


def linked_place(link: re.Match[str]) -> str:
    """What stays of a link in a line whose mentions are looked for: what it
    shows, between the marks of LINKED, when that is a number, a letter or a
    Roman number, and nothing of any other link."""
    return f"{LINKED[0]}{link.group(1)}{LINKED[1]}" if PLACE.fullmatch(link.group(1)) else ""


def mentions(bare: str) -> list[str]:
    """What is wrong with the pages a line names, the line coming with its
    links as `linked_place` leaves them: a page named and not linked, some of
    several not linked, a range with one end linked."""
    found: list[str] = []

    def shown(text: str) -> str:
        return text.replace(LINKED[0], "").replace(LINKED[1], "")

    for named in MENTIONS:
        for match in named.range.finditer(bare):
            if sum(LINKED[0] in end for end in match.groups()) == 1:
                found.append(f'in "{shown(match.group(0))}", only one end is a link')
        # A range is read; what is left of the line has no mention in its place.
        bare = named.range.sub(lambda match: " " * len(match.group(0)), bare)
    taken: list[tuple[int, int]] = []
    for named in MENTIONS:
        for pattern in (named.several, named.one):
            for match in pattern.finditer(bare):
                if any(start <= match.start() < end for start, end in taken):
                    continue
                taken.append(match.span())
                text = match.group(0)
                if LINKED[0] not in text:
                    found.append(f'"{shown(text)}" is not a link')
                    continue
                loose = named.loose(text)
                if loose:
                    found.append(f'in "{shown(text)}", {" and ".join(loose)} '
                                 f'{"is" if len(loose) == 1 else "are"} not a link')
    return found


def named_page(book: Book, label: str, goes_to: str) -> str | None:
    """The page the text of a link names by its number or its letter: the
    file of "Capítulo 6", of "Apêndice C: erros e traps" or of "Parte II".
    None when the text names no page, and NO_SUCH_PAGE when it names one the
    book does not have. A number alone names a chapter only in a link to a
    chapter, and only when the book has that chapter: `[2024](ch01-x.md)` is
    a year."""
    chapter = NAMES_CHAPTER.match(label)
    if chapter:
        found = book.chapters.get(int(chapter.group(1)))
        return found.file if found else NO_SUCH_PAGE
    if label.isdecimal() and CHAPTER_FILE.fullmatch(goes_to):
        found = book.chapters.get(int(label))
        return found.file if found else None
    appendix = NAMES_APPENDIX.match(label)
    if appendix:
        start = f"ap-{appendix.group(1).lower()}-"
        return next((name for name in book.pages if name.startswith(start)), NO_SUCH_PAGE)
    part = NAMES_PART.match(label)
    if part:
        name = f"parte-{ROMAN.get(part.group(1), 0)}.md"
        return name if name in book.pages else NO_SUCH_PAGE
    return None


def shows(block: Block, mark: str) -> bool:
    """Whether an output shows what the mark promises: the message of the
    compiler, or the trap."""
    return any(line.startswith(MARKS[mark][0]) for line in block.body)


def marks_nothing(page: Page) -> list[tuple[int, str]]:
    """(line, mark) of each line of `page` that is a mark, however it is
    written (in a list or in a quote, in italics, in another case, with a
    full stop), and that the extractor of cases does not read as one: it is
    not alone in its line as `**the mark**`, or what comes right after it is
    not the block of a program or of an output."""
    names = {mark.casefold(): mark for mark in extract_cases.MARKS}
    found: list[tuple[int, str]] = []
    for at, line in enumerate(page.lines):
        if page.fenced[at]:
            continue
        said = DRESS.sub("", line).strip().strip("*_").rstrip(".:").strip("*_ ")
        mark = names.get(said.casefold())
        if mark is None:
            continue
        after = next((other for other in page.lines[at + 1:] if other.strip()), "")
        if line.rstrip() != f"**{mark}**" or not MARKED.match(after):
            found.append((at + 1, mark))
    return found


def check_programs(book: Book) -> list[Problem]:
    """5. In a revised chapter, a program runs as it is shown, and what is
    refused or traps shows what the compiler or the program says. The mark is
    on the program, with the output after it, or on the output itself when
    the change is a function written again, which comes first with no mark.
    A mark written where the extractor of cases does not read it is a
    problem too: the case of the program would be another one, in silence."""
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
            if whole and USES_IO.search(code) and "import std.io;" not in code:
                problems.append(Problem(name, block.line, "the program uses `io.` without `import std.io;`"))
            shown = blocks[at + 1] if at + 1 < len(blocks) and blocks[at + 1].lang == "console" else None
            if block.mark in MARKS and not (shown and shows(shown, block.mark)):
                problems.append(Problem(name, block.line, f'"{block.mark}" without {MARKS[block.mark][1]} after it'))
        for block in blocks:
            if block.lang == "console" and block.mark in MARKS and not shows(block, block.mark):
                problems.append(Problem(name, block.line, f'"{block.mark}" without {MARKS[block.mark][1]} in the output it marks'))
        for line, mark in marks_nothing(page):
            problems.append(Problem(name, line, f'"{mark}" marks nothing here: a mark goes alone in its line, as **{mark}**, '
                                    "right before the block of the program (c,grizzly) or of the output (console) it marks"))
    return problems


def check_retired(book: Book, words: Words) -> list[Problem]:
    """6. No page has a word the book retired, except the ones the sheet says
    are waiting for their revision, and an older name is explained only while
    some page still uses it."""
    problems: list[Problem] = []
    chapter_of = {chapter.file: chapter for chapter in book.chapters.values()}
    for word, entry in words.retired.items():
        now, shown_in, waiting = entry["now"], entry.get("shown_in", []), entry.get("waiting", [])
        for name, page in book.pages.items():
            chapter = chapter_of.get(name)
            if name in shown_in or (chapter and word in chapter.sheet.get("other_senses", [])):
                continue
            uses = words.uses(page, word)
            if name in waiting and not (chapter and chapter.revised):
                if not uses:
                    problems.append(Problem(book.page_name(name), 1, f'"{word}" is not here any more: take the page out of '
                                            "the ones waiting in the sheet"))
                continue
            for line in uses:
                problems.append(Problem(book.page_name(name), line,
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

    def explained(file: str, line: int, term: str, where: str) -> None:
        """The row of a term links to the chapter that presents it."""
        presenter = words.presented.get(term)
        if presenter is not None and presenter not in chapters_linked(book, where):
            problems.append(Problem(book.page_name(file), line, f'the row of "{term}" does not link to Chapter {presenter}, '
                                    "which presents it in the sheet"))

    for table in term_tables(glossary) if glossary else []:
        for line, term, meaning, where in terms_of(table):
            in_glossary[term] = (line, meaning)
            explained(GLOSSARY_PAGE, line, term, where)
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
        for line, term, meaning, where in terms_of(tables[0]) if tables else []:
            in_parts[term] = (part.file, line, meaning)
            if words.presented.get(term) not in chapters_of_part:
                problems.append(Problem(book.page_name(part.file), line,
                                        f'the term "{term}" is not presented by a chapter of this part in the sheet'))
            else:
                explained(part.file, line, term, where)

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
            print("error: the sheet and the table of contents have to be right before a chapter is shown" if book is None
                  else f"error: the book has no Chapter {args.chapter}", file=sys.stderr)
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
              + (f"; not revised yet, and its links and programs not checked: {', '.join(map(str, waiting))}" if waiting else ""))
    if problems:
        print(f"{len(problems)} problem{'s' if len(problems) != 1 else ''}: the pages and the sheet do not agree")
        return 1
    print("the pages and the sheet agree")
    return 0


if __name__ == "__main__":
    sys.exit(main())
