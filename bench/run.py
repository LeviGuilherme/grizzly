"""The performance suite: each program of bench/programs in Grizzly, C, C++,
Rust, Go and Blood, built and timed the same way.

    python3 bench/run.py [--runs N] [--quick] [--only NAME] [--grizzly PATH]
                         [--compare FILE] [--save VERSION]

Every version of a program is built once (Grizzly with `grizzly build
--release`, C with `-std=c11 -O2`, C++ with `-std=c++20 -O2`, Rust with `-C
opt-level=3` with and without overflow checks, Go with `go build`), its output
is checked against the C
version's, and then the versions run alternately, so noise on the machine falls
on all of them alike. The table shows the median, the interquartile range and
the ratio of each version to C. A language that is not installed is left out.

A program is `<name>.<ext>` in its folder, one per language. A program made of
several files has more of them beside it: every `.c` file of the folder is
built into the C version, every `.cpp` file into the C++ one, every `.go` file
into the Go one; Rust finds its modules from `<name>.rs`; Grizzly builds the
folder from `main.grz` when there is one.

The programs of bench/tasks start tasks, which C does not have: each is
written in Grizzly, Go and Blood, and Go takes the place of C in what is said
here. They have a table of their own.

Besides time, each version reports its peak resident memory (the median over
its runs, left out on Windows), the size of its executable as built, the median
time of three builds from a clean folder, the spread of its run times (the
slowest run over the median) and the lines of its source, blank lines and lines
that are only a comment left out.

`--quick` builds once and checks the outputs with a small input and times
nothing.
`--save VERSION` writes bench/results/VERSION.md and .json. `--compare FILE`
reads a saved .json and marks the programs whose Grizzly to C ratio got worse
by more than the larger of 5% and the measured spread. Regressions never
change the exit code: 0 on success, 1 when a build fails or outputs differ,
2 on bad arguments.
"""
from __future__ import annotations

import argparse
import atexit
import datetime
import hashlib
import json
import os
import platform
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass, field
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
PROGRAMS = HERE / "programs"
TASKS = HERE / "tasks"
LABEL = {"c": "C", "go": "Go"}  # what a reference is called in a table
RESULTS = HERE / "results"
SLOWER_BY = 0.05  # a ratio that grows by more than this, and more than the noise, is marked
SHORT_RUN = 0.1  # seconds; a median below this is too short to measure well
MEANT_SHORT = {"startup"}  # programs that measure the start of a process, short on purpose
# Blood is pre-alpha and breaks compatibility between versions, so the suite's
# programs are written for one version and the row is left out with any other.
BLOOD_VERSION = "0.0.23"


@dataclass
class Version:
    """One way of building a program."""

    lang: str  # the row's name: grizzly, grizzly-exact, c, cpp, rust, rust-checked, go, blood
    source: str  # file extension of the source
    exe: Path | None = None
    times: list[float] = field(default_factory=list)
    peaks_kb: list[int] = field(default_factory=list)
    builds: list[float] = field(default_factory=list)


def median_iqr(times: list[float]) -> tuple[float, float]:
    """The median and the interquartile range of the run times."""
    if len(times) < 2:
        return (times[0] if times else 0.0), 0.0
    q = statistics.quantiles(times, n=4, method="inclusive")
    return statistics.median(times), q[2] - q[0]


def regressed(old_ratio: float, old_iqr: float, old_median: float,
              new_ratio: float, new_iqr: float, new_median: float) -> bool:
    """Whether a Grizzly to C ratio got worse beyond the noise: by more than
    5%, and by more than the spread of both runs relative to their medians."""
    if old_ratio <= 0:
        return False
    growth = new_ratio / old_ratio - 1
    noise = (old_iqr / old_median if old_median else 0) + (new_iqr / new_median if new_median else 0)
    return growth > max(SLOWER_BY, noise)


def tool_version(cmd: list[str]) -> str | None:
    try:
        out = subprocess.run(cmd, capture_output=True, text=True, check=True)
    except (OSError, subprocess.CalledProcessError):
        return None
    return (out.stdout or out.stderr).strip().splitlines()[0]


