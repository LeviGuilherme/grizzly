"""The evaluation of a stage: Grizzly against C, Rust, C++, Go and Blood on every
measure the stage can support, ending with the weak points it found.

    python3 bench/evaluate.py [--quick] [--only NAME] [--runs N] [--grizzly PATH]
                              [--save VERSION]

It runs the performance suite (bench/run.py) with its time, memory, size,
build time, spread and lines of code; the safety set and the diagnostics case
(bench/safety.py); the time to build the modules program again after a
change to its second module; counts the checks left in the C that Grizzly generates for
each program; and compares each program's ratio to C with the target of
docs/product/TECH_SPEC.md. `--save VERSION` writes
bench/results/VERSION-evaluation.md and .json. `--quick` builds everything,
checks the outputs and classifies the safety set, and times nothing. Exit
code: 0 when the evaluation ran, 1 when a build of the suite fails or outputs
differ, 2 on bad arguments. Weak points never change it.
"""
from __future__ import annotations

import argparse
import datetime
import json
import platform
import re
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import run
import safety

TECH_SPEC = run.ROOT / "docs" / "product" / "TECH_SPEC.md"
PROVEN_LOOP = "loop_proven"  # the program held to the target of a loop whose positions are proven
WORSE_BY = 0.05  # worse than this, and than the noise, is a weak point
GOOD_SAFETY = {"compile", "run, line"}

# Per measure: the key in a row, its name in the report, and whether the run's
# spread is its noise (only times are noisy enough to need it). The spread is
# reported but not judged: on a shared machine one slow run in thirty sets it,
# so it waits for latency under load (IMP-023) to become a rule.
MEASURES = [
    ("median_s", "time", True),
    ("peak_kb", "peak memory", False),
    ("size_bytes", "executable size", False),
    ("build_s", "build time", False),
    ("lines", "lines of code", False),
]
# `startup` is judged only on what it is for: starting, and what that costs.
STARTUP_MEASURES = {"time", "peak memory", "executable size", "build time"}

# Measures that wait for a stage, with the stage that brings them.
NOT_MEASURED = [
    ("The build after a one-module change in Blood, whose builds go through a store of its own", "not planned"),
    ("Checks proven and removed, from `grizzly check --traps`", "stage 8"),
    ("Latency percentiles and requests per second under load (IMP-023)", "stage 9, with the network server"),
]

# The runtime calls that can trap, by the kind of check; each is a call in the
# generated program, or a direct `grz_trap("<kind>"` for the checks the
# compiler writes out itself.
CHECK_CALLS = [
    ("overflow", r"grz_(?:add|sub|mul|neg)_"),
    ("bounds", r"grz_(?:index_[su]|slice_check|bit_|field_|field_check_|with_field_)"),
    ("convert", r"grz_from_"),
    ("division", r"grz_(?:div|rem)_"),
    ("shift", r"grz_(?:shl|shr)_"),
    ("utf8", r"grz_cut_check"),
    ("empty", r"grz_here_is"),
    ("handle", r"grz_pool_place"),
]
TRAP_KINDS = {"overflow": "overflow", "bounds": "bounds", "convert": "convert", "div": "division",
              "shift": "shift", "contract": "contract"}
KINDS = ["overflow", "bounds", "convert", "division", "shift", "contract", "utf8", "empty", "handle"]


# The incremental build: the program built again after a change to its second
# module, the step, in each language's development build and its usual way to
# build only what changed. Grizzly's release build stays one unit so that Clang
# inlines across modules (ADR-0032); the development build is the edit and
# build loop that compiles only the changed module.
INCREMENTAL = "modules"
REBUILDS = 3
# The step file of each language, and an unused function of number n added to it.
STEP = {
    "grz": ("collatz.grz", "u64 unused_{n}() {{ return {n}; }}\n"),
    "c": ("step.c", "unsigned long long unused_{n}(void) {{ return {n}; }}\n"),
    "cpp": ("step.cpp", "unsigned long long unused_{n}() {{ return {n}; }}\n"),
    "rs": ("collatz.rs", "pub fn unused_{n}() -> u64 {{ {n} }}\n"),
    "go": ("step.go", "func unused_{n}() uint64 {{ return {n} }}\n"),
}


