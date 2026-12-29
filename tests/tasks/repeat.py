#!/usr/bin/env python3
"""The programs of tasks of the suite, many times in a row (SC-003 of
specs/028-tasks-and-channels): a program that depends on who runs first
gives a wrong result once in many runs.

    python3 tests/tasks/repeat.py [--grizzly target/release/grizzly] [--runs 1000] [--only p19]

It exits with 1 when a run does not give what the program says it must.
"""

import argparse
import os
import select
import subprocess
import sys
import tempfile
import threading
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


# A program of the suite that counts time leaves 50 ms, as Chapter 25's does
# before its deadline.
MARGIN = 0.05
again = []


def run(exe, want, witness):
    for left in range(4, -1, -1):
        start = time.perf_counter()
        wrong = once(exe, want)
        if not wrong:
            return None
        pause = witness.longest(start, time.perf_counter())
        # Only when it counts time, ended well and printed something else.
        if not (left and pause > MARGIN and want["time"] and wrong.startswith("exit code 0")):
            return f"while it ran the machine stopped for {pause * 1000:.0f} ms at most\n{wrong}"
        again.append(pause)


def once(exe, want):
    try:
        p = subprocess.run(
            [str(exe)], input=want["stdin"], capture_output=True,
            text=True, encoding="utf-8", errors="replace", timeout=120,
        )
    except subprocess.TimeoutExpired:
        return "it did not end in 120 s"
    if want["trap"]:
        kind, _, line = (part.strip() for part in want["trap"].partition("@"))
        told = [said for said in p.stderr.splitlines() if f"trap: {kind} at " in said]
        ok = p.returncode == 101 and any(said.endswith(f":{line}" if line else "") for said in told)
    else:
        ok = p.returncode == 0
    if ok and want["stdout"] is not None:
        ok = plain(p.stdout, want["any"]) == plain(want["stdout"], want["any"])
    return None if ok else f"exit code {p.returncode}\n{p.stdout}{p.stderr}"[:4000]


class Witness(threading.Thread):
    """A clock beside the programs: the longest time that the machine kept it
    from running. A program that counts time cannot do better."""

    def __init__(self):
        super().__init__(daemon=True)
        self.pauses = []

    def run(self):
        if hasattr(select, "kqueue"):
            # `sleep` comes late on this system, to save energy; a critical
            # timer (NOTE_CRITICAL) does not.
            queue = select.kqueue()
            timer = select.kevent(1, select.KQ_FILTER_TIMER, select.KQ_EV_ADD | select.KQ_EV_ONESHOT, 0x20, 2)
            wait = lambda: queue.control([timer], 1)
        else:
            wait = lambda: time.sleep(0.002)
        last = time.perf_counter()
        while True:
            wait()
            now = time.perf_counter()
            if now - last > 0.01:
                self.pauses.append((last, now))
            last = now

    def longest(self, start, end):
        return max((b - a for a, b in self.pauses if b > start and a < end), default=0)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--grizzly", default=str(ROOT / "target/release/grizzly"))
    parser.add_argument("--runs", type=int, default=1000)
    parser.add_argument("--only", default="", help="programs with this in the path")
    args = parser.parse_args()
    failed = False
    witness = Witness()
    witness.start()
    programs = []
    for kind in ("pass", "trap"):
        for path in sorted((ROOT / "tests/etapa-7" / kind).iterdir()):
            if path.is_dir():
                path = next(path.rglob("main.grz"))
            text = path.read_text(encoding="utf-8")
            if args.only in path.as_posix() and "import std.task" in text:
                programs.append((path, expected(text) | {"time": "import std.time" in text}))
    with tempfile.TemporaryDirectory() as tmp, ThreadPoolExecutor(2 * (os.cpu_count() or 1)) as pool:
        for n, (path, want) in enumerate(programs):
            exe = Path(tmp) / f"p{n}.exe"
            subprocess.run([args.grizzly, "build", str(path), "-o", str(exe), "--release"], check=True)
            start = time.perf_counter()
            again.clear()
            wrong = [w for w in pool.map(lambda _: run(exe, want, witness), range(args.runs)) if w]
            took = time.perf_counter() - start
            name = path.relative_to(ROOT / "tests/etapa-7").as_posix()
            print(f"{'FAIL' if wrong else 'ok  '} {name}: {args.runs - len(wrong)} of {args.runs}, {took:.0f} s", flush=True)
            if again:
                print(f"     {len(again)} run again: the machine stopped for up to {max(again) * 1000:.0f} ms", flush=True)
            if wrong:
                failed = True
                print(wrong[0])
                print("the others:", [w.splitlines()[0] for w in wrong[1:20]])
    sys.exit(failed)


if __name__ == "__main__":
    main()
