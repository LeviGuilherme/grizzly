"""Makes a link of every chapter, appendix and part the book names.

A preprocessor of mdBook, which `book.py build` turns on after the
translation: the sources and the catalogs keep "Capítulo 5" as plain text, and
the page published has "[Capítulo 5](ch05-palavras.md)", in each language. Of
several chapters ("Capítulos 5 e 6", "Capítulos 5 a 12") each number is a
link. Code, headings, what is already a link, a page that names itself, a page
the book does not have and the place of a chapter in the book ("Capítulo 9 de
35") stay as they are.

Usage: python docs/tools/page_links.py check
       (mdBook runs it with no argument, or with `supports <renderer>`)

`check` compares, message by message, the pages the Portuguese names with the
ones each translation names: a translation that writes a chapter in a way this
tool does not read, or that changes its number, is reported.
"""
from __future__ import annotations

import json
import re
import sys
from collections import Counter
from collections.abc import Iterator
from pathlib import Path

DOCS = Path(__file__).resolve().parent.parent
CHAPTER, APPENDIX, PART = "chapter", "appendix", "part"
WHAT = {CHAPTER: r"\d+", APPENDIX: r"[A-F]", PART: r"[IVX]+"}
ROMAN = {"I": 1, "II": 2, "III": 3, "IV": 4, "V": 5}

# How each language names a page, what joins two of them, and what comes
# before the number of chapters in "Capítulo 9 de 35".
NAMES = {
    "pt": {CHAPTER: r"[Cc]apítulos?", APPENDIX: r"[Aa]pêndices?", PART: r"[Pp]artes?"},
    "en": {CHAPTER: r"[Cc]hapters?", APPENDIX: r"[Aa]ppendi(?:x|xes|ces)", PART: r"Parts?"},
    "fr": {CHAPTER: r"[Cc]hapitres?", APPENDIX: r"[Aa]nnexes?|[Aa]ppendices?", PART: r"[Pp]arties?"},
    "es": {CHAPTER: r"[Cc]apítulos?", APPENDIX: r"[Aa]péndices?", PART: r"[Pp]artes?"},
}
JOINS = {"pt": "e|ou|a", "en": "and|or|to|through", "fr": "et|ou|à|au", "es": "y|e|o|u|a|al"}
OF_THE_BOOK = {"pt": "de", "en": "of", "fr": "sur", "es": "de"}

FENCE = re.compile(r"^[\s>]*(`{3,}|~{3,})")
HEADING = re.compile(r"^[\s>]*#{1,6}\s")
# Inline code, a link or an image, a footnote mark, a tag, an address.
KEPT = re.compile(r"(`+)(?:(?!\1).)+\1|!?\[[^\]]*\]\([^)]*\)|\[\^[^\]]+\]|<[^>]+>")
FILE = re.compile(r"(?:ch(?P<chapter>\d\d)|ap-(?P<appendix>[a-f]))-[\w-]+\.md|parte-(?P<part>\d)\.md")

Page = tuple[str, str]  # its kind, and its number or letter as the text writes it


def pages_in(text: str, lang: str) -> Iterator[tuple[int, int, int, int, Page]]:
    """Each page a text names: where the whole mention starts and ends, where
    its number does, and the page. A mention of one page has its name in it;
    of several, each is its own number."""
    for kind, name in NAMES[lang].items():
        what = rf"{WHAT[kind]}(?![^\W_])"
        join = rf"(?:,\s+(?:(?:{JOINS[lang]})\s+)?|\s+(?:{JOINS[lang]})\s+)"
        for match in re.finditer(rf"(?<![^\W_])(?:{name})\s+(?P<all>{what}(?:{join}{what})*)", text):
            if kind == CHAPTER and re.match(rf"\s+{OF_THE_BOOK[lang]}\s+\d", text[match.end() :]):
                continue
            found = list(re.finditer(what, match["all"]))
            for number in found:
                start, end = (match.start("all") + at for at in number.span())
                whole = (match.start(), match.end()) if len(found) == 1 else (start, end)
                key = str(int(number.group())) if kind == CHAPTER else number.group()
                yield *whole, start, end, (kind, key)