def rebuild_commands(lang: str, tools: dict[str, list[str]], folder: Path) -> list[list[str]]:
    """The development build of the program again in `folder` after its step
    changed: Grizzly's package build, which compiles only the modules whose
    object changed (ADR-0032); the step's object at -O0 -g and the link for C
    and C++, as make would; rustc at opt-level 0 with debug information and its
    incremental cache, as cargo's dev profile; go build with its cache."""
    exe = str(folder / ("prog.exe" if os.name == "nt" else "prog"))
    if lang == "grizzly":
        return [tools["grizzly"] + ["build"]]
    if lang in ("c", "cpp"):
        cc, std, src = (tools["cc"], "-std=c11", "step.c") if lang == "c" else (tools["cxx"], "-std=c++20", "step.cpp")
        return [cc + [std, "-O0", "-g", "-c", src, "-o", "step.o"], cc + ["main.o", "step.o", "-o", exe]]
    if lang.startswith("rust"):
        checks = "on" if lang == "rust-checked" else "off"
        return [tools["rustc"] + ["-C", "opt-level=0", "-g", "-C", f"overflow-checks={checks}", "-C",
                                  f"incremental={folder / 'incr'}", "--edition", "2021", "modules.rs", "-o", exe]]
    return [tools["go"] + ["build", "-o", exe, "modules.go", "step.go"]]


def incremental(tools: dict[str, list[str]], versions: list[run.Version]) -> dict[str, float]:
    """Seconds to build `modules` again after a change to its step, the median
    of three changes, per language. Each change adds an unused function to the
    step, so the build has new code in that module and nothing else; the first
    build, which fills the caches, is not counted."""
    program = run.PROGRAMS / INCREMENTAL
    found: dict[str, float] = {}
    for v in versions:
        if v.lang == "blood":
            continue  # its builds go through a store of its own; see NOT_MEASURED
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            env = dict(os.environ)
            if v.lang == "grizzly":
                (folder / "src").mkdir()
                for f in program.glob("*.grz"):
                    shutil.copy(f, folder / "src" / f.name)
                (folder / "grizzly.toml").write_text('[package]\nname = "modules"\nversion = "0.1.0"\n',
                                                     encoding="utf-8")
                env["CC"] = tools["cc"][0]
                step = folder / "src" / STEP["grz"][0]
            else:
                for f in program.iterdir():
                    if f.is_file():
                        shutil.copy(f, folder / f.name)
                step = folder / STEP[v.source][0]
            if v.lang == "go":
                env["GOCACHE"] = str(folder / "gocache")
                env["GO111MODULE"] = "off"
            first = rebuild_commands(v.lang, tools, folder)
            if v.lang in ("c", "cpp"):
                cc, std, main = ((tools["cc"], "-std=c11", "modules.c") if v.lang == "c"
                                 else (tools["cxx"], "-std=c++20", "modules.cpp"))
                first = [cc + [std, "-O0", "-g", "-c", main, "-o", "main.o"]] + first
            times = []
            for n in range(REBUILDS + 1):
                if n:
                    with step.open("a", encoding="utf-8") as f:
                        f.write(STEP[v.source][1].format(n=n))
                start = time.perf_counter()
                for cmd in (first if n == 0 else rebuild_commands(v.lang, tools, folder)):
                    result = subprocess.run(cmd, cwd=folder, env=env, capture_output=True, text=True)
                    if result.returncode != 0:
                        raise RuntimeError(f"{INCREMENTAL} ({v.lang}) did not build again:\n"
                                           f"{result.stdout}{result.stderr}")
                if n:
                    times.append(time.perf_counter() - start)
            found[v.lang] = statistics.median(times)
    return found


def read_targets(text: str) -> tuple[float, float]:
    """The two numbers of the cost target in TECH_SPEC.md: the ratio to C of a
    program, and of a loop whose positions are proven. They are the first two
    bold numbers of the line that starts with `- The cost of the checks`."""
    for line in text.splitlines():
        if line.startswith("- The cost of the checks"):
            numbers = re.findall(r"\*\*(\d+(?:\.\d+)?)\*\*", line)
            if len(numbers) >= 2:
                return float(numbers[0]), float(numbers[1])
    raise ValueError("TECH_SPEC.md states no cost target of the checks")


