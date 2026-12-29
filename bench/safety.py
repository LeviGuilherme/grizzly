"""The safety set: each program of bench/safety holds one classic defect, in
Grizzly, C, C++, Rust, Go and Blood, and this script builds and runs every version to
see what each language does with it.

    python3 bench/safety.py [--only NAME] [--grizzly PATH]

Every line that holds the defect ends with `// defect`. A version is classified,
in this order:

- `compile`: the build fails; the report says whether the first line the
  compiler names is a marked line;
- `run, line`: the run ends with an error or a signal, and its standard error
  names a marked line;
- `run`: the run ends with an error or a signal;
- `silent`: the run ends normally, or is still running after 10 seconds.

`many_errors` holds three mistakes a compiler can see, each on a marked line;
its report is how many of the marked lines the compiler names in one build.
The exit code is 0 unless a tool is missing (1) or the arguments are wrong (2).
"""
from __future__ import annotations

import argparse
import re
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path

import run

SAFETY = run.HERE / "safety"
MANY = "many_errors"
MARK = "// defect"
TIME_LIMIT = 10  # seconds


@dataclass
class Outcome:
    """What one version did with its defect."""

    kind: str  # compile, run, line ("run, line"), run or silent
    names_line: bool | None = None  # compile only: whether the first line named is marked


def marked_lines(text: str) -> set[int]:
    """The numbers of the lines that end with `// defect`."""
    return {i for i, line in enumerate(text.splitlines(), 1) if line.rstrip().endswith(MARK)}


def lines_named(output: str, file_name: str) -> list[int]:
    """The line numbers the output names for a file, as `<file>:<line>`, in order."""
    return [int(m) for m in re.findall(rf"(?<![\w.]){re.escape(file_name)}:(\d+)", output)]


def classify(build_output: str | None, result: run.Run | None, file_name: str, marked: set[int]) -> Outcome:
    """The classification of one version: `build_output` is what the compiler
    printed when the build failed, else None and `result` is the run."""
    if build_output is not None:
        named = lines_named(build_output, file_name)
        return Outcome("compile", bool(named) and named[0] in marked)
    assert result is not None
    if result.code == 0 or result.timed_out:
        return Outcome("silent")
    stderr = result.stderr.decode(errors="replace")
    if marked & set(lines_named(stderr, file_name)):
        return Outcome("run, line")
    return Outcome("run")


def count_named(output: str, file_name: str, marked: set[int]) -> int:
    """How many distinct marked lines a compiler's output names."""
    return len(marked & set(lines_named(output, file_name)))


def source_of(program: Path, version: run.Version) -> Path:
    return program / f"{program.name}.{version.source}"


def show(shown: str | None, program: Path, lang: str, text: str) -> None:
    """What one version printed for a defect, on stderr, when it is the version
    `--show` names: the reason behind its cell of the table."""
    if shown == lang:
        print(f"--- {program.name} ({lang})\n{text.rstrip()}", file=sys.stderr)


def check_defect(program: Path, versions: list[run.Version], tools: dict[str, list[str]],
                 out: Path, shown: str | None = None) -> dict[str, Outcome]:
    stdin = run.make_input(program, quick=False)
    outcomes = {}
    for v in versions:
        src = source_of(program, v)
        marked = marked_lines(src.read_text(encoding="utf-8"))
        folder = out / f"{program.name}-{v.lang}"
        folder.mkdir()
        try:
            run.build(program, v, tools, folder)
        except run.BuildError as e:
            show(shown, program, v.lang, e.output)
            outcomes[v.lang] = classify(e.output, None, src.name, marked)
            continue
        result = run.execute([str(v.exe)], stdin, timeout=TIME_LIMIT, cc=tools["cc"], cwd=folder)
        show(shown, program, v.lang, result.stderr.decode(errors="replace"))
        outcomes[v.lang] = classify(None, result, src.name, marked)
    return outcomes


def check_many(program: Path, versions: list[run.Version], tools: dict[str, list[str]],
               out: Path, shown: str | None = None) -> dict[str, int]:
    counts = {}
    for v in versions:
        src = source_of(program, v)
        marked = marked_lines(src.read_text(encoding="utf-8"))
        folder = out / f"{program.name}-{v.lang}"
        folder.mkdir()
        try:
            run.build(program, v, tools, folder)
            counts[v.lang] = 0
        except run.BuildError as e:
            show(shown, program, v.lang, e.output)
            counts[v.lang] = count_named(e.output, src.name, marked)
    return counts


def evaluate(tools: dict[str, list[str]], only: str | None = None, shown: str | None = None) -> dict:
    """The safety set and the diagnostics case, as kept in the report:
    {"defects": {name: {lang: {kind, names_line}}}, "many_errors": {lang: count},
    "marked": count of marked lines in many_errors}."""
    run.launcher(tools["cc"])
    defects: dict[str, dict] = {}
    many: dict[str, int] = {}
    programs = sorted(p for p in SAFETY.iterdir() if p.is_dir() and (not only or only in p.name))
    with tempfile.TemporaryDirectory() as tmp:
        for program in programs:
            versions = run.written(program, run.versions_for(tools))
            if program.name == MANY:
                many = check_many(program, versions, tools, Path(tmp), shown)
                continue
            outcomes = check_defect(program, versions, tools, Path(tmp), shown)
            defects[program.name] = {lang: {"kind": o.kind, "names_line": o.names_line}
                                     for lang, o in outcomes.items()}
    marked = len(marked_lines((SAFETY / MANY / f"{MANY}.grz").read_text(encoding="utf-8")))
    return {"defects": defects, MANY: many, "marked": marked}


def describe(cell: dict) -> str:
    if cell["kind"] == "compile":
        return "compile" if cell["names_line"] else "compile, other line"
    return cell["kind"]


def table(result: dict) -> str:
    langs = list(next(iter(result["defects"].values()), result[MANY]).keys()) if (
        result["defects"] or result[MANY]) else []
    head = "| Defect | " + " | ".join(langs) + " |"
    lines = [head, "|" + " --- |" * (len(langs) + 1)]
    for name, cells in result["defects"].items():
        lines.append(f"| {name} | " + " | ".join(describe(cells[lang]) for lang in langs) + " |")
    if result[MANY]:
        lines.append(f"| {MANY} (lines named of {result['marked']}) | "
                     + " | ".join(str(result[MANY][lang]) for lang in langs) + " |")
    return "\n".join(lines)


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--only")
    ap.add_argument("--grizzly")
    ap.add_argument("--show", metavar="VERSION", help="print what this version printed for each defect")
    args = ap.parse_args(argv)
    tools = run.find_tools(args.grizzly)
    if "cc" not in tools:
        print("error: no C compiler (set CC or install clang)", file=sys.stderr)
        return 1
    print(table(evaluate(tools, args.only, args.show)))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
