"""The pieces of the page that puts Grizzly beside C, C++, Rust, Go and Blood:
builds and runs each one in every language, and keeps what happened.

    python3 bench/pairs.py --save            measure, and write pairs/outcomes.json
    python3 bench/pairs.py --check           measure, and fail if an outcome is another
    python3 bench/pairs.py --only NAME [...]  with either, one piece

The list is pairs/pairs.toml. A line that holds a defect ends with `// defect`,
as in the safety set, whose programs are used where they are; a line worth a
look ends with `// here`. What a version did is one of:

- `prints`: it has no defect, and prints what the piece prints in Grizzly;
- `compile`: the compiler refuses it, with its code and the line;
- `run, line`: the run stops and names the line of the defect;
- `run`: the run stops and names no line;
- `silent`: the run goes on past the defect, or never ends;
- `varies`: the same program is silent in one run and stops in another, which
  C and C++ do where the defect has no meaning in the language.

A compiler that builds the program and warns on the line of the defect is kept
as `warning`, with its name. C and C++ are built with `-Wall -Wextra`. Rust is
built as `cargo build --release` does; what its overflow checks change is kept
apart, in `checked`.
"""
from __future__ import annotations

import argparse
import json
import re
import sys
import tempfile
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import run
import safety

PAIRS = run.HERE / "pairs"
LIST = PAIRS / "pairs.toml"
OUTCOMES = PAIRS / "outcomes.json"
LANGS = ("grizzly", "c", "cpp", "rust", "go", "blood")
SOURCE = {"grizzly": "grz", "c": "c", "cpp": "cpp", "rust": "rs", "go": "go", "blood": "blood"}
MAX_LINES = 25
TOOL = {"grizzly": "grizzly", "c": "cc", "cpp": "cxx", "rust": "rustc", "go": "go", "blood": "blood"}
WORKERS = 4
RUNS = 40  # of a program in C or C++ whose defect was not refused, to see it vary

# What each compiler writes for an error and for a warning, as (code, what it says).
REFUSALS = (
    re.compile(r"^(?P<tag>error|warning)(?:\[(?P<code>\w+)\])?: (?P<says>.+)$"),  # Grizzly and Rust
    re.compile(r"^\S+:\d+:\d+: (?P<tag>error|warning): (?P<says>.+?)(?: \[(?P<code>-W[\w+-]+)\])?$"),  # Clang
    re.compile(r"^\[\w+\] (?P<tag>rejected) (?P<code>\w+)(?:: (?P<says>.+?))?(?: \([\w.: ]+\) at .*)?$"),  # Blood
    re.compile(r"^(?:\./)?\S+\.go:\d+:\d+: (?P<says>.+)$"),  # Go
)
STOPS = (
    re.compile(r"^(?:blood )?trap: (?P<says>\w+)"),
    re.compile(r"^(?:panic|fatal error): (?P<says>.+)$"),
)


def pieces(only: str | None = None) -> list[dict]:
    """The pieces in the order of the page, each with its group."""
    data = tomllib.loads(LIST.read_text(encoding="utf-8"))
    found = [{"notes": {}, "missing": {}, **piece, "group": group["title"]}
             for group in data["group"] for piece in group["piece"]]
    return [p for p in found if not only or p["name"] == only]


def folder(name: str) -> Path:
    """Where the sources of a piece are: its own folder, or the one of the safety set."""
    own = PAIRS / name
    return own if own.is_dir() else safety.SAFETY / name


def source(name: str, lang: str) -> Path:
    return folder(name) / f"{name}.{SOURCE[lang]}"


def findings(output: str, file_name: str, tag: str) -> list[tuple[str | None, str, int | None]]:
    """The errors (`tag` is "error") or the warnings a compiler printed: the code,
    what it says and the line of the file, in order."""
    found: list[tuple[str | None, str, int | None]] = []
    lines = output.splitlines()
    for i, text in enumerate(lines):
        for form in REFUSALS:
            m = form.match(text.strip())
            if not m:
                continue
            parts = m.groupdict()
            kind = {"rejected": "error", None: "error"}.get(parts.get("tag"), parts.get("tag"))
            named = safety.lines_named("\n".join(lines[i:i + 3]), file_name)
            if kind == tag and named:
                says = re.sub(r" \([^()]*\bexpr \d+\)", "", parts["says"] or "")  # Blood's own numbers
                found.append((parts.get("code"), says, named[0]))
            break
    return found


def at_defect(found: list[tuple[str | None, str, int | None]], marked: set[int]) -> dict | None:
    """The first finding on a marked line, as kept."""
    for code, says, line in found:
        if line in marked:
            return {"code": code, "line": line, "says": says}
    return None


def stop_reason(stderr: str) -> str | None:
    """What a program that stopped says, in the words of its language."""
    lines = stderr.splitlines()
    for i, text in enumerate(lines):
        if "panicked at" in text and i + 1 < len(lines):  # Rust says it in the next line
            return lines[i + 1].strip()
        for form in STOPS:
            m = form.match(text.strip())
            if m:
                return m["says"].split("[recovered]")[0].strip()
    return None


