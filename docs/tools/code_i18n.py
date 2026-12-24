"""The examples of the book in the language of the page.

The text between quotes in a program ("Olá, mundo!") is a message of the
catalog like any paragraph, and mdbook-gettext puts its translation in the
code. What a program prints is in the `console` and `text` blocks, which the
catalogs do not hold: this module rewrites them with the same translations,
so the output shown under a program is the output of the translated program.

- A line the program printed is matched against the strings of the book,
  with `{...}` standing for any value, and rebuilt from the translated string
  with the same values.
- A line of a compiler message that quotes the source (`4 |     io.println(...)`)
  gets the translated strings, and the column of the message and the `^`
  marks under it move with them.
- A command line (`$ grizzly run ...`) stays as written.

Strings that must stay as written in every language, such as commands a
program compares with its input or file names, are listed in
docs/po/code-keep.txt. Lines whose Portuguese is not in a string, such as
the letters of an array or the labels of a diagram, are replaced whole with
the lines of docs/po/code-lines.toml.
"""

from __future__ import annotations

import re
import tomllib
from pathlib import Path

KEEP = Path(__file__).resolve().parent.parent / "po" / "code-keep.txt"
LINES = Path(__file__).resolve().parent.parent / "po" / "code-lines.toml"

STRING = re.compile(r'"((?:[^"\\\n]|\\.)*)"')
# A value in a format string, or an escape such as \n.
HOLE = re.compile(r"\{[^{}]*\}")
ESCAPE = re.compile(r"\\.")
LITERAL_MESSAGE = re.compile(r'^\s*"((?:[^"\\]|\\.)*)"\s*$', re.DOTALL)
FENCE = re.compile(r"^(\s*)(`{3,}|~{3,})\s*([\w,+-]*)\s*$")
OUTPUT_FENCES = ("console", "text")

ARROW = re.compile(r"^(\s*-->\s+.+:)(\d+):(\d+)$")
SOURCE_LINE = re.compile(r"^(\d+) \| (.*)$")
CARETS = re.compile(r"^(\s*\| )(\s*)(\^+)(.*)$")
GUTTER = re.compile(r"^\s*\|\s*$")


def load_keep() -> set[str]:
    if not KEEP.exists():
        return set()
    kept = set()
    for line in KEEP.read_text(encoding="utf-8").splitlines():
        if line.startswith("#") or not line.strip():
            continue
        match = LITERAL_MESSAGE.match(line)
        if match:
            kept.add(match.group(1))
    return kept


def load_lines(lang: str) -> dict[str, str]:
    if not LINES.exists():
        return {}
    return tomllib.loads(LINES.read_text(encoding="utf-8")).get(lang, {})


def has_words(content: str) -> bool:
    """Whether a string has anything to translate besides values and escapes."""
    bare = ESCAPE.sub("", HOLE.sub("", content))
    return re.search(r"[^\W\d_]", bare) is not None


def literal_content(msgid: str) -> str | None:
    match = LITERAL_MESSAGE.match(msgid)
    return match.group(1) if match else None


def same_holes(source: str, translated: str) -> bool:
    """The translation keeps every value, in the same order, and every escape."""
    return HOLE.findall(source) == HOLE.findall(translated) and sorted(
        ESCAPE.findall(source)
    ) == sorted(ESCAPE.findall(translated))


def literal_map(entries) -> dict[str, str]:
    """Source string -> translated string, for the strings that change."""
    found = {}
    for entry in entries:
        source = literal_content(entry.msgid)
        if source is None or not entry.msgstr:
            continue
        translated = literal_content(entry.msgstr)
        if translated is not None and translated != source and same_holes(source, translated):
            found[source] = translated
    return found


# --------------------------------------------------------------------------
# Strings inside code
# --------------------------------------------------------------------------


def replace_strings(code: str, strings: dict[str, str]) -> tuple[str, list[tuple[int, int, int, int]]]:
    """Translate the quoted strings of one line of code.

    Returns the new line and, for each string replaced, its start and end in
    the old line and in the new one, so positions can be carried across.
    """
    out = []
    moves = []
    last = 0
    length = 0
    for match in STRING.finditer(code):
        translated = strings.get(match.group(1))
        if translated is None:
            continue
        before = code[last : match.start()]
        out.append(before)
        length += len(before)
        new = f'"{translated}"'
        moves.append((match.start(), match.end(), length, length + len(new)))
        out.append(new)
        length += len(new)
        last = match.end()
    out.append(code[last:])
    return "".join(out), moves


def carry(position: int, moves: list[tuple[int, int, int, int]], end: bool = False) -> int:
    """Where a position of the old line is in the new one."""
    shift = 0
    for old_start, old_end, new_start, new_end in moves:
        if position >= old_end:
            shift = new_end - old_end
            continue
        if old_start < position < old_end:
            return new_end if end else new_start + min(position - old_start, new_end - new_start)
        break
    return position + shift


def rewrite_inline(text: str, strings: dict[str, str]) -> str:
    """Translate the quoted strings inside the inline code of a paragraph."""
    if not strings:
        return text

    def span(match: re.Match[str]) -> str:
        return replace_strings(match.group(0), strings)[0]

    return re.sub(r"(`+)(?:(?!\1).)+\1", span, text, flags=re.DOTALL)


# --------------------------------------------------------------------------
# What programs print
# --------------------------------------------------------------------------


