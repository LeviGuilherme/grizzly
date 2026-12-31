#!/usr/bin/env python3
"""Runs the programs of tests/boards/long in the emulators, both at the same
time: ten minutes of tasks that calculate, talk and are interrupted. Each one
checks its own results, and a wrong one is a trap.

    python3 tests/boards/long.py [--grizzly target/debug/grizzly] [--seconds 600]

GRIZZLY_BOARDS is the folder of the toolchains, as in tests/boards.rs. Exits
with 1 when a program does not reach its end.
"""

import argparse
import os
import subprocess
import sys
import tempfile
import threading

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
HERE = os.path.join(ROOT, "tests", "boards", "long")
LIMIT = "SECONDS = 600"


def feed(pipe):
    """What the serial port of the Uno receives never stops."""
    try:
        while True:
            pipe.write(b"y\n" * 64)
            pipe.flush()
    except OSError:
        pass


def run(grizzly, target, program, seconds, folder, ends):
    with open(os.path.join(HERE, program), encoding="utf-8") as f:
        text = f.read()
    if LIMIT not in text:
        ends[target] = (1, f"{program} does not say `{LIMIT}`")
        return
    path = os.path.join(folder, program)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(text.replace(LIMIT, f"SECONDS = {seconds}"))
    p = subprocess.Popen(
        [grizzly, "run", "--target", target, path],
        bufsize=0,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        env=dict(os.environ, GRIZZLY_BOARD_SUITE="1"),
    )
    if target == "atmega328p":
        threading.Thread(target=feed, args=(p.stdin,), daemon=True).start()
    out = []
    reader = threading.Thread(target=lambda: out.append(p.stdout.read()), daemon=True)
    reader.start()
    try:
        code = p.wait(timeout=seconds * 2 + 120)
    except subprocess.TimeoutExpired:
        p.kill()
        code = 124
    reader.join(5)
    ends[target] = (code, (out[0] if out else b"").decode("utf-8", "replace"))


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    exe = "grizzly.exe" if os.name == "nt" else "grizzly"
    parser.add_argument("--grizzly", default=os.path.join(ROOT, "target", "debug", exe))
    parser.add_argument("--seconds", type=int, default=600)
    args = parser.parse_args()
    ends = {}
    with tempfile.TemporaryDirectory() as folder:
        both = [
            threading.Thread(target=run, args=(args.grizzly, target, program, args.seconds, folder, ends))
            for target, program in (("esp32s3", "esp32.grz"), ("atmega328p", "uno.grz"))
        ]
        for t in both:
            t.start()
        for t in both:
            t.join()
    for target in sorted(ends):
        code, out = ends[target]
        print(f"{target}: {'reached its end' if code == 0 else f'exit {code}'}\n{out[-1500:]}")
    return 0 if len(ends) == 2 and all(code == 0 for code, _ in ends.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
