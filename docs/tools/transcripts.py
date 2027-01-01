"""Compares what the book shows a program writing with what the compiler
writes.

Usage: python docs/tools/transcripts.py [--lang <xx>]... [--chapter <n>]...
                                        [--compiler <path>]

The acceptance suite runs the whole programs of the book, and finds the line
of an error by its text (extract_cases.py). This check follows each revised
chapter as its reader does: it keeps the file the page is writing, makes in
it each change the text asks for, runs it under the name the page gives, and
compares every line, the message and the line number of an error included.

- A whole program starts a file.
- A function, a struct or an enum written again takes the place of the older
  one, and a new one goes to the end; `case` lines join the `switch` they
  belong to; a single marked line takes the place of the line that starts
  like it.
- A change the compiler refuses, or that ends in a trap, is undone after its
  transcript, as the text asks. When the next block adds the `case` the
  refusal asked for, the change stays.
- A program that asks for input gets what the transcript shows.

A transcript of `grizzly run` whose file cannot be rebuilt is a problem, and
so is a change that is refused in the page and accepted by the compiler. The
transcripts of other commands are counted and not compared.

By default the chapters marked `revised` in docs/continuity.toml are read, in
the four languages; the translated pages need mdBook, as `book.py cases`.
"""
from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
from pathlib import Path

import extract_cases

ROOT = Path(__file__).resolve().parents[2]
SOURCE = "pt"
RUN = "$ grizzly run "
# The last line of a refusal, which the pages leave out.
CLOSING = "error: could not compile"
SECONDS = 60


@dataclass
class Step:
    """One transcript of `grizzly run`: the file and what the page shows."""

    page: str
    line: int
    name: str
    program: list[str]
    console: list[str]


@dataclass
class Reading:
    """What was read of a page."""

    steps: list[Step] = field(default_factory=list)
    problems: list[str] = field(default_factory=list)
    others: int = 0  # transcripts of other commands


def is_main(line: str) -> bool:
    return re.match(r"^void(?:!\w+(?:\.\w+)?)? main\(", line) is not None


def place(program: list[str], definition: list[str]) -> int | None:
    """Where a definition of the program starts."""
    size = len(definition)
    return next((at for at in range(len(program)) if program[at : at + size] == definition), None)


def with_definitions(program: list[str], piece: list[str]) -> list[str] | None:
    """The program with the definitions of a piece: written again in their
    place, or new at the end. None when the piece defines nothing."""
    new = extract_cases.top_level(piece)
    if not new:
        return None
    out = list(program)
    for name, lines in new.items():
        old = extract_cases.top_level(out).get(name)
        if old is None:
            out += ["", *lines]
            continue
        at = place(out, old)
        out[at : at + len(old)] = lines
    imports = [line for line in piece if line.startswith("import ") and line not in out]
    return imports + out


def with_cases(program: list[str], piece: list[str]) -> list[str] | None:
    """The program with the `case` lines of a piece after the last `case` of
    the same enum. None when the piece is something else."""
    lines = [line for line in piece if line.strip()]
    if not lines or not all(re.match(r"^\s+case \w+\.", line) for line in lines):
        return None
    enum = re.match(r"^\s+case (\w+)\.", lines[0]).group(1)
    last = max((at for at, line in enumerate(program) if re.match(rf"^\s+case {enum}\.", line)), default=None)
    return None if last is None else program[: last + 1] + lines + program[last + 1 :]


def starts_a_file(body: list[str], program: list[str] | None) -> bool:
    """Whether a block with a `main` is a whole program, and not a `main`
    that uses what the file already has."""
    if program is None:
        return True
    return not extract_cases.missing("\n".join(body)) & set(extract_cases.top_level(program))


def changed(program: list[str] | None, body: list[str]) -> list[str] | None:
    """The file after a block of the page, or None when the block is not a
    change this tool can make."""
    if any(map(is_main, body)) and starts_a_file(body, program):
        return list(body)
    if program is None:
        return None
    return (with_cases(program, body) or extract_cases.replace_line(program, body) or with_definitions(program, body))


def read(page: str, text: str, marks: dict[str, str]) -> Reading:
    """The transcripts of a page, each with the file its reader has."""
    found = Reading()
    files: dict[str, list[str]] = {}
    current: list[str] | None = None  # the file the page is writing
    refused: list[str] | None = None  # a change undone after its transcript
    unread: int | None = None  # a block that could not be put in the file
    trial: list[str] | None = None  # the marked change waiting for its transcript
    blocks = list(extract_cases.numbered_blocks(text, marks))
    for at, (line, lang, body, mark) in enumerate(blocks):
        if lang == extract_cases.GRIZZLY:
            shown = blocks[at + 1] if at + 1 < len(blocks) and blocks[at + 1][1] == "console" else None
            undone = (
                mark is not None
                or (shown is not None and (shown[3] is not None or any(l.startswith("error[") for l in shown[2])))
            )
            base = current
            if refused is not None and with_cases(refused, body):
                base = refused
            trial = None
            after = changed(base, body)
            if after is None:
                # Only a transcript of its own makes such a block a problem:
                # a change that matters shows in the next transcript.
                unread = line if shown is not None else None
                continue
            unread = None
            if undone:
                trial = refused = after
            else:
                current, refused = after, None
            continue
        if lang != "console" or not body or not body[0].startswith("$ grizzly "):
            continue
        if not body[0].startswith(RUN):
            found.others += 1
            continue
        name = body[0].split()[3]
        if not name.endswith(".grz"):
            found.problems.append(f"{page}:{line}: `{name}` is a folder, and only a program of one file is compared")
            continue
        program = trial if trial is not None else current
        if at and blocks[at - 1][1] != extract_cases.GRIZZLY and name in files:
            program = files[name]
        if program is None or unread is not None:
            found.problems.append(f"{page}:{line}: the file `{name}` cannot be rebuilt from the page"
                                  + (f": the block of line {unread} is not a change this check knows" if unread else ""))
        else:
            found.steps.append(Step(page, line, name, program, body))
            if trial is None:
                files[name] = program
        trial = unread = None
    return found