def link_line(line: str, lang: str, files: dict[Page, str], here: str | None) -> str:
    """A line of prose with a link in each page it names."""
    out, last = [], 0
    # What is kept becomes a blank of the same length, so the places agree.
    bare = KEPT.sub(lambda match: "\x00" * len(match.group()), line)
    for start, end, _, _, page in sorted(pages_in(bare, lang)):
        file = files.get(page)
        if file is None or file == here:
            continue
        out += [line[last:start], f"[{line[start:end]}]({file})"]
        last = end
    return "".join(out) + line[last:]


def link_page(text: str, lang: str, files: dict[Page, str], here: str | None = None) -> str:
    lines, fence = [], None
    for line in text.split("\n"):
        mark = FENCE.match(line)
        if mark and (fence is None or mark[1].startswith(fence)):
            fence = mark[1] if fence is None else None
        elif fence is None and not HEADING.match(line):
            line = link_line(line, lang, files, here)
        lines.append(line)
    return "\n".join(lines)


def page_of(file: str) -> Page | None:
    """The page a file of the book is, as the text names it."""
    match = FILE.fullmatch(file)
    if match is None:
        return None
    if match["chapter"]:
        return CHAPTER, str(int(match["chapter"]))
    if match["appendix"]:
        return APPENDIX, match["appendix"].upper()
    return next(((PART, roman) for roman, number in ROMAN.items() if number == int(match["part"])), None)


def chapters_of(items: list) -> Iterator[dict]:
    for item in items:
        if isinstance(item, dict) and "Chapter" in item:
            yield item["Chapter"]
            yield from chapters_of(item["Chapter"]["sub_items"])


def link_book(context: dict, book: dict) -> dict:
    """The book mdBook hands to a preprocessor, with its links."""
    lang = (context["config"]["book"].get("language") or "pt").split("-")[0]
    pages = [page for page in chapters_of(book.get("items") or book.get("sections") or []) if page.get("path")]
    files = {named: page["path"] for page in pages if (named := page_of(page["path"]))}
    if not files:
        raise SystemExit("page_links.py: the book has no chapter")
    for page in pages:
        page["content"] = link_page(page["content"], lang, files, page["path"])
    return book


def disagreements(messages: list[tuple[str, str]], lang: str) -> list[tuple[str, str]]:
    """The messages whose translation does not name the pages the Portuguese
    does, each with what is wrong."""
    def named(text: str, lang: str) -> Counter[Page]:
        return Counter(page for *_, page in pages_in(text, lang))

    found = []
    for source, translation in messages:
        want, got = named(source, "pt"), named(translation, lang)
        if want != got:
            lost, new = (", ".join(f"{kind} {key}" for kind, key in (some - other).elements())
                         for some, other in ((want, got), (got, want)))
            found.append((translation, " and ".join(filter(None, [lost and f"does not name {lost}", new and f"names {new}"]))))
    return found


def check() -> int:
    import polib

    wrong = 0
    for lang in NAMES:
        if lang == "pt":
            continue
        catalog = polib.pofile(str(DOCS / "po" / f"{lang}.po"), wrapwidth=0)
        messages = [(entry.msgid, entry.msgstr) for entry in catalog if entry.msgstr and not entry.obsolete]
        for text, what in disagreements(messages, lang):
            wrong += 1
            print(f"{lang}: {what}: {' '.join(text.split())[:200]}")
    print(f"{wrong} translations do not name the pages the Portuguese does" if wrong else "every translation names the pages the Portuguese does")
    return 1 if wrong else 0


def main(argv: list[str]) -> int:
    if argv[:1] == ["check"]:
        return check()
    if argv[:1] == ["supports"]:
        return 0
    if argv:
        print(__doc__, file=sys.stderr)
        return 2
    context, book = json.loads(sys.stdin.buffer.read())
    sys.stdout.buffer.write(json.dumps(link_book(context, book)).encode())
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
