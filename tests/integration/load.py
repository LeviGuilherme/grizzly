"""The service of the round under load (ADR-0030).

    python3 tests/integration/load.py --seconds 60 --seed 1

Builds tests/integration/service/service.grz and keeps it busy with requests
of every kind, some of which make the task that takes them trap. It holds the
service to four things:

  answers  each request gets its own answer, once, and the right one; the
           requests that trap are the ones made to, no other;
  going    an answer never takes more than STALL seconds;
  memory   on Linux, what the program holds after the first fifth of the time
           does not grow until the end, nor does its number of threads;
  end      when the input ends the service answers what is left, stops its
           tasks and ends with 0.

It runs the release build for two fifths of the time, and the development
build and, off Windows, the ones with the sanitizers for one fifth each: the
address and undefined-behaviour ones, with the leaks at the end, and the
thread one. The memory of a build with sanitizers is theirs, so it is not
judged.
"""

import argparse
import os
import random
import re
import subprocess
import sys
import tempfile
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
SERVICE = os.path.join(HERE, "service", "service.grz")

# Requests sent and not answered yet: enough for every task to have work and
# for the two channels of the service to fill.
IN_FLIGHT = 64
STALL = 20
# One request in this many traps the task that takes it.
FAILS_ONE_IN = 50
SAMPLE_SECONDS = 0.25
WARM_UP = 0.2
# How much the memory may move after the warm-up: the heap of the system
# keeps freed pieces, so it is not flat, but it must not follow the requests.
GROWTH = 0.10
GROWTH_KB = 2048
EXTRA_THREADS = 1

WORDS = ("água", "são", "parafuso", "rust", "x", "tasks", "grizzly", "a", "channel", "ção")


