#!/usr/bin/env python3
"""The programs of tasks of the suite, many times in a row (SC-003 of
specs/028-tasks-and-channels): a program that depends on who runs first
gives a wrong result once in many runs.

    python3 tests/tasks/repeat.py [--grizzly target/release/grizzly] [--runs 1000] [--only p19]

It exits with 1 when a run does not give what the program says it must.
"""

import argparse
import os
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def expected(text):
    """What the comments at the top of a program say, as tests/suite.rs reads them."""
    want = {"stdout": None, "stdin": "", "trap": None, "any": False}
    block = None
    for line in text.splitlines():
        if not line.startswith("//"):
            break
        line = line[2:].removeprefix(" ")
        if line.startswith("expect-") or line in ("stdin:",):
            block = None
        if line == "expect-any-order":
            want["any"] = True
        elif line.startswith("expect-trap:"):
            want["trap"] = line.split(":")[1].strip()
        elif line in ("expect-stdout:", "stdin:"):
            block = line.rstrip(":").removeprefix("expect-")
            want[block] = ""
        elif block:
            want[block] += line + "\n"
    return want


def plain(text, any_order):
    lines = [line.rstrip() for line in text.rstrip().splitlines()]
    return sorted(lines) if any_order else lines


def run(exe, want):
    try:
        p = subprocess.run(
            [str(exe)], input=want["stdin"], capture_output=True,
            text=True, encoding="utf-8", errors="replace", timeout=120,
        )
    except subprocess.TimeoutExpired:
        return "it did not end in 120 s"
    if want["trap"]:
        ok = p.returncode == 101 and f"trap: {want['trap']} at " in p.stderr
    else:
        ok = p.returncode == 0
    if ok and want["stdout"] is not None:
        ok = plain(p.stdout, want["any"]) == plain(want["stdout"], want["any"])
    return None if ok else f"exit code {p.returncode}\n{p.stdout}{p.stderr}"[:4000]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--grizzly", default=str(ROOT / "target/release/grizzly"))
    parser.add_argument("--runs", type=int, default=1000)
    parser.add_argument("--only", default="", help="programs with this in the path")
    args = parser.parse_args()
    failed = False
    programs = []
    for kind in ("pass", "trap"):
        for path in sorted((ROOT / "tests/etapa-7" / kind).iterdir()):
            if path.is_dir():
                path = next(path.rglob("main.grz"))
            text = path.read_text(encoding="utf-8")
            if args.only in path.as_posix() and "import std.task" in text:
                programs.append((path, expected(text)))
    with tempfile.TemporaryDirectory() as tmp, ThreadPoolExecutor(2 * (os.cpu_count() or 1)) as pool:
        for n, (path, want) in enumerate(programs):
            exe = Path(tmp) / f"p{n}.exe"
            subprocess.run([args.grizzly, "build", str(path), "-o", str(exe), "--release"], check=True)
            start = time.perf_counter()
            wrong = [w for w in pool.map(lambda _: run(exe, want), range(args.runs)) if w]
            took = time.perf_counter() - start
            name = path.relative_to(ROOT / "tests/etapa-7").as_posix()
            print(f"{'FAIL' if wrong else 'ok  '} {name}: {args.runs - len(wrong)} of {args.runs}, {took:.0f} s", flush=True)
            if wrong:
                failed = True
                print(wrong[0])
    sys.exit(failed)


if __name__ == "__main__":
    main()