def find_tools(grizzly: str | None) -> dict[str, list[str]]:
    """The command of each tool that is installed."""
    tools: dict[str, list[str]] = {}
    cc = os.environ.get("CC", "clang")
    if shutil.which(cc):
        tools["cc"] = [cc]
    cxx = os.environ.get("CXX") or next((c for c in ("clang++", "g++") if shutil.which(c)), None)
    if cxx and shutil.which(cxx):
        tools["cxx"] = [cxx]
    if grizzly:
        tools["grizzly"] = [grizzly]
    else:
        built = ROOT / "target" / "release" / ("grizzly" + (".exe" if os.name == "nt" else ""))
        if not built.exists():
            subprocess.run(["cargo", "build", "--release", "--quiet"], cwd=ROOT, check=True)
        tools["grizzly"] = [str(built)]
    if shutil.which("rustc"):
        tools["rustc"] = ["rustc"]
    if shutil.which("go"):
        tools["go"] = ["go"]
    if blood_installed():
        tools["blood"] = ["blood"]
    return tools


def blood_installed() -> bool:
    """Whether `blood` is on the PATH at the pinned version, on Linux or macOS
    (its Windows support is experimental)."""
    if os.name == "nt" or not shutil.which("blood"):
        return False
    found = tool_version(["blood", "--version"]) or ""
    if BLOOD_VERSION not in found.split() and f"v{BLOOD_VERSION}" not in found.split():
        print(f"left out: blood is '{found}', the suite is written for {BLOOD_VERSION}")
        return False
    return True


def programs_in(folder: Path, only: str | None) -> list[Path]:
    return sorted(p for p in folder.iterdir() if p.is_dir() and (not only or only in p.name))


def versions_for(tools: dict[str, list[str]], reference: str = "c") -> list[Version]:
    """The versions of a program, its reference first."""
    if reference == "go":
        found = [Version("go", "go"), Version("grizzly", "grz")]
        return found + [Version("blood", "blood")] if "blood" in tools else found
    found = [Version("c", "c"), Version("grizzly", "grz")]
    if "cxx" in tools:
        found.append(Version("cpp", "cpp"))
    if "rustc" in tools:
        found += [Version("rust", "rs"), Version("rust-checked", "rs")]
    if "go" in tools:
        found.append(Version("go", "go"))
    if "blood" in tools:
        found.append(Version("blood", "blood"))
    return found


def written(program: Path, versions: list[Version]) -> list[Version]:
    """The versions that have a source in the program's folder. Only Blood may
    lack one: a program it cannot express is listed in the folder's
    `blood.missing`, a line with the reason, and never left out in silence."""
    kept = []
    for v in versions:
        if v.lang == "blood" and not (program / f"{program.name}.blood").exists():
            reason = program / "blood.missing"
            if not reason.exists():
                raise RuntimeError(f"{program.name}: no {program.name}.blood and no blood.missing with the reason")
            print(f"not written in blood: {program.name}: {reason.read_text(encoding='utf-8').strip()}")
            continue
        kept.append(v)
        # A program whose subject is the stack of each task has a second
        # Grizzly row, the same with `task.group_in`: stacks of the exact size.
        if v.lang == "grizzly" and (program / f"{program.name}.{EXACT}").exists():
            kept.append(Version("grizzly-exact", EXACT))
    return kept


EXACT = "exact.grz"  # the source of the row `grizzly-exact`, beside the program's


def sources(program: Path, version: Version) -> list[Path]:
    """What is handed to the compiler: the program's file, then the other files
    of its language in the folder, for C, C++ and Go; the folder itself for a
    Grizzly program with a `main.grz`, or that is a package."""
    main = program / f"{program.name}.{version.source}"
    if version.source == "grz":
        whole = (program / "main.grz").exists() or (program / "grizzly.toml").exists()
        return [program] if whole else [main]
    if version.source in ("c", "cpp", "go", "blood"):
        rest = sorted(p for p in program.glob(f"*.{version.source}") if p not in (main, program / "package.blood"))
        return [main] + rest
    return [main]


CODE_EXTRA = {"c": ("h",), "cpp": ("hpp", "h")}


def code_files(program: Path, version: Version) -> list[Path]:
    """The files whose lines are counted: what the compiler is handed, the
    headers of C and C++, the other modules of Rust and Grizzly."""
    if version.source == EXACT:
        return sources(program, version)
    if version.source in ("rs", "grz"):
        folder = program / "src" if version.source == "grz" and (program / "src").is_dir() else program
        return sorted(p for p in folder.glob(f"*.{version.source}") if not p.name.endswith(f".{EXACT}"))
    files = sources(program, version)
    for ext in CODE_EXTRA.get(version.source, ()):
        files += sorted(program.glob(f"*.{ext}"))
    return files