def request(rng):
    """A request and its answer, None when it must trap."""
    if rng.randrange(FAILS_ONE_IN) == 0:
        return "fail 0", None
    kind = rng.randrange(10)
    if kind < 5:
        n = rng.randrange(0, 3000)
        return f"sum {n}", str(n * (n + 1) // 2)
    if kind < 9:
        many = rng.randrange(1, 20)
        return "words " + " ".join(rng.choice(WORDS) for _ in range(many)), str(many)
    return "bad", "unknown"


def status_of(pid):
    """(resident memory in KB, threads) of a process, or None off Linux."""
    try:
        with open(f"/proc/{pid}/status", encoding="ascii", errors="replace") as f:
            text = f.read()
        return int(re.search(r"VmRSS:\s+(\d+)", text).group(1)), int(re.search(r"Threads:\s+(\d+)", text).group(1))
    except (OSError, AttributeError):
        return None


def judge(sent, answers, failures, end, code):
    """What is wrong with the answers of a run, as a list of sentences.
    `sent` is the expected answer of each request, in order, and `answers`
    the ones received as (line, answer)."""
    wrong = []
    got = {}
    for line, answer in answers:
        if line in got:
            wrong.append(f"request {line} was answered twice")
        got[line] = answer
    for line, want in enumerate(sent, 1):
        have = got.pop(line, None)
        if want is None and have is not None:
            wrong.append(f"request {line} should have trapped and answered {have!r}")
        elif want is not None and have is None:
            wrong.append(f"request {line} was not answered")
        elif have != want:
            wrong.append(f"request {line} answered {have!r}, not {want!r}")
    wrong += [f"an answer for request {line}, which was not sent" for line in got]
    traps = sum(1 for want in sent if want is None)
    if failures != traps:
        wrong.append(f"{failures} failures reported, {traps} requests made to trap")
    if code != 0:
        wrong.append(f"the service ended with {code}")
    want_end = f"end: {len(sent)} lines, {len(sent) - traps} answers, {traps} failures"
    if not (end or "").startswith(want_end):
        wrong.append(f"the last line was {end!r}, not `{want_end}...`")
    return wrong


def grows(samples, memory=True):
    """What is wrong with the memory and the threads of a run. `samples` are
    (part of the time, KB, threads)."""
    early = [s for s in samples if WARM_UP <= s[0] < 0.5]
    late = [s for s in samples if s[0] >= 0.75]
    if not early or not late:
        return []
    wrong = []
    before, after = max(s[1] for s in early), max(s[1] for s in late)
    if memory and after > before * (1 + GROWTH) + GROWTH_KB:
        wrong.append(f"the memory went from {before} KB to {after} KB")
    before, after = max(s[2] for s in early), max(s[2] for s in late)
    if after > before + EXTRA_THREADS:
        wrong.append(f"the threads went from {before} to {after}")
    return wrong


def drive(exe, seconds, seed, memory=True):
    """Keeps the service busy for `seconds`; returns (problems, summary)."""
    rng = random.Random(seed)
    with tempfile.TemporaryFile() as errors:
        proc = subprocess.Popen([exe], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=errors)
        sent, answers, samples = [], [], []
        failures, end = 0, None
        slots = threading.Semaphore(IN_FLIGHT)
        stopped = threading.Event()
        problems = []
        start = time.monotonic()

        def write():
            try:
                while time.monotonic() - start < seconds and not stopped.is_set():
                    # Bursts and pauses, so that the tasks also sleep and wake.
                    for _ in range(rng.randrange(1, 400)):
                        if slots.acquire(blocking=False):
                            pass
                        elif not (proc.stdin.flush() or slots.acquire(timeout=STALL)):
                            problems.append(f"no answer in {STALL} s, with {IN_FLIGHT} requests waiting")
                            proc.kill()
                            return
                        text, want = request(rng)
                        sent.append(want)
                        proc.stdin.write(text.encode("utf-8") + b"\n")
                    proc.stdin.flush()
                    if rng.randrange(8) == 0:
                        time.sleep(rng.random() * 0.02)
            except OSError as e:
                problems.append(f"the service stopped reading: {e}")
            finally:
                try:
                    proc.stdin.close()
                except OSError:
                    pass

        def watch():
            while not stopped.wait(SAMPLE_SECONDS):
                now = status_of(proc.pid)
                part = (time.monotonic() - start) / seconds
                if now is not None and part <= 1:
                    samples.append((part, *now))

        threads = [threading.Thread(target=write, daemon=True), threading.Thread(target=watch, daemon=True)]
        for t in threads:
            t.start()
        # The end has a limit too: the time of the load and one stall more.
        killer = threading.Timer(seconds + 3 * STALL, proc.kill)
        killer.start()
        for raw in proc.stdout:
            line = raw.decode("utf-8", errors="replace").rstrip("\r\n")
            if line.startswith("end: "):
                end = line
                continue
            if line.startswith("failed "):
                failures += 1
                if line != "failed div":
                    problems.append(f"a task failed with {line!r}")
            else:
                number, _, answer = line.partition(" ")
                if not number.isdigit():
                    problems.append(f"a line that is no answer: {line!r}")
                    continue
                answers.append((int(number), answer))
            slots.release()
        proc.stdout.close()
        code = proc.wait()
        killer.cancel()
        stopped.set()
        for t in threads:
            t.join()
        errors.seek(0)
        # Each trap writes its line; anything else is a report of a sanitizer.
        noise = [l for l in errors.read().decode("utf-8", errors="replace").splitlines() if not l.startswith("trap: div at ")]
    problems += judge(sent, answers, failures, end, code) + grows(samples, memory)
    if noise:
        problems.append("the service wrote:\n" + "\n".join(noise[:40]))
    summary = f"{len(sent)} requests, {failures} of them traps, in {seconds:.0f} s (seed {seed})"
    if samples:
        kb = [s[1] for s in samples]
        summary += f"; memory at most {max(kb)} KB, {kb[-1]} KB at the end; at most {max(s[2] for s in samples)} threads"
    return problems, summary


BUILDS = (
    ("release", ["--release"], "", 0.4),
    ("development", [], "", 0.2),
    ("address sanitizer", [], "-fsanitize=address,undefined -fno-sanitize-recover=all -fno-omit-frame-pointer", 0.2),
    ("thread sanitizer", [], "-fsanitize=thread", 0.2),
)


def run(seconds, seed, grizzly):
    """Every build under load; returns [(build, problems, summary)]."""
    results = []
    with tempfile.TemporaryDirectory(prefix="grz-load-") as work:
        builds = [b for b in BUILDS if not (b[2] and os.name == "nt")]
        whole = sum(b[3] for b in builds)
        for n, (name, options, flags, part) in enumerate(builds):
            exe = os.path.join(work, f"service{n}" + (".exe" if os.name == "nt" else ""))
            env = dict(os.environ, **({"GRIZZLY_CFLAGS": flags} if flags else {}))
            build = subprocess.run([grizzly, "build", *options, SERVICE, "-o", exe], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, env=env)
            if build.returncode != 0:
                results.append((name, ["it does not build:\n" + build.stdout.decode("utf-8", errors="replace")], "not run"))
                continue
            problems, summary = drive(exe, seconds * part / whole, seed + n, memory=not flags)
            results.append((name, problems, summary))
    return results


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--seconds", type=int, default=60, help="the time of the load, all the builds together")
    parser.add_argument("--seed", type=int, default=None, help="the seed of the requests, to repeat a run")
    parser.add_argument("--grizzly", default=os.path.join(ROOT, "target", "debug", "grizzly"), help="the compiler")
    args = parser.parse_args(argv)
    seed = args.seed if args.seed is not None else int(time.time())
    bad = False
    for name, problems, summary in run(args.seconds, seed, args.grizzly):
        print(f"{name}: {'ok' if not problems else 'FAILED'}: {summary}")
        for p in problems[:10]:
            print(f"  {p}")
        bad = bad or bool(problems)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
