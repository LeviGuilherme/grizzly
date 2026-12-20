"""The integration round of a stage (ADR-0030).

    python3 tests/integration/round.py --save v0.4.0
    python3 tests/integration/round.py --version v0.4.0 --skip installation

Runs every front of the round the stage supports, from Chapter 1 of the book
to the stage's last chapter, and writes one report: what ran, with what
evidence, and every defect found. With --save it is written to
tests/integration/results/<version>-round-<N>.md and .json, N being the next
free number; without it, only printed. Exits 1 when the round found a defect.

The fronts:
  program       the integration program (tests/integration/pass/inventory):
                the suite case, its tests, the formatter and the scenario
                that traps;
  installation  a clean installation from the public installers on Linux,
                macOS and Windows and the book's programs run with what was
                installed: the Candidate workflow (.github/workflows/
                candidate.yml) on the commit under test, started here
                through GitHub's API (`gh`) and waited for, or the run given
                with --installation-run;
  tools         the formatter over every program of the book, the debugger,
                the editor grammar and the book's cases;
  fuzzing       the attack on the guarantees (IMP-044): programs generated
                and mutated from the book's, held to the oracles of
                tests/fuzz/fuzz.py for the budget of --fuzz-seconds, which
                the report writes with the seed;
and the fronts a later stage brings, listed as not covered yet.
"""

import argparse
import datetime
import glob
import io
import json
import os
import re
import subprocess
import sys
import time
import zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
HERE = os.path.join(ROOT, "tests", "integration")
RESULTS = os.path.join(HERE, "results")
PROGRAM = os.path.join(HERE, "pass", "inventory")
BOOK = os.path.join(ROOT, "tests", "book")
REPO = "LeviGuilherme/grizzly"
WORKFLOW = "candidate.yml"
EVIDENCE_LINES = 40
POLL_SECONDS = 60
WAIT_MINUTES = 120

FRONTS = ("program", "installation", "tools", "fuzzing")
FUZZ_SECONDS = 600

# The fronts of ADR-0030 that come with later stages, and the release that
# brings each. A stage that brings one moves it into FRONTS.
NOT_COVERED = [
    ("A long-running service under load", "the stage of tasks, v0.7.0"),
    ("The boards in QEMU", "IMP-045, v0.8.0"),
    ("Packages, language server, `doc` and `fix` end to end", "the stage of packages and tools, v0.5.0"),
    ("The book in its three translations", "v1.0.0"),
]

# The integration program's scenario that must trap: more of an item than
# its range holds. The line is the one marked in main.grz.
TRAP_INPUT = "add parafuso 120 25\nadd parafuso 900 25\n"
TRAP_KIND = "convert"
TRAP_MARKER = "// trap: convert"


def tail(text, lines=EVIDENCE_LINES):
    return "\n".join(text.rstrip("\n").splitlines()[-lines:])


def sh(cmd, stdin=None, env=None, cwd=ROOT):
    """Runs a command; returns (exit code, output)."""
    shown = " ".join(cmd)
    try:
        p = subprocess.run(
            cmd,
            input=stdin,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            encoding="utf-8",
            errors="replace",
            cwd=cwd,
            env=dict(os.environ, **(env or {})),
        )
        return p.returncode, f"$ {shown}\n{p.stdout}"
    except OSError as e:
        return 127, f"$ {shown}\ncould not run: {e}"


def row(front, check, ok, evidence):
    return {"front": front, "check": check, "result": "pass" if ok else "fail", "evidence": tail(evidence)}


def grizzly():
    exe = "grizzly.exe" if os.name == "nt" else "grizzly"
    return os.path.join(ROOT, "target", "debug", exe)


# ---------------------------------------------------------------- fronts


def front_program():
    rows = []
    code, out = sh(["cargo", "test", "--test", "suite", "--", "integration"])
    rows.append(row("program", "the suite case, development and release builds, with the sanitizers", code == 0, out))
    code, out = sh([grizzly(), "test", PROGRAM])
    rows.append(row("program", "`grizzly test` runs its tests", code == 0 and "0 failed" in out, out))
    files = sorted(glob.glob(os.path.join(PROGRAM, "*.grz")))
    code, out = sh([grizzly(), "fmt", "--check"] + files)
    rows.append(row("program", "`grizzly fmt --check` leaves it as it is", code == 0, out))
    rows.append(trap_scenario())
    return rows


