#!/usr/bin/env python3
"""The runtime of the tasks on its own: builds tests/tasks/runtime.c with
src/rt/grz_sched.c and runs every case, some of them many times.

    python3 tests/tasks/run.py [--cc clang] [--sanitizer address|thread]

It exits with 1 when a case does not do what it must.
"""

import argparse
import os
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

# The case, how many times it runs, and the trap that ends it, if one does.
CASES = [
    ("ping", 1, None),
    ("lock", 5, None),
    ("turns", 50, None),
    ("start", 5, None),
    ("loops", 5, None),
    ("many", 5, None),
    ("select", 5, None),
    ("sleep", 2, None),
    ("late", 5, None),
    ("alarm", 3, None),
    ("wander", 10, None),
    ("stop", 500, None),
    ("stack", 1, "trap: stack at task.grz:7"),
    ("main-stack", 1, "trap: stack at main.grz:3"),
    ("deadlock", 1, "trap: deadlock at "),
]


def run(exe, case, runner):
    name, times, trap = case
    try:
        p = subprocess.run(
            [*runner, str(exe), name, str(times)],
            capture_output=True, text=True, errors="replace", timeout=120,
        )
    except subprocess.TimeoutExpired:
        return name, False, "it did not end in 120 s"
    if trap:
        ok = p.returncode == 101 and p.stderr.startswith(trap)
    else:
        ok = p.returncode == 0 and "WARNING" not in p.stderr
    said = (p.stdout + p.stderr).strip()
    return name, ok, said if ok else f"exit code {p.returncode}\n{said[:4000]}"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--cc", default=os.environ.get("CC", "clang"))
    parser.add_argument("--sanitizer", choices=["address", "thread"])
    parser.add_argument("--runner", default="", help="a program that runs the test, as an emulator")
    args = parser.parse_args()
    flags = ["-std=c11", "-Wall", "-Wextra", "-Werror", "-g"]
    if os.name != "nt":
        flags.append("-pthread")
    kinds = [("-O2",), ("-O0",)]
    if args.sanitizer:
        kinds = [("-O1", f"-fsanitize={args.sanitizer}")]
    failed = False
    with tempfile.TemporaryDirectory() as tmp:
        for kind in kinds:
            exe = Path(tmp) / ("runtime" + "".join(kind).replace("=", "-") + ".exe")
            subprocess.run(
                [*args.cc.split(), *flags, *kind, "-I", str(ROOT / "src/rt"),
                 str(ROOT / "tests/tasks/runtime.c"), str(ROOT / "src/rt/grz_sched.c"), "-o", str(exe)],
                check=True,
            )
            # Two at a time: each case has a thread for every processor.
            with ThreadPoolExecutor(2) as pool:
                for name, ok, said in pool.map(lambda c: run(exe, c, args.runner.split()), CASES):
                    failed |= not ok
                    print(f"{'ok  ' if ok else 'FAIL'} {' '.join(kind)} {name}: {said}", flush=True)
    sys.exit(failed)


if __name__ == "__main__":
    main()