def outcome(build_output: str | None, warnings: str, result: run.Run | None, file_name: str,
            marked: set[int], prints: bytes | None) -> dict:
    """What one version did: `build_output` is what the compiler printed when it
    refused the program, else None. `prints` is what a version without a defect has
    to print, or None when this is the version that says it."""
    if build_output is not None:
        found = findings(build_output, file_name, "error")
        if not marked or not found:
            raise RuntimeError(f"{file_name} did not build:\n{build_output}")
        kept = at_defect(found, marked)
        if kept is None:
            code, says, line = found[0]
            kept = {"code": code, "line": line, "says": says}
        return {"kind": "compile", **kept}
    assert result is not None
    if not marked:
        if result.code != 0 or (prints is not None and result.stdout.split() != prints.split()):
            raise RuntimeError(f"{file_name} has no defect, and printed {result.stdout!r} with exit {result.code}")
        return {"kind": "prints"}
    kept = {"kind": safety.classify(None, result, file_name, marked).kind}
    if kept["kind"] != "silent":
        stderr = result.stderr.decode(errors="replace")
        named = [n for n in safety.lines_named(stderr, file_name) if n in marked]
        kept["line"] = named[0] if named else None
        kept["says"] = stop_reason(stderr)
    warned = at_defect(findings(warnings, file_name, "warning"), marked)
    return kept | ({"warning": warned} if warned else {})


def measure(piece: dict, tools: dict[str, list[str]], out: Path) -> dict[str, dict]:
    name = piece["name"]
    program = folder(name)
    stdin = run.make_input(program, quick=False) if (program / "input.py").exists() else b""
    versions = [v for v in run.versions_for(tools) if v.lang not in piece["missing"]]
    versions.sort(key=lambda v: v.lang != "grizzly")  # the first says what the others print
    prints, found = None, {}
    for v in versions:
        src = program / f"{name}.{v.source}"
        marked = safety.marked_lines(src.read_text(encoding="utf-8"))
        made = out / f"{name}-{v.lang}"
        made.mkdir()
        try:
            warnings = run.build(program, v, tools, made, warn=True, cache=out)
        except run.BuildError as e:
            found[v.lang] = outcome(e.output, "", None, src.name, marked, None)
            continue
        result = run.execute([str(v.exe)], stdin, timeout=safety.TIME_LIMIT, cc=tools["cc"], cwd=made)
        if v.lang == "grizzly" and not marked:
            prints = result.stdout
        found[v.lang] = outcome(None, warnings, result, src.name, marked, prints)
        if marked and v.lang in ("c", "cpp"):
            again = (run.execute([str(v.exe)], stdin, timeout=safety.TIME_LIMIT, cc=tools["cc"], cwd=made)
                     for _ in range(RUNS - 1))
            first = found[v.lang]
            if any(outcome(None, warnings, r, src.name, marked, None)["kind"] != first["kind"] for r in again):
                found[v.lang] = {"kind": "varies", **{k: first[k] for k in ("warning",) if k in first}}
    checked = found.pop("rust-checked", None)
    if checked and checked["kind"] != found["rust"]["kind"]:
        found["rust"]["checked"] = checked
    if prints is not None:
        found["grizzly"]["stdout"] = prints.decode()
    return found


def measure_all(tools: dict[str, list[str]], only: str | None) -> dict[str, dict]:
    run.launcher(tools["cc"])
    listed = pieces(only)
    with tempfile.TemporaryDirectory() as tmp, ThreadPoolExecutor(WORKERS) as pool:
        done = pool.map(lambda p: measure(p, tools, Path(tmp)), listed)
        return {p["name"]: d for p, d in zip(listed, done)}


def decided(found: dict) -> tuple:
    """The part of an outcome that a check compares. The words of a compiler change
    between versions and say the same."""
    warning = found.get("warning") or {}
    return (found["kind"], found.get("code"), found.get("line"), warning.get("code"), warning.get("line"),
            found.get("stdout"), decided(found["checked"]) if "checked" in found else None)


def differences(kept: dict[str, dict], now: dict[str, dict]) -> list[str]:
    """One line for each outcome that is not the one kept."""
    found = []
    for name, langs in now.items():
        for lang, new in langs.items():
            old = kept.get(name, {}).get(lang)
            if old is None or decided(old) != decided(new):
                found.append(f"{name}, {lang}: kept {old}, found {new}")
    return found


def versions(tools: dict[str, list[str]]) -> dict[str, str | None]:
    return {lang: run.tool_version(["go", "version"] if lang == "go" else [*tools[TOOL[lang]], "--version"])
            for lang in LANGS if TOOL[lang] in tools}


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    what = ap.add_mutually_exclusive_group(required=True)
    what.add_argument("--save", action="store_true", help="write what was found in pairs/outcomes.json")
    what.add_argument("--check", action="store_true", help="fail if an outcome is not the one kept")
    ap.add_argument("--only", metavar="NAME")
    ap.add_argument("--partial", action="store_true", help="check the languages installed, and accept the others")
    ap.add_argument("--grizzly", metavar="PATH")
    args = ap.parse_args(argv)
    tools = run.find_tools(args.grizzly)
    absent = [lang for lang in LANGS if TOOL[lang] not in tools]
    if "cc" not in tools or (args.save and absent):
        print(f"error: not installed: {', '.join(absent)}", file=sys.stderr)
        return 1
    now = measure_all(tools, args.only)
    kept = json.loads(OUTCOMES.read_text(encoding="utf-8")) if OUTCOMES.exists() else {"versions": {}, "pieces": {}}
    if args.save:
        kept = {"versions": versions(tools), "pieces": (kept["pieces"] | now) if args.only else now}
        OUTCOMES.write_text(json.dumps(kept, indent=1, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
        print(f"{len(now)} pieces measured and kept")
        return 0
    found = differences(kept["pieces"], now)
    print("\n".join(found) or f"{len(now)} pieces, every outcome is the one kept")
    if absent:
        print(f"not installed, and not checked: {', '.join(absent)}")
    return 1 if found or (absent and not args.partial) else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