class Printed:
    """One translated string, matched against the lines a program prints."""

    def __init__(self, source: str, translated: str):
        self.source = source.removesuffix("\\n")
        self.translated = translated.removesuffix("\\n")
        self.holes = HOLE.findall(self.source)
        pieces = HOLE.split(self.source)
        pattern = ""
        for i, piece in enumerate(pieces):
            pattern += re.escape(piece)
            if i < len(self.holes):
                last = i == len(self.holes) - 1 and pieces[-1] == ""
                pattern += "(.+)" if last else "(.+?)"
        if self.source[:1].isalpha():
            pattern = r"(?<!\w)" + pattern
        if self.source[-1:].isalpha():
            pattern += r"(?!\w)"
        self.pattern = re.compile(pattern)
        # At the start of a line, a value that opens the string may be empty:
        # `{text} -> erro` prints ` -> erro` for an empty text.
        self.line_pattern = None
        if pieces[0] == "" and self.holes:
            first = "(.+)" if len(self.holes) == 1 and pieces[-1] == "" else "(.+?)"
            self.line_pattern = re.compile(pattern.replace(first, first.replace("+", "*"), 1))
        self.weight = len(HOLE.sub("", self.source))

    def usable(self) -> bool:
        return self.weight > 0 and "\\" not in self.source and has_words(self.source)

    def whole_line_only(self) -> bool:
        """A single word with no values, such as "um", is only an output line
        by itself: inside a longer line it is more likely some other word."""
        return re.fullmatch(r"[^\W\d_]+", self.source.strip()) is not None

    def match(self, line: str, position: int) -> tuple[int, str] | None:
        match = self.pattern.match(line, position)
        if match is None and position == 0 and self.line_pattern is not None:
            match = self.line_pattern.match(line, position)
        if match is None or match.end() == position:
            return None
        values = list(match.groups())
        out = []
        last = 0
        for hole in HOLE.finditer(self.translated):
            out.append(self.translated[last : hole.start()])
            # The same hole in the source, in order: `{}` by position, `{name}` by name.
            index = next(
                (k for k, h in enumerate(self.holes) if h == hole.group(0) and values[k] is not None),
                None,
            )
            if index is None:
                return None
            out.append(values[index])
            values[index] = None
            last = hole.end()
        out.append(self.translated[last:])
        return match.end(), "".join(out)


def printed_strings(strings: dict[str, str]) -> list[Printed]:
    found = [Printed(s, t) for s, t in strings.items()]
    found = [p for p in found if p.usable()]
    found.sort(key=lambda p: p.weight, reverse=True)
    return found


def rewrite_output_line(line: str, printed: list[Printed]) -> str:
    for candidate in printed:
        if candidate.whole_line_only() and line.strip() == candidate.source.strip():
            return line.replace(candidate.source.strip(), candidate.translated.strip())
    out = []
    position = 0
    while position < len(line):
        for candidate in printed:
            if candidate.whole_line_only():
                continue
            hit = candidate.match(line, position)
            if hit is not None:
                position, text = hit
                out.append(text)
                break
        else:
            out.append(line[position])
            position += 1
    return "".join(out)


def rewrite_console(lines: list[str], strings: dict[str, str], printed: list[Printed]) -> list[str]:
    out = list(lines)
    arrow = None  # index of the last ` --> file:line:col` line
    moves = None  # how the last quoted source line changed
    for i, line in enumerate(lines):
        if line.startswith("$ "):
            moves = None
            continue
        if m := ARROW.match(line):
            arrow = i
            moves = None
            continue
        if m := SOURCE_LINE.match(line):
            new, moves = replace_strings(m.group(2), strings)
            out[i] = f"{m.group(1)} | {new}"
            if arrow is not None and moves:
                a = ARROW.match(lines[arrow])
                if a and a.group(2) == m.group(1):
                    col = carry(int(a.group(3)) - 1, moves) + 1
                    out[arrow] = f"{a.group(1)}{a.group(2)}:{col}"
            continue
        if moves is not None and (m := CARETS.match(line)):
            start = len(m.group(2))
            end = start + len(m.group(3))
            if moves:
                new_start = carry(start, moves)
                new_end = max(carry(end, moves, end=True), new_start + 1)
                out[i] = m.group(1) + " " * new_start + "^" * (new_end - new_start) + m.group(4)
            moves = None
            continue
        if GUTTER.match(line):
            continue
        stripped = line.lstrip()
        if stripped.startswith(("error[", "error:", "warning", "note:", "help:", "trap:", "= ")):
            out[i] = rewrite_inline(line, strings)
            moves = None
            continue
        moves = None
        out[i] = rewrite_output_line(line, printed)
    return out


def rewrite_markdown(text: str, strings: dict[str, str], lines_of: dict[str, str] | None = None) -> str:
    """The chapter with the output blocks in the language of `strings`, and the
    whole lines of `lines_of` replaced in any block. A `text` block after a
    paragraph that names a `.txt` file is what the file holds, which the
    programs of the page count byte by byte: it stays as written."""
    lines_of = lines_of or {}
    if not strings and not lines_of:
        return text
    printed = printed_strings(strings)
    lines = text.split("\n")
    out = []
    said = ""  # The last paragraph before the block.
    i = 0
    while i < len(lines):
        m = FENCE.match(lines[i])
        out.append(lines[i])
        i += 1
        if not m:
            said = lines[i - 1] or said
            continue
        mark, lang = m.group(2), m.group(3)
        body = []
        while i < len(lines) and not lines[i].strip().startswith(mark):
            body.append(lines[i])
            i += 1
        body = [lines_of.get(line, line) for line in body]
        file = lang == "text" and re.search(r"`[\w-]+\.txt`", said)
        if lang in OUTPUT_FENCES and not file:
            body = rewrite_console(body, strings, printed)
        out.extend(body)
        if i < len(lines):
            out.append(lines[i])
            i += 1
    return "\n".join(out)