def marked_line(path, marker):
    with open(path, encoding="utf-8") as f:
        for n, line in enumerate(f, 1):
            if marker in line:
                return n
    return None


def trap_scenario():
    line = marked_line(os.path.join(PROGRAM, "main.grz"), TRAP_MARKER)
    code, out = sh([grizzly(), "run", PROGRAM], stdin=TRAP_INPUT)
    want = f"trap: {TRAP_KIND} at "
    found = re.search(re.escape(want) + r"\S*main\.grz:(\d+)", out)
    ok = code == 101 and found is not None and line is not None and int(found.group(1)) == line
    note = f"\nexpected exit 101 and `{want}...main.grz:{line}`"
    return row("program", f"more than the range holds traps with `{TRAP_KIND}` at its line", ok, out + note)


def gh_api(path, method="GET", fields=None, raw=False):
    cmd = ["gh", "api", "-X", method, path]
    for k, v in (fields or {}).items():
        cmd += ["-f", f"{k}={v}"]
    p = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if p.returncode != 0:
        raise RuntimeError(f"gh api {path}: {p.stderr.decode(errors='replace').strip()}")
    return p.stdout if raw else (json.loads(p.stdout) if p.stdout.strip() else None)


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, stdout=subprocess.PIPE, encoding="utf-8").stdout.strip()


def start_installation_run(sha, branch):
    """Starts the Candidate workflow on the branch and finds its run."""
    since = datetime.datetime.now(datetime.timezone.utc) - datetime.timedelta(seconds=30)
    gh_api(f"repos/{REPO}/actions/workflows/{WORKFLOW}/dispatches", "POST", {"ref": branch})
    for _ in range(30):
        time.sleep(10)
        runs = gh_api(f"repos/{REPO}/actions/workflows/{WORKFLOW}/runs?event=workflow_dispatch&per_page=20")
        for r in runs["workflow_runs"]:
            created = datetime.datetime.fromisoformat(r["created_at"].replace("Z", "+00:00"))
            if r["head_sha"] == sha and created >= since:
                return r["id"]
    raise RuntimeError("the Candidate run did not appear")


def wait_for(run_id):
    deadline = time.time() + WAIT_MINUTES * 60
    while True:
        run = gh_api(f"repos/{REPO}/actions/runs/{run_id}")
        if run["status"] == "completed":
            return run
        if time.time() > deadline:
            raise RuntimeError(f"run {run_id} did not finish in {WAIT_MINUTES} minutes")
        time.sleep(POLL_SECONDS)


REPORT_BEGIN = "=== candidate-report.json begin ==="
REPORT_END = "=== candidate-report.json end ==="


def report_from_log(log):
    """The report that tests/candidate/report.py prints between markers."""
    lines = log.decode("utf-8", errors="replace").splitlines()
    inside = False
    for line in lines:
        # Each line of a job's log starts with its time.
        text = line.split(" ", 1)[1] if line[:4].isdigit() and " " in line else line
        if text.strip() == REPORT_BEGIN:
            inside = True
        elif inside:
            return json.loads(text)
    return None


def candidate_report(run_id):
    """The Candidate run's report: its artifact, or else the log of its
    `report` job (artifacts are stored on a host some networks refuse)."""
    arts = gh_api(f"repos/{REPO}/actions/runs/{run_id}/artifacts?per_page=100")["artifacts"]
    art = next((a for a in arts if a["name"] == "candidate-report"), None)
    if art is not None:
        try:
            data = gh_api(f"repos/{REPO}/actions/artifacts/{art['id']}/zip", raw=True)
            with zipfile.ZipFile(io.BytesIO(data)) as z:
                return json.loads(z.read("candidate-report.json"))
        except (RuntimeError, zipfile.BadZipFile, KeyError):
            pass
    jobs = gh_api(f"repos/{REPO}/actions/runs/{run_id}/jobs?per_page=100")["jobs"]
    job = next((j for j in jobs if j["name"] == "report"), None)
    if job is not None:
        report = report_from_log(gh_api(f"repos/{REPO}/actions/jobs/{job['id']}/logs", raw=True))
        if report is not None:
            return report
    raise RuntimeError(f"run {run_id} has no candidate report, neither as an artifact nor in the log of its report job")