def code_lines(text: str) -> int:
    """Lines that hold code: not blank and not only a comment. Comments are
    `//` to the end of the line and `/* */`, as in Grizzly, C, C++, Rust and Go;
    a comment marker inside a string between double quotes is not one."""
    count = 0
    in_block = False
    for line in text.splitlines():
        code = False
        i = 0
        in_string = False
        while i < len(line):
            two = line[i:i + 2]
            if in_block:
                if two == "*/":
                    in_block = False
                    i += 2
                    continue
                i += 1
                continue
            ch = line[i]
            if in_string:
                code = True
                if ch == "\\":
                    i += 2
                    continue
                if ch == '"':
                    in_string = False
                i += 1
                continue
            if two == "//":
                break
            if two == "/*":
                in_block = True
                i += 2
                continue
            if ch == '"':
                in_string = True
            if not ch.isspace():
                code = True
            i += 1
        count += code
    return count


FOREIGN = "foreign"  # the folder with the C that every version of a program calls


def foreign_object(program: Path, tools: dict[str, list[str]], out: Path) -> list[str]:
    """The C of `foreign/part.c` as an object file, for the languages whose
    compiler does not build C by itself: the same code for each of them."""
    folder = program / FOREIGN
    if not folder.is_dir():
        return []
    made = out / "part.o"
    cmd = tools["cc"] + ["-std=c11", "-O2", "-c", str(folder / "part.c"), "-o", str(made)]
    result = subprocess.run(cmd, capture_output=True, text=True)
    if result.returncode != 0:
        raise BuildError(f"{program.name}: its C did not build:\n{result.stderr}", result.stderr)
    return [str(made)]


class BuildError(RuntimeError):
    """A build that failed, with what the compiler printed."""

    def __init__(self, message: str, output: str):
        super().__init__(message)
        self.output = output


def build(program: Path, version: Version, tools: dict[str, list[str]], out: Path, warn: bool = False,
          cache: Path | None = None) -> str:
    """Builds one version and gives back what its compiler printed. `warn` turns on the
    warnings of C and C++ that their projects use; the other languages have theirs on.
    `cache` is a folder that the builds of Go and Blood share; without it each build is
    a first one, as the times of the suite need."""
    srcs = [str(p) for p in sources(program, version)]
    cwd = None
    exe = out / f"{program.name}-{version.lang}{'.exe' if os.name == 'nt' else ''}"
    env = dict(os.environ)
    foreign = program / FOREIGN
    warnings = ["-Wall", "-Wextra"] if warn else []
    start = time.perf_counter()
    if version.lang.startswith("grizzly"):
        env["CC"] = tools["cc"][0]
        cmd = tools["grizzly"] + ["build", "--release", *srcs, "-o", str(exe)]
    elif version.lang == "c":
        part = foreign_object(program, tools, out)
        cmd = tools["cc"] + ["-std=c11", "-O2", *warnings, f"-I{foreign}", *srcs, *part, "-o", str(exe)]
    elif version.lang == "cpp":
        cmd = tools["cxx"] + ["-std=c++20", "-O2", *warnings, f"-I{foreign}", *srcs, *foreign_object(program, tools, out),
                              "-o", str(exe)]
    elif version.lang.startswith("rust"):
        checks = "on" if version.lang == "rust-checked" else "off"
        cmd = tools["rustc"] + ["-C", "opt-level=3", "-C", f"overflow-checks={checks}",
                                "--edition", "2021", *srcs, "-o", str(exe)]
        for part in foreign_object(program, tools, out):
            cmd += ["-C", f"link-arg={part}"]
    elif version.lang == "blood":
        # Blood builds a package, not a file: the program becomes the `main`
        # of a package made here. The same CPU as the C compiler's default,
        # not Blood's own (x86-64-v3), and a cache of its own, as Go's.
        package = out / "blood-package"
        package.mkdir()
        if (program / "package.blood").exists():
            # What it may call in C is in a file of the program.
            shutil.copy(program / "package.blood", package)
            if foreign.is_dir():
                shutil.copytree(foreign, package / FOREIGN)
        else:
            (package / "package.blood").write_text(
                f'Package {{\n    name: "{program.name}"\n    entry: "{program.name}.main"\n}}\n', encoding="utf-8")
        for src in srcs:
            shutil.copy(src, package)  # under its own name, which the diagnostics show
        env["BLOOD_CPU"] = "generic"
        env["XDG_CACHE_HOME"] = str((cache or out) / "blood-cache")
        cmd = tools["blood"] + ["build", f"{program.name}.main", "-o", str(exe)]
        cwd = package
    else:
        env["GOCACHE"] = str((cache or out) / "gocache")  # a clean cache: the build time of a first build
        env["GO111MODULE"] = "off"
        cmd = tools["go"] + ["build", "-o", str(exe), *srcs]
        if foreign.is_dir():
            # Go builds C only from the folder of the package.
            package = out / "go-package"
            package.mkdir()
            for src in [*srcs, *foreign.iterdir()]:
                shutil.copy(src, package)
            env.update(CGO_ENABLED="1", CC=tools["cc"][0])
            cmd, cwd = tools["go"] + ["build", "-o", str(exe)], package
    result = subprocess.run(cmd, capture_output=True, text=True, env=env, cwd=cwd)
    elapsed = time.perf_counter() - start
    if result.returncode != 0:
        output = result.stdout + result.stderr
        raise BuildError(f"{program.name} ({version.lang}) did not build:\n{output}", output)
    version.exe = exe
    version.builds.append(elapsed)
    return result.stdout + result.stderr


