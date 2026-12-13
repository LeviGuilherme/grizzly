"""Cost of the always-on checks: each Grizzly program against its C version.

Both versions are compiled by the same C compiler with the same flags. The
Grizzly one is built by `grizzly build` with `GRIZZLY_CFLAGS=-O2`, which comes
after the driver's own `-O0` (kept for the debugger) and replaces it; the C one
gets `-g -O2` to match. The checks are counted in `grizzly emit-c` output.

A third version, "cold trap", compiles the same emitted C with the runtime's
trap function marked `noreturn` and `cold`, to show how much of the cost comes
from the C compiler not knowing that a trap ends the program. A pair whose outputs differ is
refused. The runs alternate between the two versions so machine noise falls
on both alike.

    python3 prototype/risk/cost/measure.py [--runs 30] [--grizzly PATH] [--out FILE]
"""
from __future__ import annotations

import argparse
import os
import platform
import re
import statistics
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
CC = os.environ.get("CC", "clang")
CFLAGS = ["-std=c11", "-g", "-O2"]

# Kinds of checks, by the runtime function each emitted check calls.
CHECK_KINDS = {
    "bounds": re.compile(r"\bgrz_(index_[su]|slice_check|bit_\w+|with_bit_\w+|field_check_\w+)\("),
    "overflow": re.compile(r"\bgrz_(add|sub|mul|neg)_\w+\("),
    "div": re.compile(r"\bgrz_(div|rem)_\w+\("),
    "convert": re.compile(r"\bgrz_from_[suf]_\w+\("),
    "shift": re.compile(r"\bgrz_sh[lr]_\w+\("),
}
UNCHECKED_ACCESS = re.compile(r"\.data\[\(size_t\)")
EMITTED_FILE = re.compile(r"^/\* ==== (\S+) ==== \*/$", re.MULTILINE)
TRAP_DECLARATION = "static void grz_trap(const char *kind, const char *file, int line) {"
COLD_TRAP_DECLARATION = (
    "__attribute__((noreturn, cold, noinline)) " + TRAP_DECLARATION
)


@dataclass(frozen=True)
class Program:
    name: str
    stdin: str
    what: str


def probe_input() -> str:
    verbs = ["read 4", "write 5 1", "!", "status", "reset all now", "write 12 7 3"]
    return "\n".join(verbs[i % len(verbs)] for i in range(2_000_000)) + "\n\n"


PROGRAMS = [
    Program("hailstone", "1000000\n", "Chapter 3: steps of every start below 1,000,000"),
    Program("probe", probe_input(), "Chapter 5: 2,000,000 command lines"),
    Program("ring_buffer", "100000000\n", "Chapter 7: 100,000,000 rounds"),
    Program("loop_proven", "2000000\n", "index proven in range"),
    Program("loop_runtime", "2000000\n", "index read at run time"),
]


def run(cmd: list[str], **kw) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, check=True, capture_output=True, text=True, **kw)


def text_size(exe: Path) -> int:
    out = run(["size", "-A", str(exe)]).stdout
    for line in out.splitlines():
        parts = line.split()
        if parts and parts[0] == ".text":
            return int(parts[1])
    raise RuntimeError(f"no .text section in {exe}")


def write_emitted(emitted: str, folder: Path, cold_trap: bool) -> list[Path]:
    """Split `grizzly emit-c` output into its files; return the C sources."""
    folder.mkdir(parents=True, exist_ok=True)
    marks = list(EMITTED_FILE.finditer(emitted))
    sources = []
    for i, mark in enumerate(marks):
        end = marks[i + 1].start() if i + 1 < len(marks) else len(emitted)
        text = emitted[mark.end():end].lstrip("\n")
        if cold_trap and mark.group(1) == "grz_rt.h":
            if TRAP_DECLARATION not in text:
                raise RuntimeError("the runtime's trap function changed; update TRAP_DECLARATION")
            text = text.replace(TRAP_DECLARATION, COLD_TRAP_DECLARATION)
        path = folder / mark.group(1)
        path.write_text(text)
        if path.suffix == ".c":
            sources.append(path)
    return sources


def user_code(c_source: str) -> str:
    """The part of the emitted C after the embedded runtime."""
    at = c_source.find("#line ")
    return c_source[at:] if at >= 0 else c_source


def count_checks(c_source: str) -> dict[str, int]:
    code = user_code(c_source)
    counts = {kind: len(rx.findall(code)) for kind, rx in CHECK_KINDS.items()}
    counts["unchecked accesses"] = len(UNCHECKED_ACCESS.findall(code))
    return counts


def time_once(exe: Path, stdin: str) -> tuple[float, str]:
    start = time.perf_counter()
    done = subprocess.run([str(exe)], input=stdin, capture_output=True, text=True, check=True)
    return time.perf_counter() - start, done.stdout