def front_installation(run_id=None):
    sha = git("rev-parse", "HEAD")
    branch = git("rev-parse", "--abbrev-ref", "HEAD")
    try:
        if run_id is None:
            remote = git("ls-remote", "origin", f"refs/heads/{branch}").split("\t")[0]
            if remote != sha:
                return [row("installation", "the commit under test is pushed", False, f"origin/{branch} is at {remote or 'nothing'}, HEAD is {sha}: push it first")]
            run_id = start_installation_run(sha, branch)
        run = wait_for(run_id)
        report = candidate_report(run_id)
    except RuntimeError as e:
        return [row("installation", "the Candidate workflow ran", False, str(e))]
    url = run.get("html_url", f"https://github.com/{REPO}/actions/runs/{run_id}")
    rows = []
    if run.get("head_sha") != sha:
        rows.append(row("installation", "the run tested the commit under test", False, f"{url} tested {run.get('head_sha')}, HEAD is {sha}"))
    for r in report["rows"]:
        rows.append(row("installation", f"{r['id']} ({r['system']})", r["result"] == "pass", f"{url}\n{r['evidence']}"))
    return rows


def book_programs():
    files = []
    for kind in ("pass", "build", "trap", "test"):
        for path in sorted(glob.glob(os.path.join(BOOK, kind, "*"))):
            if path.endswith(".grz"):
                files.append(path)
            elif os.path.isdir(path):
                files.extend(sorted(glob.glob(os.path.join(path, "*.grz"))))
    # The messy program of Chapter 2 is out of style on purpose.
    return [f for f in files if not f.endswith("ch02-02.grz")]


def front_tools():
    rows = []
    files = book_programs()
    code, out = sh([grizzly(), "fmt", "--check"] + files)
    rows.append(row("tools", f"`grizzly fmt --check` on the {len(files)} programs of the book changes none", code == 0, out))
    code, out = sh(["cargo", "test", "--test", "fmt_corpus"])
    rows.append(row("tools", "the formatter's style is the book's, in the four languages", code == 0, out))
    code, out = sh(["cargo", "test", "--test", "debugger", "--", "--nocapture"], env={"GRIZZLY_DEBUGGER_REQUIRED": "1"})
    rows.append(row("tools", "the debugger stops on a Grizzly line", code == 0, out))
    code, out = sh([sys.executable, "docs/tools/check_highlighting.py"])
    rows.append(row("tools", "the editor grammar colors every program of the book", code == 0, out))
    code, out = sh([sys.executable, "docs/tools/extract_cases.py", "--check"])
    rows.append(row("tools", "the book's cases are the book's programs", code == 0, out))
    return rows


def front_fuzzing(seconds, seed=None):
    sys.path.insert(0, os.path.join(ROOT, "tests", "fuzz"))
    import fuzz

    seed = seed if seed is not None else int(time.time())
    result = fuzz.fuzz(seconds, seed, grizzly())
    summary = (
        f"{result['generated']} programs generated and {result['mutated']} mutated from the book's in "
        f"{result['elapsed']} s (budget {seconds} s, seed {seed}); {result['accepted']} accepted by the compiler"
    )
    rows = [row("fuzzing", f"the compiler fuzzer for {seconds} s: no crash, no C warning, no sanitizer report, the same output in both builds", not result["findings"], summary)]
    for f in result["findings"]:
        evidence = f"seed {f['seed']} ({f['origin']})\n{f['program']}\n--- what went wrong\n{f['detail']}"
        rows.append(row("fuzzing", f"finding of the `{f['oracle']}` oracle: {fuzz.kind_of(f['oracle'], f['detail'])}", False, evidence))
    return rows


# ---------------------------------------------------------------- report


def chapters():
    found = set()
    for path in glob.glob(os.path.join(BOOK, "*", "*")):
        m = re.match(r"ch(\d\d)-", os.path.basename(path))
        if m:
            found.add(int(m.group(1)))
    return sorted(found)


def next_round(version, folder=RESULTS):
    taken = [int(m.group(1)) for p in glob.glob(os.path.join(folder, f"{version}-round-*.json")) if (m := re.search(r"-round-(\d+)\.json$", p))]
    return max(taken, default=0) + 1


