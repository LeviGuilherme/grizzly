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
# The ones that end in `_in` have stacks of the calculated size, and the work of
# Go is the one of the same name without it. `library` is not in Go's program:
# the two kinds of group are beside each other (SC-005 of
# specs/030-calculated-stacks).
WORK = [
    ("ping", 300_000, "A value that goes and comes"),
    ("start", 300_000, "A task created and ended"),
    ("start_in", 300_000, "The same in `task.group_in`"),
    ("stream", 3_000_000, "A value through a channel of 64"),
    ("lock", 10_000_000, "A lock nobody else wants"),
    ("contend", 4_000_000, "A lock that four tasks want"),
    ("add", 20_000_000, "A sum to an atomic"),
]
LIBRARY = 10_000_000
ASLEEP = 10_000


def seconds(exe, what, times):
    start = time.perf_counter()
    subprocess.run([str(exe), what, str(times)], check=True)
    return time.perf_counter() - start


def peak(exe, what, times):
    """The most memory `times` sleeping tasks had, in bytes. It is read while
    they sleep: the number the system keeps for a process that ended counts
    this one too, from before the program took its place."""
    most = 0
    with subprocess.Popen([str(exe), what, str(times)]) as p:
        while p.poll() is None:
            try:
                status = Path(f"/proc/{p.pid}/status").read_text()
            except OSError:
                break
            if "VmHWM" in status and Path(f"/proc/{p.pid}/exe").resolve() == exe.resolve():
                most = int(status.split("VmHWM:")[1].split()[0]) * 1024
            time.sleep(0.01)
    if p.returncode != 0:
        sys.exit(f"{exe} {what} {times}: status {p.returncode}")
    return most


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
                    work = what.removesuffix("_in") if exe == go else what
                    took[exe].append(seconds(exe, work, times))
                    empty[exe].append(seconds(exe, work, 0))
            each = {
                e: (statistics.median(took[e]) - statistics.median(empty[e])) / times * 1e9 for e in took
            }
            print(f"| {name} | {each[grz]:.1f} ns | {each[go]:.1f} ns | {each[grz] / each[go]:.2f} |", flush=True)
        if sys.platform == "linux" and (not args.only or "asleep" in args.only):
            def each(exe, what):
                return (peak(exe, what, ASLEEP) - peak(exe, what, 1)) / (ASLEEP - 1) / 1024

            base = each(go, "asleep")
            for what, name in (("asleep", ""), ("asleep_in", " in `task.group_in`")):
                own = each(grz, what)
                print(
                    f"| Memory of a task asleep{name}, of {ASLEEP:,} | {own:.1f} KiB | {base:.1f} KiB "
                    f"| {own / base:.2f} |"
                )
        if not args.only or "library" in args.only:
            took = {what: [] for what in ("library", "library_in")}
            for _ in range(args.runs):
                for what, times in took.items():
                    times.append(seconds(grz, what, LIBRARY))
            each = [statistics.median(t) / LIBRARY * 1e9 for t in took.values()]
            # A `List` of one element: a `malloc` and a `free`.
            print(
                f"\nTwo calls of the C library: {each[0]:.1f} ns in `task.group()`, "
                f"{each[1]:.1f} ns in `task.group_in`"
            )


if __name__ == "__main__":
    main()