def program_code(emitted: str) -> str:
    """The generated C of the program itself, without the runtime and the
    shared header: the sections of `grizzly emit-c` whose file ends in `.c`."""
    parts = re.split(r"^/\* ==== (\S+) ==== \*/$", emitted, flags=re.MULTILINE)
    return "".join(parts[i + 1] for i in range(1, len(parts) - 1, 2) if parts[i].endswith(".c"))


CONSTANT_DIVISOR = re.compile(r",\s*\(\(\w+\)(?:\w+\()?([0-9]+)\)?\)\s*,\s*\"[^\"]*\",\s*\d+\)")


def count_checks(code: str) -> dict[str, int]:
    """The checks left in a program's C, per kind, as the number of source
    lines (of each file) that keep one: the compiler may emit a function twice (a version
    without jumps beside the plain one), and a line is what a reader fixes.
    A division by a constant other than zero is left out: its check is
    written, but the C compiler removes it."""
    lines: dict[str, set[tuple[str, int]]] = {k: set() for k in KINDS}
    for text in code.splitlines():
        for kind, pattern in CHECK_CALLS:
            for m in re.finditer(rf"\b{pattern}\w*\((.*?\"([^\"]*)\",\s*(\d+))\)", text):
                if kind == "division" and (c := CONSTANT_DIVISOR.search(m.group(0))) and int(c.group(1)) != 0:
                    continue
                lines[kind].add((m.group(2), int(m.group(3))))
        for m in re.finditer(r'\bgrz_trap\("(\w+)",\s*"([^"]*)",\s*(\d+)\)', text):
            if m.group(1) in TRAP_KINDS:
                lines[TRAP_KINDS[m.group(1)]].add((m.group(2), int(m.group(3))))
    return {k: len(v) for k, v in lines.items()}


def checks_left(tools: dict[str, list[str]], programs: list[Path]) -> dict[str, dict[str, int]]:
    found = {}
    for program in programs:
        src = program if (program / "main.grz").exists() else program / f"{program.name}.grz"
        out = subprocess.run(tools["grizzly"] + ["emit-c", str(src)], capture_output=True, text=True, check=True)
        found[program.name] = count_checks(program_code(out.stdout))
    return found


def worse(grizzly: float, other: float, noise: float) -> bool:
    """Whether Grizzly's value is worse (larger) than another's by more than
    5% and more than the noise."""
    if other <= 0:
        return False
    return grizzly / other - 1 > max(WORSE_BY, noise)


def noise_of(row: dict) -> float:
    return row["iqr_s"] / row["median_s"] if row.get("median_s") else 0.0


# What a program of tasks is held to beside Go: there is no target yet
# (specs/performance-path.md), so being behind is a weak point and no more.
TASK_MEASURES = [("median_s", "time", True), ("peak_kb", "peak memory", False)]


def behind_in_tasks(of_tasks: list[dict]) -> list[dict]:
    """The weak points of the programs of tasks: worse than Go, their reference,
    or than the best of the others."""
    found = []
    for p in of_tasks:
        rows = {r["lang"]: r for r in p["rows"]}
        g = rows["grizzly"]
        for key, name, noisy in TASK_MEASURES:
            others = {lang: r for lang, r in rows.items() if not lang.startswith("grizzly") and r.get(key) is not None}
            if g.get(key) is None or not others:
                continue
            best_lang = min(others, key=lambda lang: others[lang][key])
            for lang in dict.fromkeys(["go", best_lang]):
                other = others[lang]
                if worse(g[key], other[key], noise_of(g) + noise_of(other) if noisy else 0.0):
                    found.append({"kind": "measure", "measure": name, "program": p["name"], "against": lang,
                                  "grizzly": g[key], "other": other[key]})
    return found