def markdown(result):
    rows = result["rows"]
    defects = [r for r in rows if r["result"] != "pass"]
    lines = [
        f"# Integration round {result['round']} of {result['version']}",
        "",
        f"Commit `{result['commit']}`, {result['date']}. Chapters of the book whose programs ran: {', '.join(str(c) for c in result['chapters'])}.",
        "",
        f"**{len(defects)} defect(s) found** in {len(rows)} checks." if defects else f"**No defect found** in {len(rows)} checks.",
        "",
    ]
    if result.get("fixed"):
        lines += [f"Fixed since the previous round: {', '.join(result['fixed'])}.", ""]
    if result.get("skipped"):
        lines += [f"Not run in this round (`--skip`): {', '.join(result['skipped'])}.", ""]
    titles = {
        "program": "The integration program",
        "installation": "Clean installation and the book as a reader",
        "tools": "The tools end to end",
        "fuzzing": "Attack on the guarantees: fuzzing of the compiler and of the generated programs",
    }
    for front in FRONTS:
        mine = [r for r in rows if r["front"] == front]
        if not mine:
            continue
        lines += [f"## {titles[front]}", "", "| Check | Result |", "| --- | --- |"]
        lines += [f"| {r['check']} | {'Pass' if r['result'] == 'pass' else 'Fail'} |" for r in mine]
        lines.append("")
    lines += ["## Not covered yet", "", "| Front | Comes with |", "| --- | --- |"]
    lines += [f"| {what} | {when} |" for what, when in NOT_COVERED]
    lines.append("")
    if defects:
        lines += ["## Defects", ""]
        for r in defects:
            lines += [f"### {r['check']}", "", "```text", r["evidence"].replace("```", "'''"), "```", ""]
    return "\n".join(lines)


def run_round(version, skip=(), installation_run=None, fixed=(), fuzz_seconds=FUZZ_SECONDS, fuzz_seed=None):
    if "program" not in skip or "tools" not in skip or "fuzzing" not in skip:
        code, out = sh(["cargo", "build"])
        if code != 0:
            raise RuntimeError("cargo build failed:\n" + tail(out))
    rows = []
    if "program" not in skip:
        rows += front_program()
    if "installation" not in skip:
        rows += front_installation(installation_run)
    if "tools" not in skip:
        rows += front_tools()
    if "fuzzing" not in skip:
        rows += front_fuzzing(fuzz_seconds, fuzz_seed)
    return {
        "version": version,
        "commit": git("rev-parse", "HEAD"),
        "date": datetime.date.today().isoformat(),
        "chapters": chapters(),
        "skipped": [f for f in FRONTS if f in skip],
        "fixed": list(fixed),
        "rows": rows,
    }


def save(result, folder=RESULTS):
    os.makedirs(folder, exist_ok=True)
    result["round"] = next_round(result["version"], folder)
    base = os.path.join(folder, f"{result['version']}-round-{result['round']}")
    with open(base + ".json", "w", encoding="utf-8") as f:
        json.dump(result, f, ensure_ascii=False, indent=2)
        f.write("\n")
    with open(base + ".md", "w", encoding="utf-8") as f:
        f.write(markdown(result) + "\n")
    return base


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    target = parser.add_mutually_exclusive_group(required=True)
    target.add_argument("--save", metavar="VERSION", help="run the round and write its report")
    target.add_argument("--version", help="run the round and only print its report")
    parser.add_argument("--skip", action="append", default=[], choices=FRONTS, help="leave a front out (not with --save)")
    parser.add_argument("--installation-run", type=int, help="a Candidate run of this commit, instead of starting one")
    parser.add_argument("--fixed", default="", help="bugs fixed since the previous round, as BUG-001,BUG-002")
    parser.add_argument("--fuzz-seconds", type=int, default=FUZZ_SECONDS, help="the budget of the fuzzing front")
    parser.add_argument("--fuzz-seed", type=int, help="the seed of the fuzzing front, to repeat a round")
    args = parser.parse_args(argv)
    if args.save and args.skip:
        parser.error("a saved round runs every front")
    version = args.save or args.version
    fixed = [b for b in args.fixed.split(",") if b]
    result = run_round(version, set(args.skip), args.installation_run, fixed, args.fuzz_seconds, args.fuzz_seed)
    if args.save:
        base = save(result)
        print(markdown(result))
        print(f"\nwritten {os.path.relpath(base, ROOT)}.md and .json")
    else:
        result["round"] = next_round(version)
        print(markdown(result))
    return 1 if any(r["result"] != "pass" for r in result["rows"]) else 0


if __name__ == "__main__":
    sys.exit(main())