BUILDS = 3  # clean builds timed per version


def build_all(program: Path, versions: list[Version], tools: dict[str, list[str]], out: Path,
              builds: int) -> None:
    """Every version built `builds` times, each time in a new folder, so no
    build reuses another's files (Go's cache included)."""
    for i in range(builds):
        for v in versions:
            folder = out / f"{program.name}-{v.lang}-{i}"
            folder.mkdir()
            build(program, v, tools, folder)


def make_input(program: Path, quick: bool) -> bytes:
    """The program's standard input; the quick mode shrinks every number in it
    and keeps the first lines only."""
    text = subprocess.run([sys.executable, "-X", "utf8", str(program / "input.py")],
                          capture_output=True, check=True).stdout
    if not quick:
        return text
    lines = text.split(b"\n")
    if len(lines) <= 2 and lines[0].strip().isdigit():
        return str(min(int(lines[0]), 1000)).encode() + b"\n"
    return b"\n".join(lines[:1000]) + b"\n\n"


@dataclass
class Run:
    """One run of a program."""

    code: int  # the exit code; minus the signal's number when a signal ended it
    stdout: bytes
    stderr: bytes
    elapsed: float
    peak_kb: int | None  # None on Windows
    timed_out: bool = False


_launcher: list[Path] = []  # bench/measure.c, built once per process


def launcher(cc: list[str]) -> Path | None:
    """bench/measure.c built with the C compiler, on Linux and macOS."""
    if os.name == "nt":
        return None
    if not _launcher:
        folder = Path(tempfile.mkdtemp(prefix="grizzly-bench-"))
        atexit.register(shutil.rmtree, folder, True)
        exe = folder / "measure"
        subprocess.run(cc + ["-std=c11", "-O2", str(HERE / "measure.c"), "-o", str(exe)], check=True)
        _launcher.append(exe)
    return _launcher[0]


def execute(cmd: list[str], stdin: bytes, timeout: float | None = None, cc: list[str] | None = None,
            cwd: Path | None = None) -> Run:
    """Runs a command with its input from and its outputs to files. On Linux
    and macOS it runs under bench/measure.c, which times it and reports its
    peak memory; on Windows Python times it and there is no peak."""
    measure_exe = launcher(cc or [os.environ.get("CC", "clang")])
    with tempfile.TemporaryDirectory() as tmp, open(Path(tmp) / "in", "w+b") as fin, \
            open(Path(tmp) / "out", "w+b") as fout, open(Path(tmp) / "err", "w+b") as ferr:
        fin.write(stdin)
        fin.seek(0)
        if measure_exe is not None:
            report = Path(tmp) / "report"
            seconds_limit = str(max(1, round(timeout))) if timeout else "0"
            subprocess.run([str(measure_exe), str(report), seconds_limit, *cmd],
                           stdin=fin, stdout=fout, stderr=ferr, check=True, cwd=cwd)
            code, ns, peak, timed_out = report.read_text(encoding="ascii").split()
            fout.seek(0)
            ferr.seek(0)
            return Run(int(code), fout.read(), ferr.read(), int(ns) / 1e9, int(peak), timed_out == "1")
        start = time.perf_counter()
        timed_out = False
        try:
            code = subprocess.run(cmd, stdin=fin, stdout=fout, stderr=ferr, timeout=timeout, cwd=cwd).returncode
        except subprocess.TimeoutExpired:
            code, timed_out = -9, True
        elapsed = time.perf_counter() - start
        fout.seek(0)
        ferr.seek(0)
        return Run(code, fout.read(), ferr.read(), elapsed, None, timed_out)