def weak_points(results: list[dict], safety_result: dict, checks: dict, targets: tuple[float, float],
                incremental_s: dict[str, float] | None = None) -> list[dict]:
    """The weak points by the rule of the evaluation: on each measure, Grizzly
    worse than C, or worse than the best of the other languages, by more than
    5% and the noise (the incremental build included); a defect Grizzly does not stop at compile time or at its
    line; a mistake of the diagnostics case it does not name; a program over
    its target."""
    found: list[dict] = []
    for p in results:
        rows = {r["lang"]: r for r in p["rows"]}
        g = rows.get("grizzly")
        if g is None:
            continue
        for key, name, noisy in MEASURES:
            if p["name"] in run.MEANT_SHORT and name not in STARTUP_MEASURES:
                continue
            if g.get(key) is None:
                continue
            others = {lang: r for lang, r in rows.items() if not lang.startswith("grizzly") and r.get(key) is not None}
            if not others:
                continue
            best_lang = min(others, key=lambda lang: others[lang][key])
            for lang in dict.fromkeys(["c", best_lang]):
                if lang not in others:
                    continue
                other = others[lang]
                noise = noise_of(g) + noise_of(other) if noisy else 0.0
                if worse(g[key], other[key], noise):
                    found.append({"kind": "measure", "measure": name, "program": p["name"], "against": lang,
                                  "grizzly": g[key], "other": other[key]})
        target = targets[1] if p["name"] == PROVEN_LOOP else targets[0]
        if p["name"] not in run.MEANT_SHORT and g["ratio_c"] > target:
            found.append({"kind": "target", "program": p["name"], "ratio_c": g["ratio_c"], "target": target,
                          "checks": checks.get(p["name"], {})})
    if incremental_s and "grizzly" in incremental_s:
        others = {lang: t for lang, t in incremental_s.items() if lang != "grizzly"}
        if others:
            best_lang = min(others, key=others.get)
            for lang in dict.fromkeys(["c", best_lang]):
                if lang in others and worse(incremental_s["grizzly"], others[lang], 0.0):
                    found.append({"kind": "measure", "measure": "incremental build time", "program": INCREMENTAL,
                                  "against": lang, "grizzly": incremental_s["grizzly"], "other": others[lang]})
    for defect, cells in safety_result["defects"].items():
        cell = cells.get("grizzly")
        if cell and cell["kind"] not in GOOD_SAFETY:
            found.append({"kind": "safety", "defect": defect, "class": cell["kind"]})
        elif cell and cell["kind"] == "compile" and not cell["names_line"]:
            found.append({"kind": "safety", "defect": defect, "class": "compile, other line"})
    many = safety_result.get(safety.MANY, {})
    if "grizzly" in many and many["grizzly"] < safety_result["marked"]:
        found.append({"kind": "diagnostics", "named": many["grizzly"], "marked": safety_result["marked"]})
    return found


def describe_weak(w: dict) -> str:
    if w["kind"] == "measure":
        return (f"{w['program']}: {w['measure']} {fmt(w['measure'], w['grizzly'])} against "
                f"{w['against']}'s {fmt(w['measure'], w['other'])}")
    if w["kind"] == "target":
        left = ", ".join(f"{k} {v}" for k, v in w["checks"].items() if v)
        return (f"{w['program']}: {w['ratio_c']:.2f} times C, over its target of {w['target']}"
                f" (checks left: {left or 'none'})")
    if w["kind"] == "safety":
        return f"safety, {w['defect']}: Grizzly is `{w['class']}`"
    return f"diagnostics: Grizzly names {w['named']} of the {w['marked']} mistakes in one run"


def fmt(measure: str, value: float) -> str:
    if measure == "time":
        return f"{run.seconds(value)} s"
    if measure == "peak memory":
        return f"{value:.0f} KB"
    if measure == "executable size":
        return f"{value / 1024:.1f} KB"
    if measure in ("build time", "incremental build time"):
        return f"{value:.2f} s"
    if measure == "spread":
        return f"{value:.2f}"
    return f"{value:.0f}"


def grid(results: list[dict], cell, programs: list[str] | None = None) -> str:
    """A table with a row per program and a column per language."""
    if not results:
        return "(nothing measured)"
    # Blood may lack a program, the first one included.
    langs = list(dict.fromkeys(r["lang"] for p in results for r in p["rows"]))
    lines = ["| Program | " + " | ".join(langs) + " |", "|" + " --- |" * (len(langs) + 1)]
    for p in results:
        if programs is not None and p["name"] not in programs:
            continue
        rows = {r["lang"]: r for r in p["rows"]}
        lines.append(f"| {p['name']} | " + " | ".join(cell(rows[lang]) if lang in rows else "-" for lang in langs)
                     + " |")
    return "\n".join(lines)


