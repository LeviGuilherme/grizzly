#!/usr/bin/env python3
"""Compares Grizzly with C and Rust with the code at more than one place.

    python3 bench/places.py
    python3 bench/places.py --runs 20 --only ring_buffer

The time of a small loop can change by a fifth with the address where its
instructions fall, and any change to a program or to a compiler moves them. So
each version is linked four times, with its functions 0, 16, 32 and 48 bytes
further on: the four builds of every version run in turns, and what is compared
is the mean of the four best times, with the best and the worst place beside
it. Linux on x86_64 and arm64 only.
"""
from __future__ import annotations

import argparse
import math
import os
import random
import shlex
import subprocess
import sys
import tempfile
from pathlib import Path

import run

PLACES = (0, 16, 32, 48)
LANGS = ("grizzly", "c", "rust")

# Bytes that nothing uses, which the linker keeps because of `R`. One linker puts
# `.text.unlikely` before the other functions, another follows the order of
# the files, so the object also comes first.
PAD = """    .section .text.unlikely.pad,"axR",@progbits
    .p2align 6
    .skip {size}, 0
    .section .note.GNU-stack,"",@progbits
"""
LINKER = """#!/bin/sh
case " $* " in *" -c "*) exec {cc} "$@" ;; esac
exec {cc} {pad} "$@"
"""


def linkers(folder: Path, cc: list[str]) -> list[Path]:
    """The C compiler as a command that links with the code at each place."""
    out = []
    for place in PLACES:
        source, pad = folder / f"pad{place}.s", folder / f"pad{place}.o"
        source.write_text(PAD.format(size=64 + place), encoding="ascii")
        subprocess.run([*cc, "-c", str(source), "-o", str(pad)], check=True)
        out.append(folder / f"cc{place}")
        out[-1].write_text(LINKER.format(cc=shlex.join(cc), pad=shlex.quote(str(pad))), encoding="utf-8")
        out[-1].chmod(0o755)
    return out


def build(program: Path, lang: str, cc: Path, tools: dict[str, list[str]], exe: Path) -> None:
    version = run.Version(lang, {"grizzly": "grz", "c": "c", "rust": "rs"}[lang])
    source = [str(p) for p in run.sources(program, version)]
    cmd = {
        "grizzly": [*tools["grizzly"], "build", "--release"],
        "c": [str(cc), "-std=c11", "-O2"],
        "rust": [*tools["rustc"], "-C", "opt-level=3", "-C", "overflow-checks=off",
                 "-C", f"linker={cc}", "--edition", "2021"],
    }[lang]
    subprocess.run([*cmd, *source, "-o", str(exe)], env=dict(os.environ, CC=str(cc)), check=True,
                   capture_output=True)


def summary(times: list[list[float]]) -> tuple[float, float, float]:
    """The mean, the lowest and the highest of the best time of each place."""
    best = [min(t) for t in times]
    return sum(best) / len(best), min(best), max(best)


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--runs", type=int, default=10, help="runs of each build")
    parser.add_argument("--only", action="append", default=[], metavar="PROGRAM")
    parser.add_argument("--grizzly", metavar="PATH")
    args = parser.parse_args(argv)
    if not sys.platform.startswith("linux"):
        parser.error("only on Linux")
    tools = run.find_tools(args.grizzly)
    programs = [p for p in sorted(run.PROGRAMS.iterdir())
                if p.is_dir() and p.name != "startup" and (not args.only or p.name in args.only)]
    print(f"Processor: {run.processor()}. Milliseconds: the mean of the places (the best to the worst).\n")
    print("| Program | Grizzly | C | Rust | Grizzly / C | Grizzly / Rust |")
    print("| --- | --- | --- | --- | --- | --- |", flush=True)
    logs = {"c": 0.0, "rust": 0.0}
    for program in programs:
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            builds = []
            for i, cc in enumerate(linkers(folder, tools["cc"])):
                for lang in LANGS:
                    exe = folder / f"{lang}{i}"
                    build(program, lang, cc, tools, exe)
                    builds.append((lang, i, exe))
            stdin = run.make_input(program, False)
            times = {lang: [[] for _ in PLACES] for lang in LANGS}
            for _ in range(args.runs):
                random.shuffle(builds)
                for lang, i, exe in builds:
                    times[lang][i].append(run.run_once(exe, stdin).elapsed)
        found = {lang: summary(times[lang]) for lang in LANGS}
        cells = [f"{m * 1000:.0f} ({a * 1000:.0f} to {b * 1000:.0f})" for m, a, b in found.values()]
        for lang in logs:
            ratio = found["grizzly"][0] / found[lang][0]
            logs[lang] += math.log(ratio)
            cells.append(f"{ratio:.2f}")
        print(f"| {program.name} | " + " | ".join(cells) + " |", flush=True)
    means = [f"{math.exp(x / len(programs)):.2f}" for x in logs.values()]
    print("| Geometric mean | | | | " + " | ".join(means) + " |")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
