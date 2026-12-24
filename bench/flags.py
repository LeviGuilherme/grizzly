#!/usr/bin/env python3
"""Compares flags of the C compiler over the programs of the performance suite.

    python3 bench/flags.py -- "-falign-loops=32" "-falign-loops=64"
    python3 bench/flags.py --runs 20 --only letters -- "-O3"

Builds each program with `grizzly build --release` as it is and with each set
of flags in `GRIZZLY_CFLAGS`, runs the builds in turns, and prints the lower
quartile of the times and the size of each one, as ratios to the build without
flags. The last line has the geometric mean.
"""
from __future__ import annotations

import argparse
import math
import os
import subprocess
import sys
import tempfile
from pathlib import Path

import run


def build(program: Path, flags: str, grizzly: list[str], out: Path) -> Path:
    exe = out / ("program.exe" if os.name == "nt" else "program")
    source = run.sources(program, run.Version("grizzly", "grz"))
    env = dict(os.environ, GRIZZLY_CFLAGS=flags)
    subprocess.run([*grizzly, "build", "--release", *map(str, source), "-o", str(exe)],
                   env=env, check=True, capture_output=True)
    return exe


def quartile(times: list[float]) -> float:
    return sorted(times)[len(times) // 4]


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("flags", nargs="+", help="a set of flags, as one argument")
    parser.add_argument("--runs", type=int, default=15)
    parser.add_argument("--only", action="append", default=[], metavar="PROGRAM")
    parser.add_argument("--grizzly", metavar="PATH")
    args = parser.parse_args(argv)
    sets = ["", *args.flags]
    grizzly = run.find_tools(args.grizzly)["grizzly"]
    programs = [p for p in sorted(run.PROGRAMS.iterdir())
                if p.is_dir() and p.name != "startup" and (not args.only or p.name in args.only)]
    print("| Program | No flags | " + " | ".join(f"`{f}`" for f in sets[1:]) + " |")
    print("| --- |" + " --- |" * len(sets), flush=True)
    logs = [0.0] * len(sets)
    for program in programs:
        with tempfile.TemporaryDirectory() as tmp:
            exes = []
            for i, flags in enumerate(sets):
                folder = Path(tmp) / str(i)
                folder.mkdir()
                exes.append(build(program, flags, grizzly, folder))
            stdin = run.make_input(program, False)
            times: list[list[float]] = [[] for _ in sets]
            for _ in range(args.runs):
                for t, exe in zip(times, exes):
                    t.append(run.run_once(exe, stdin).elapsed)
            sizes = [e.stat().st_size for e in exes]
        ratios = [quartile(t) / quartile(times[0]) for t in times]
        logs = [a + math.log(r) for a, r in zip(logs, ratios)]
        cells = [f"{quartile(times[0]) * 1000:.0f} ms, {sizes[0] / 1024:.0f} KB"]
        cells += [f"{r:.2f}, size {s / sizes[0]:.2f}" for r, s in zip(ratios[1:], sizes[1:])]
        print(f"| {program.name} | " + " | ".join(cells) + " |", flush=True)
    means = [f"{math.exp(x / len(programs)):.3f}" for x in logs]
    print("| Geometric mean | " + " | ".join(means) + " |")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