def report_text(report: dict) -> str:
    results = report["programs"]
    timed = [p["name"] for p in results if p["name"] not in run.MEANT_SHORT]
    starts = [p["name"] for p in results if p["name"] in run.MEANT_SHORT]
    targets = report["targets"]
    tools = "\n".join(f"- {k}: {v}" for k, v in report["tools"].items() if v)
    out = [
        f"# Evaluation: {report['version']}",
        "",
        f"Measured on {report['date']}, {report['runs']} runs per version, by `python3 bench/evaluate.py`.",
        "",
        f"- Machine: {report['machine']}",
        f"- System: {report['os']}",
        tools,
        "",
        "## Speed",
        "",
        "Median time in seconds, and the ratio to C in parentheses.",
        "",
        grid(results, lambda r: f"{run.seconds(r['median_s'])} ({r['ratio_c']:.2f})", timed),
        "",
        "## Memory and size",
        "",
        "Peak resident memory in KB (median over the runs; none on Windows).",
        "",
        grid(results, lambda r: run.kb(r.get("peak_kb")), timed),
        "",
        "Executable size in KB, as each language builds it.",
        "",
        grid(results, lambda r: run.kb(r["size_bytes"] / 1024 if r.get("size_bytes") is not None else None)),
        "",
        "## Start-up",
        "",
        "A program that does nothing: median time in milliseconds and peak memory in KB.",
        "",
        grid(results, lambda r: f"{r['median_s'] * 1000:.2f} ms, {run.kb(r.get('peak_kb'))} KB", starts),
        "",
        *([
            "## Tasks",
            "",
            "Median time in seconds, the ratio to Go in parentheses and the peak memory in KB. There is no target "
            "yet; an empty cell is a program Blood cannot express.",
            "",
            grid(report["tasks"], lambda r: f"{run.seconds(r['median_s'])} ({r['ratio_go']:.2f}), "
                                            f"{run.kb(r.get('peak_kb'))} KB"),
            "",
        ] if report.get("tasks") else []),
        "## Safety",
        "",
        "`compile`: refused by the compiler at the line of the defect (`compile, other line`: at another line); "
        "`run, line`: stopped at run time, naming the line; `run`: stopped without naming it; `silent`: "
        "the program went on.",
        "",
        safety.table({**report["safety"], safety.MANY: {}}),
        "",
        "## Diagnostics",
        "",
        f"Mistakes named in one build, of the {report['safety']['marked']} in `many_errors`.",
        "",
        "| " + " | ".join(report["safety"][safety.MANY]) + " |",
        "|" + " --- |" * len(report["safety"][safety.MANY]),
        "| " + " | ".join(str(v) for v in report["safety"][safety.MANY].values()) + " |",
        "",
        "## Cost of the checks",
        "",
        f"The target of `TECH_SPEC.md`: at most {targets['program']} times C, and {targets['proven_loop']} for "
        f"`{PROVEN_LOOP}`. The checks left are the source lines that keep a check of each kind in the C that Grizzly generates.",
        "",
        "| Program | Grizzly / C | Target | | " + " | ".join(KINDS) + " |",
        "|" + " --- |" * (4 + len(KINDS)),
    ]
    for p in results:
        if p["name"] in run.MEANT_SHORT:
            continue
        g = next((r for r in p["rows"] if r["lang"] == "grizzly"), None)
        if g is None:
            continue
        target = targets["proven_loop"] if p["name"] == PROVEN_LOOP else targets["program"]
        counts = report["checks"].get(p["name"], {})
        out.append(f"| {p['name']} | {g['ratio_c']:.2f} | {target} | "
                   f"{'within' if g['ratio_c'] <= target else 'over'} | "
                   + " | ".join(str(counts.get(k, 0)) for k in KINDS) + " |")
    out += [
        "",
        "## Compile time",
        "",
        "Median of three builds from a clean folder, in seconds.",
        "",
        grid(results, lambda r: f"{r['build_s']:.2f}" if r.get("build_s") is not None else "-"),
        "",
    ]
    inc = report.get("incremental")
    if inc:
        out += [
            f"The development build of `{INCREMENTAL}` again after a change to its second module, median of "
            f"{REBUILDS} changes, in seconds: Grizzly's package build, the step's object at `-O0 -g` and the link "
            "for C and C++, `rustc -C opt-level=0 -g -C incremental`, `go build` with its cache.",
            "",
            "| Program | " + " | ".join(inc) + " |",
            "|" + " --- |" * (len(inc) + 1),
            f"| {INCREMENTAL} | " + " | ".join(f"{t:.2f}" for t in inc.values()) + " |",
            "",
        ]
    out += [
        "## Predictability",
        "",
        "The slowest run divided by the median.",
        "",
        grid(results, lambda r: f"{r['spread']:.2f}", timed),
        "",
        "## Code size",
        "",
        "Lines that are not blank and not only a comment.",
        "",
        grid(results, lambda r: str(r["lines"])),
        "",
        "## Not measured yet",
        "",
        "| Measure | When |",
        "| --- | --- |",
        *[f"| {m} | {when} |" for m, when in NOT_MEASURED],
        "",
        "## Weak points",
        "",
    ]
    if report["weak_points"]:
        groups: dict[str, list[str]] = {}
        for w in report["weak_points"]:
            title = {"measure": w.get("measure", "").capitalize(), "target": "Over the target",
                     "safety": "Safety", "diagnostics": "Diagnostics"}[w["kind"]]
            groups.setdefault(title, []).append(describe_weak(w))
        for title, items in groups.items():
            out += [f"### {title}", "", *[f"- {item}" for item in items], ""]
        out.append("Each weak point gets a cause and a proposal from the session that ran the evaluation; the owner "
                   "decides which become backlog items.")
    else:
        out.append("None found.")
    return "\n".join(out) + "\n"


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--runs", type=int, default=30)
    ap.add_argument("--quick", action="store_true")
    ap.add_argument("--only")
    ap.add_argument("--grizzly")
    ap.add_argument("--save")
    ap.add_argument("--show", metavar="VERSION", help="print what this version printed for each defect")
    args = ap.parse_args(argv)
    if args.runs < 1:
        ap.error("--runs must be at least 1")

    tools = run.find_tools(args.grizzly)
    if "cc" not in tools:
        print("error: no C compiler (set CC or install clang)", file=sys.stderr)
        return 1
    program_target, loop_target = read_targets(TECH_SPEC.read_text(encoding="utf-8"))
    programs = run.programs_in(run.PROGRAMS, args.only)
    try:
        results = run.suite(tools, programs, args.runs, args.quick)
        of_tasks = run.tasks(tools, args.only, args.runs, args.quick)
    except RuntimeError as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    safety_result = safety.evaluate(tools, shown=args.show)
    checks = checks_left(tools, programs)
    if args.quick:
        print(safety.table(safety_result))
        for name, counts in checks.items():
            print(f"checks {name}: " + ", ".join(f"{k} {v}" for k, v in counts.items() if v))
        return 0

    report = {
        "version": args.save or "unsaved",
        "date": datetime.date.today().isoformat(),
        "machine": f"{platform.machine()}, {platform.processor() or 'unknown processor'}",
        "os": platform.platform(),
        "tools": run.tools_report(tools),
        "runs": args.runs,
        "programs": results,
        "tasks": of_tasks,
        "safety": safety_result,
        "checks": checks,
        "targets": {"program": program_target, "proven_loop": loop_target},
        "not_measured": [{"measure": m, "when": when} for m, when in NOT_MEASURED],
    }
    if any(p.name == INCREMENTAL for p in programs):
        try:
            report["incremental"] = incremental(tools, run.versions_for(tools))
        except RuntimeError as e:
            print(f"error: {e}", file=sys.stderr)
            return 1
    else:
        report["incremental"] = {}
    report["weak_points"] = weak_points(results, safety_result, checks, (program_target, loop_target),
                                        report["incremental"]) + behind_in_tasks(of_tasks)
    text = report_text(report)
    print(text)
    if args.save:
        run.RESULTS.mkdir(exist_ok=True)
        stem = f"{args.save}-evaluation"
        (run.RESULTS / f"{stem}.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        (run.RESULTS / f"{stem}.md").write_text(text, encoding="utf-8")
        print(f"saved bench/results/{args.save}-evaluation.md and .json")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