def run_once(exe: Path, stdin: bytes) -> Run:
    run = execute([str(exe)], stdin)
    if run.code != 0:
        raise RuntimeError(f"{exe.name} exited with {run.code}:\n{run.stderr.decode(errors='replace')}")
    return run


def measure(program: Path, versions: list[Version], runs: int, quick: bool) -> None:
    stdin = make_input(program, quick)
    outputs = {v.lang: hashlib.sha256(run_once(v.exe, stdin).stdout).hexdigest() for v in versions}
    reference = versions[0].lang
    differ = [lang for lang, h in outputs.items() if h != outputs[reference]]
    if differ:
        raise RuntimeError(f"{program.name}: the output of {', '.join(differ)} differs from {LABEL[reference]}'s")
    if quick:
        return
    for _ in range(runs):
        for v in versions:
            run = run_once(v.exe, stdin)
            v.times.append(run.elapsed)
            if run.peak_kb is not None:
                v.peaks_kb.append(run.peak_kb)


def seconds(x: float) -> str:
    """Three decimals, or four for a time under a hundredth of a second."""
    return f"{x:.3f}" if x >= 0.01 or x == 0 else f"{x:.4f}"


def row_for(program: Path, v: Version, reference: str, median: float) -> dict:
    """The measures of one version, as kept in the JSON report."""
    med, iqr = median_iqr(v.times)
    return {
        "lang": v.lang,
        "median_s": med,
        "iqr_s": iqr,
        f"ratio_{reference}": med / median if median else 0.0,
        "spread": max(v.times) / med if med else 0.0,
        "peak_kb": statistics.median(v.peaks_kb) if v.peaks_kb else None,
        "size_bytes": v.exe.stat().st_size if v.exe else None,
        "build_s": statistics.median(v.builds) if v.builds else None,
        "lines": sum(code_lines(f.read_text(encoding="utf-8")) for f in code_files(program, v)),
    }


def suite(tools: dict[str, list[str]], programs: list[Path], runs: int, quick: bool,
          reference: str = "c") -> list[dict]:
    """Builds, checks and times every program; raises RuntimeError when a build
    fails or the outputs differ."""
    launcher(tools["cc"])
    results = []
    with tempfile.TemporaryDirectory() as tmp:
        for program in programs:
            versions = written(program, versions_for(tools, reference))
            build_all(program, versions, tools, Path(tmp), 1 if quick else BUILDS)
            measure(program, versions, runs, quick)
            if quick:
                print(f"ok    {program.name}: {len(versions)} versions agree")
                continue
            median = median_iqr(versions[0].times)[0]
            rows = []
            for v in versions:
                row = row_for(program, v, reference, median)
                if row["median_s"] < SHORT_RUN and program.name not in MEANT_SHORT:
                    print(f"warning: {program.name} ({v.lang}) runs for {row['median_s'] * 1000:.0f} ms, "
                          "too short to measure well")
                rows.append(row)
            results.append({"name": program.name, "rows": rows})
    return results


def tasks(tools: dict[str, list[str]], only: str | None, runs: int, quick: bool) -> list[dict]:
    """The programs of tasks beside Go's, and Blood's when it is installed; none without Go."""
    programs = programs_in(TASKS, only)
    if "go" not in tools:
        if programs:
            print(f"left out, they need Go: {', '.join(p.name for p in programs)}")
        return []
    return suite(tools, programs, runs, quick, "go")


def tools_report(tools: dict[str, list[str]]) -> dict[str, str | None]:
    return {
        "cc": tool_version(tools["cc"] + ["--version"]),
        "cxx": tool_version(tools["cxx"] + ["--version"]) if "cxx" in tools else None,
        "grizzly": tool_version(tools["grizzly"] + ["--version"]),
        "rustc": tool_version(["rustc", "--version"]) if "rustc" in tools else None,
        "go": tool_version(["go", "version"]) if "go" in tools else None,
        "blood": tool_version(["blood", "--version"]) if "blood" in tools else None,
    }


def kb(x: float | None) -> str:
    return "-" if x is None else f"{x:.0f}"


