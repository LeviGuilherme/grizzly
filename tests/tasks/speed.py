#!/usr/bin/env python3
"""Tasks and channels beside Go's (SC-005 and SC-006 of
specs/028-tasks-and-channels): the same work in tests/tasks/speed/speed.grz
and speed.go, each time the median of some runs, less the time of a run with
nothing to do.

    python3 tests/tasks/speed.py [--grizzly target/release/grizzly] [--runs 11]

It needs `go` on the PATH. The memory is measured on Linux only.
"""

import argparse
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SOURCES = ROOT / "tests/tasks/speed"

# What is measured, how many times one run does it, and its name in the table.
WORK = [
    ("ping", 300_000, "A value that goes and comes"),
    ("start", 300_000, "A task created and ended"),
    ("stream", 3_000_000, "A value through a channel of 64"),
    ("lock", 10_000_000, "A lock nobody else wants"),
    ("contend", 4_000_000, "A lock that four tasks want"),
    ("add", 20_000_000, "A sum to an atomic"),
]
ASLEEP = 10_000


def seconds(exe, what, times):
    start = time.perf_counter()
    subprocess.run([str(exe), what, str(times)], check=True)
    return time.perf_counter() - start


def peak(exe, times):
    """The most memory `times` sleeping tasks had, in bytes."""
    import os

    pid = os.posix_spawn(str(exe), [str(exe), "asleep", str(times)], os.environ)
    _, status, used = os.wait4(pid, 0)
    if status != 0:
        sys.exit(f"{exe} asleep {times}: status {status}")
    return used.ru_maxrss * 1024


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--grizzly", default=str(ROOT / "target/release/grizzly"))
    parser.add_argument("--runs", type=int, default=11)
    parser.add_argument("--only", nargs="*", help="what to measure, as `lock add`")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        grz, go = Path(tmp) / "speed-grz.exe", Path(tmp) / "speed-go.exe"
        subprocess.run(
            [args.grizzly, "build", str(SOURCES / "speed.grz"), "-o", str(grz), "--release"], check=True
        )
        subprocess.run(["go", "build", "-o", str(go), str(SOURCES / "speed.go")], check=True)
        print("| | Grizzly | Go | Grizzly / Go |\n| --- | --- | --- | --- |")
        for what, times, name in (w for w in WORK if not args.only or w[0] in args.only):
            took = {grz: [], go: []}
            empty = {grz: [], go: []}
            # One after the other, so that a slow moment is of both.
            for _ in range(args.runs):
                for exe in (grz, go):
                    took[exe].append(seconds(exe, what, times))
                    empty[exe].append(seconds(exe, what, 0))
            each = {
                e: (statistics.median(took[e]) - statistics.median(empty[e])) / times * 1e9 for e in took
            }
            print(f"| {name} | {each[grz]:.1f} ns | {each[go]:.1f} ns | {each[grz] / each[go]:.2f} |", flush=True)
        if sys.platform == "linux" and not args.only:
            each = {e: (peak(e, ASLEEP) - peak(e, 0)) / ASLEEP / 1024 for e in (grz, go)}
            print(
                f"| Memory of a task asleep, of {ASLEEP:,} | {each[grz]:.1f} KiB | {each[go]:.1f} KiB "
                f"| {each[grz] / each[go]:.2f} |"
            )


if __name__ == "__main__":
    main()