def shown_lines(text: str) -> list[str]:
    lines = [line.rstrip() for line in text.split("\n") if not line.startswith(CLOSING)]
    while lines and not lines[-1]:
        lines.pop()
    return lines


def compare(step: Step, compiler: Path) -> str | None:
    """Run a step. Returns what differs, or None."""
    program = "\n".join(step.program) + "\n"
    refusal = any(line.startswith("error[") for line in step.console)
    typed, out, trap = ([], "", None) if refusal else extract_cases.expected_run(step.console, step.program)
    with tempfile.TemporaryDirectory() as folder:
        Path(folder, step.name).write_text(program, encoding="utf-8")
        try:
            run = subprocess.run(
                [str(compiler), "run", step.name, *extract_cases.run_args(step.console)],
                cwd=folder, capture_output=True, input="".join(f"{line}\n" for line in typed).encode(), timeout=SECONDS,
            )
        except subprocess.TimeoutExpired:
            return f"{step.page}:{step.line}: `{step.name}` did not end in {SECONDS} seconds"
    stdout, stderr = (stream.decode("utf-8", "replace").replace("\r\n", "\n") for stream in (run.stdout, run.stderr))
    if typed:
        # The page shows what was typed after each question, and the program
        # does not write it: its output is compared without it.
        want = shown_lines(out) + [line for line in step.console if trap and line.startswith("trap: ")]
    else:
        want = shown_lines("\n".join(step.console[1:]))
    got = shown_lines(stdout) + shown_lines(stderr)
    if got == want:
        return None
    return (f"{step.page}:{step.line}: `{step.name}` does not write what the page shows\n"
            + "".join(f"  page:     {line}\n" for line in want) + "".join(f"  compiler: {line}\n" for line in got)).rstrip("\n")


def revised_chapters() -> list[int]:
    import continuity

    book, problems = continuity.load()
    if book is None:
        raise SystemExit("\n".join(map(str, problems)))
    return [number for number, chapter in book.chapters.items() if chapter.revised]


def pages_of(lang: str, chapters: list[int], into: Path) -> list[tuple[str, Path]]:
    """The pages of the chapters in a language: its name and its file. A
    translated page is the one mdBook writes with the catalog."""
    src = ROOT / "docs" / "src"
    if lang != SOURCE:
        import book

        src = into / f"markdown-{lang}"
        book.build_one(lang, src, book.book_sources(lang, into), output='{"markdown": {}}')
    found = []
    for number in chapters:
        path = next(src.glob(f"ch{number:02d}-*.md"), None)
        if path is None:
            raise SystemExit(f"there is no Chapter {number}")
        found.append((f"{lang}/{path.name}", path))
    return found


def check(langs: list[str], chapters: list[int], compiler: Path) -> int:
    workers = os.cpu_count() or 2
    with tempfile.TemporaryDirectory() as folder, ThreadPoolExecutor(workers) as pool:
        by_lang = list(pool.map(lambda lang: pages_of(lang, chapters, Path(folder)), langs))
        readings = []
        for lang, pages in zip(langs, by_lang):
            marks = extract_cases.MARKS if lang == SOURCE else extract_cases.marks_of(lang)
            readings += [read(name, path.read_text(encoding="utf-8"), marks) for name, path in pages]
        steps = [step for reading in readings for step in reading.steps]
        problems = [problem for reading in readings for problem in reading.problems]
        problems += [text for text in pool.map(lambda step: compare(step, compiler), steps) if text]
    for problem in problems:
        print(problem)
    others = sum(reading.others for reading in readings)
    print(f"{len(steps)} transcripts of {len(chapters)} chapters in {len(langs)} languages compared, "
          f"{len(problems)} problems; {others} of other commands not compared")
    if not steps:
        print("nothing was compared")
        return 1
    return 1 if problems else 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--lang", action="append", choices=["pt", "en", "fr", "es"], help="only this language")
    parser.add_argument("--chapter", action="append", type=int, help="this chapter, revised or not")
    parser.add_argument("--compiler", type=Path, default=ROOT / "target" / "debug" / "grizzly")
    args = parser.parse_args(argv)
    compiler = args.compiler.resolve()
    if not compiler.exists():
        print(f"{compiler} does not exist: run `cargo build` first")
        return 1
    return check(args.lang or ["pt", "en", "fr", "es"], args.chapter or revised_chapters(), compiler)


if __name__ == "__main__":
    sys.exit(main())