def table(results: list[dict], compare: dict | None, reference: str = "c") -> str:
    kept, ratio, label = "programs" if reference == "c" else "tasks", f"ratio_{reference}", LABEL[reference]
    old = {p["name"]: {r["lang"]: r for r in p["rows"]} for p in (compare or {}).get(kept, [])}
    head = (f"| Program | Version | Median (s) | IQR (s) | / {label} | Spread | Peak (KB) | Size (KB) "
            "| Build (s) | Lines |")
    if compare:
        head += f" / {label} before | |"
    lines = [head, "|" + " --- |" * (head.count("|") - 1)]
    for p in results:
        for r in p["rows"]:
            size = r.get("size_bytes")
            build_s = r.get("build_s")
            row = (f"| {p['name']} | {r['lang']} | {seconds(r['median_s'])} | {seconds(r['iqr_s'])} "
                   f"| {r[ratio]:.2f} | {r.get('spread', 0):.2f} | {kb(r.get('peak_kb'))} "
                   f"| {kb(size / 1024 if size is not None else None)} "
                   f"| {'-' if build_s is None else f'{build_s:.2f}'} | {r.get('lines', '-')} |")
            if compare:
                was = old.get(p["name"], {}).get(r["lang"])
                now = next(x for x in p["rows"] if x["lang"] == reference)
                before = old.get(p["name"], {}).get(reference)
                mark = ""
                if was and before and r["lang"] == "grizzly" and regressed(
                        was[ratio], was["iqr_s"] + before["iqr_s"], was["median_s"],
                        r[ratio], r["iqr_s"] + now["iqr_s"], r["median_s"]):
                    mark = "slower"
                row += f" {was[ratio]:.2f} | {mark} |" if was else " - | |"
            lines.append(row)
    return "\n".join(lines)


def processor():
    """The model of the processor: two runners of one service may differ in it,
    and so do the times."""
    try:
        with open("/proc/cpuinfo", encoding="utf-8") as f:
            for line in f:
                if line.startswith("model name"):
                    return line.split(":", 1)[1].strip()
    except OSError:
        pass
    return platform.processor() or "unknown processor"


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--runs", type=int, default=30)
    ap.add_argument("--quick", action="store_true")
    ap.add_argument("--only")
    ap.add_argument("--grizzly")
    ap.add_argument("--compare")
    ap.add_argument("--save")
    args = ap.parse_args(argv)
    if args.runs < 1:
        ap.error("--runs must be at least 1")

    tools = find_tools(args.grizzly)
    if "cc" not in tools:
        print("error: no C compiler (set CC or install clang)", file=sys.stderr)
        return 1
    left_out = [{"cxx": "clang++ or g++"}.get(n, n) for n in ("cxx", "rustc", "go", "blood") if n not in tools]
    if left_out:
        print(f"left out, not installed: {', '.join(left_out)}")
    compare = None
    if args.compare:
        compare = json.loads(Path(args.compare).read_text(encoding="utf-8"))
        cc_now = tool_version(tools["cc"] + ["--version"])
        if compare.get("tools", {}).get("cc") != cc_now:
            print(f"error: {args.compare} was measured with another C compiler", file=sys.stderr)
            return 1

    try:
        results = suite(tools, programs_in(PROGRAMS, args.only), args.runs, args.quick)
        of_tasks = tasks(tools, args.only, args.runs, args.quick)
    except RuntimeError as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    if args.quick:
        return 0

    report = {
        "version": args.save or "unsaved",
        "date": datetime.date.today().isoformat(),
        "machine": f"{platform.machine()}, {processor()}",
        "os": platform.platform(),
        "tools": tools_report(tools),
        "runs": args.runs,
        "programs": results,
        "tasks": of_tasks,
    }
    print(f"machine: {report['machine']}")
    text = table(results, compare)
    if of_tasks:
        text += f"\n\nPrograms of tasks, beside Go's:\n\n{table(of_tasks, compare, 'go')}"
    print(text)
    if args.save:
        RESULTS.mkdir(exist_ok=True)
        (RESULTS / f"{args.save}.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        tools_text = "\n".join(f"- {k}: {v}" for k, v in report["tools"].items() if v)
        md = (f"# Performance: {args.save}\n\nMeasured on {report['date']}, {args.runs} runs per version, "
              f"by `python3 bench/run.py`.\n\n- Machine: {report['machine']}\n- System: {report['os']}\n"
              f"{tools_text}\n\n{text}\n")
        (RESULTS / f"{args.save}.md").write_text(md, encoding="utf-8")
        print(f"saved bench/results/{args.save}.md and .json")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