def quartiles(values: list[float]) -> tuple[float, float, float]:
    q = statistics.quantiles(values, n=4)
    return q[0], statistics.median(values), q[2]


def environment(grizzly: Path) -> list[str]:
    cpu = "unknown"
    cpuinfo = Path("/proc/cpuinfo")
    if cpuinfo.exists():
        for line in cpuinfo.read_text().splitlines():
            if line.startswith("model name"):
                cpu = line.split(":", 1)[1].strip()
                break
    commit = run(["git", "-C", str(ROOT), "rev-parse", "--short", "HEAD"]).stdout.strip()
    cc_version = run([CC, "--version"]).stdout.splitlines()[0]
    return [
        f"- Machine: {cpu}, {os.cpu_count()} logical processors",
        f"- System: {platform.system()} {platform.release()}",
        f"- C compiler: {cc_version}, flags `{' '.join(CFLAGS)}` for both versions",
        f"- Grizzly compiler: commit {commit} (`{grizzly.name} build` with `GRIZZLY_CFLAGS=-O2`)",
    ]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--runs", type=int, default=30)
    parser.add_argument("--grizzly", type=Path, default=ROOT / "target" / "release" / "grizzly")
    parser.add_argument("--out", type=Path, default=ROOT / "prototype" / "risk" / "results" / "cost.md")
    args = parser.parse_args()
    if args.runs < 5:
        parser.error("--runs must be at least 5")

    rows, check_rows = [], []
    with tempfile.TemporaryDirectory() as tmp_dir:
        tmp = Path(tmp_dir)
        for program in PROGRAMS:
            source = HERE / "programs" / f"{program.name}.grz"
            emitted = run([str(args.grizzly), "emit-c", str(source)], cwd=ROOT).stdout
            grz_exe, c_exe = tmp / f"{program.name}-grz", tmp / f"{program.name}-c"
            build_env = {**os.environ, "CC": CC, "GRIZZLY_CFLAGS": "-O2"}
            run([str(args.grizzly), "build", str(source), "-o", str(grz_exe)], cwd=ROOT, env=build_env)
            run([CC, *CFLAGS, "-o", str(c_exe), str(HERE / "c" / f"{program.name}.c")])
            cold_exe = tmp / f"{program.name}-cold"
            cold_dir = tmp / f"{program.name}-cold-src"
            cold_sources = write_emitted(emitted, cold_dir, cold_trap=True)
            run([CC, *CFLAGS, "-w", "-I", str(cold_dir), *map(str, cold_sources), "-o", str(cold_exe)])

            exes = {"grizzly": grz_exe, "cold trap": cold_exe, "c": c_exe}
            outputs = {name: time_once(exe, program.stdin)[1] for name, exe in exes.items()}
            if len(set(outputs.values())) != 1:
                print(f"{program.name}: outputs differ, not measured: {outputs!r}", file=sys.stderr)
                return 1
            print(f"{program.name}: outputs match ({outputs['c'].strip()})", flush=True)

            times: dict[str, list[float]] = {name: [] for name in exes}
            for _ in range(args.runs):
                for name, exe in exes.items():
                    times[name].append(time_once(exe, program.stdin)[0])
            stats = {name: quartiles(values) for name, values in times.items()}

            def cell(name: str) -> str:
                lo, med, hi = stats[name]
                return f"{med * 1000:.1f} ({lo * 1000:.1f}–{hi * 1000:.1f})"

            c_med = stats["c"][1]
            g_size, c_size = text_size(grz_exe), text_size(c_exe)
            rows.append(
                f"| {program.name} | {program.what} | {cell('grizzly')} | {cell('cold trap')} | {cell('c')} "
                f"| {stats['grizzly'][1] / c_med:.2f} | {stats['cold trap'][1] / c_med:.2f} "
                f"| {g_size} | {c_size} | {g_size / c_size:.2f} |"
            )
            counts = count_checks(emitted)
            check_rows.append(f"| {program.name} | " + " | ".join(str(v) for v in counts.values()) + " |")
            print(rows[-1], flush=True)

    kinds = list(CHECK_KINDS) + ["unchecked accesses"]
    lines = [
        "# Cost of the always-on checks",
        "",
        *environment(args.grizzly),
        f"- Runs: {args.runs} per version, the three versions alternating; time is the median with the interquartile range, in milliseconds, including process start",
        "",
        "| Program | Work | Grizzly ms | Cold trap ms | C ms | Ratio | Cold trap ratio | Grizzly .text | C .text | Size ratio |",
        "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |",
        *rows,
        "",
        "Checks left in the generated C, by kind (call sites in the program's own code, runtime excluded):",
        "",
        "| Program | " + " | ".join(kinds) + " |",
        "| --- | " + " | ".join("---" for _ in kinds) + " |",
        *check_rows,
        "",
    ]
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text("\n".join(lines))
    print(f"written {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
