"""The integration round of a stage (ADR-0030).

    python3 tests/integration/round.py --save v0.4.0
    python3 tests/integration/round.py --version v0.4.0 --skip installation

Runs every front of the round the stage supports, from Chapter 1 of the book
to the stage's last chapter, and writes one report: what ran, with what
evidence, and every defect found. With --save it is written to
tests/integration/results/<version>-round-<N>.md and .json, N being the next
free number; without it, only printed. Exits 1 when the round found a defect.

The fronts:
  program       the integration program (tests/integration/pass/inventory),
                the package `app` and the library `stock` it depends on:
                the suite case, the tests of both with their tests folders,
                the formatter and the scenario that traps;
  installation  a clean installation from the public installers on Linux,
                macOS and Windows and the book's programs run with what was
                installed: the Candidate workflow (.github/workflows/
                candidate.yml) on the commit under test, started here
                through GitHub's API (`gh`) and waited for, or the run given
                with --installation-run;
  tools         the formatter over every program of the book, the debugger,
                the language server on every name of every program, the
                editor grammar and the book's cases;
  packages      the integration program through the tools of packages, end
                to end: its build and the incremental build, `stock` as a Git
                dependency, `vendor` and a build without the network or git,
                `doc` and `check --docs`, `fix` on a mistake, the language
                server on a file of the program, and `test --fuzz` on its
                bytes test;
  boards        the ESP32-S3 and the Arduino Uno in their emulators, with the
                toolchains of GRIZZLY_BOARDS: the driver of Chapter 29, the
                echo and the size of the Uno, and the programs of the suite;
  fuzzing       the attack on the guarantees (IMP-044): programs generated
                and mutated from the book's, held to the oracles of
                tests/fuzz/fuzz.py for the budget of --fuzz-seconds, which
                the report writes with the seed, and the programs of
                tests/fuzz/drops.py against the model of when values end,
                and the ones of tests/fuzz/owners.py, which mix owners and
                references, for the same budget; and the functions of
                tests/fuzz/both_times.py, each run in the compiler and in
                the program;
  service       a long-running service under load (tests/integration/
                service, driven by tests/integration/load.py): tasks that
                answer requests, some of which trap, for the budget of
                --service-seconds, held to its answers, its memory, its
                threads and its end, in the release build, the development
                build and the ones with the sanitizers;
and the fronts a later stage brings, listed as not covered yet.
"""

import argparse
import datetime
import glob
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
HERE = os.path.join(ROOT, "tests", "integration")
RESULTS = os.path.join(HERE, "results")
INVENTORY = os.path.join(HERE, "pass", "inventory")
PROGRAM = os.path.join(INVENTORY, "app")
LIBRARY = os.path.join(INVENTORY, "stock")
MAIN = os.path.join(PROGRAM, "src", "main.grz")
BOOK = os.path.join(ROOT, "tests", "book")
REPO = "LeviGuilherme/grizzly"
WORKFLOW = "candidate.yml"
EVIDENCE_LINES = 40
POLL_SECONDS = 60
WAIT_MINUTES = 120

FRONTS = ("program", "installation", "tools", "packages", "boards", "c", "fuzzing", "service")
FUZZ_SECONDS = 600
SERVICE_SECONDS = 300

# The fronts of ADR-0030 that come with later stages, and the release that
# brings each. A stage that brings one moves it into FRONTS.
NOT_COVERED = [
    ("The book in its three translations", "v1.0.0"),
]

# The integration program's scenario that must trap: more of an item than
# its range holds. The line is the one marked in main.grz.
TRAP_INPUT = "add parafuso 120 25\nadd parafuso 900 25\n"
TRAP_KIND = "convert"
TRAP_MARKER = "// trap: convert"

# How many programs of tests/fuzz/drops.py the fuzzing front runs.
DROPS = 10000

# How many functions run in the compiler and in the program (SC-002 of
# specs/038-at-compile-time).
BOTH_TIMES = 10000

# The bytes test of the library that the packages front fuzzes, and for how
# long; Clang only (ADR-0036).
BYTES_TEST = "worth_is_the_sum_of_what_was_put"
BYTES_SECONDS = 30
# The scenario every build of the program must answer the same way.
SESSION_INPUT = "add parafuso 120 25\nadd porca 300 10\ntotal\n"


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


def workspace():
    """A copy of the integration program in a new temporary folder, so that
    its builds never write into the repository."""
    folder = tempfile.mkdtemp(prefix="grz-round-")
    target = os.path.join(folder, "inventory")
    shutil.copytree(INVENTORY, target, ignore=shutil.ignore_patterns("build"))
    return target


def program_files(root=INVENTORY):
    return sorted(glob.glob(os.path.join(root, "*", "src", "*.grz")) + glob.glob(os.path.join(root, "*", "tests", "*.grz")))


def front_program():
    rows = []
    code, out = sh(["cargo", "test", "--test", "suite", "--", "integration/pass"])
    rows.append(row("program", "the suite case, development and release builds, with the sanitizers", code == 0, out))
    ws = workspace()
    try:
        for name in ("app", "stock"):
            code, out = sh([grizzly(), "test"], cwd=os.path.join(ws, name))
            rows.append(row("program", f"`grizzly test` runs the tests of `{name}`, its tests folder included", code == 0 and "0 failed" in out, out))
        code, out = sh([grizzly(), "fmt", "--check"] + program_files())
        rows.append(row("program", "`grizzly fmt --check` leaves it as it is", code == 0, out))
        rows.append(trap_scenario(os.path.join(ws, "app")))
    finally:
        shutil.rmtree(os.path.dirname(ws), ignore_errors=True)
    return rows


def marked_line(path, marker):
    with open(path, encoding="utf-8") as f:
        for n, line in enumerate(f, 1):
            if marker in line:
                return n
    return None


def trap_scenario(app):
    line = marked_line(MAIN, TRAP_MARKER)
    code, out = sh([grizzly(), "run"], stdin=TRAP_INPUT, cwd=app)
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
    code, out = sh(["cargo", "test", "--release", "--test", "editor"], env={"GRIZZLY_EDITOR_ALL": "1"})
    rows.append(row("tools", "the language server answers for every name of every program", code == 0, out))
    code, out = sh([sys.executable, "docs/tools/check_highlighting.py"])
    rows.append(row("tools", "the editor grammar colors every program of the book", code == 0, out))
    code, out = sh([sys.executable, "docs/tools/extract_cases.py", "--check"])
    rows.append(row("tools", "the book's cases are the book's programs", code == 0, out))
    return rows


def git_in(folder, *args):
    return sh(["git", "-c", "user.name=Round", "-c", "user.email=round@example.com", "-c", "init.defaultBranch=main",
               "-c", "core.autocrlf=false", *args], cwd=folder)


def file_url(path):
    path = path.replace("\\", "/")
    return f"file://{path}" if path.startswith("/") else f"file:///{path}"


def path_without_git():
    """The PATH with no folder that holds git, or None when git sits next to
    something the build needs (then the vendor check runs with git present)."""
    exe = shutil.which("git")
    if exe is None:
        return os.environ.get("PATH", "")
    holder = os.path.dirname(os.path.realpath(exe))
    kept = [d for d in os.environ.get("PATH", "").split(os.pathsep) if d and os.path.realpath(d) != holder]
    cc = os.environ.get("CC", "clang")
    if shutil.which(cc, path=os.pathsep.join(kept)) is None:
        return None
    return os.pathsep.join(kept)


def answers(out):
    """What a run of the program printed: the output without the command
    line that `sh` writes first and without the compiler's warnings (such as
    the one for a CC that is set)."""
    return [l for l in out.split("\n")[1:] if not l.startswith("warning:")]


def check_packages(ws):
    """The build, the incremental build, a Git dependency, `vendor` and a
    build that needs neither the network nor git."""
    rows = []
    app = os.path.join(ws, "app")
    exe = os.path.join(app, "build", "inventory" + (".exe" if os.name == "nt" else ""))
    code, out = sh([grizzly(), "build"], cwd=app)
    built = code == 0 and os.path.isfile(exe)
    rows.append(row("packages", "`grizzly build` builds the program and its path dependency into `build/`", built, out))
    expected = answers(sh([exe], stdin=SESSION_INPUT)[1]) if built else None
    before = os.path.getmtime(exe) if built else None
    code, out = sh([grizzly(), "build"], cwd=app)
    rows.append(row("packages", "a second `grizzly build` with nothing changed leaves the program as it is", code == 0 and built and os.path.getmtime(exe) == before, out))
    lib = os.path.join(ws, "stock", "src", "lib.grz")
    with open(lib, "a", encoding="utf-8") as f:
        f.write("\npub u32 round_mark() {\n    return 1;\n}\n")
    code, out = sh([grizzly(), "build"], cwd=app)
    again = code == 0 and os.path.getmtime(exe) != before
    rows.append(row("packages", "a change in the dependency builds the program again", again, out))

    # `stock` published as a Git repository with a tag, replacing the path.
    home = os.path.join(os.path.dirname(ws), "home")
    repo = os.path.join(os.path.dirname(ws), "stock-repo")
    shutil.copytree(os.path.join(ws, "stock"), repo, ignore=shutil.ignore_patterns("build"))
    log = ""
    for args in (["init", "--quiet"], ["add", "-A"], ["commit", "--quiet", "-m", "stock 0.1.0"], ["tag", "v0.1.0"]):
        code, out = git_in(repo, *args)
        log += out
        if code != 0:
            break
    env = {"GRIZZLY_HOME": home, "GIT_CEILING_DIRECTORIES": os.path.dirname(ws)}
    if code == 0:
        code, out = sh([grizzly(), "add", "stock", "--git", file_url(repo), "--version", "0.1"], cwd=app, env=env)
        log += out
    if code == 0:
        code, out = sh([grizzly(), "run"], stdin=SESSION_INPUT, cwd=app, env=env)
        log += out
    with open(os.path.join(app, "grizzly.lock"), encoding="utf-8") as f:
        lock = f.read()
    git_ok = code == 0 and expected is not None and answers(out) == expected and 'version = "0.1.0"' in lock and "commit = " in lock
    rows.append(row("packages", "`stock` as a Git dependency with a version: `add`, the lock and the same answers", git_ok, log + "\n" + lock))

    code, out = sh([grizzly(), "vendor"], cwd=app, env=env)
    log = out
    shutil.rmtree(repo, ignore_errors=True)
    shutil.rmtree(home, ignore_errors=True)
    shutil.rmtree(os.path.join(app, "build"), ignore_errors=True)
    no_git = path_without_git()
    offline = dict(env, **({"PATH": no_git} if no_git is not None else {}))
    if code == 0:
        code, out = sh([grizzly(), "run"], stdin=SESSION_INPUT, cwd=app, env=offline)
        log += out
    vendored = code == 0 and expected is not None and answers(out) == expected
    what = "without the repository, the cache" + (" or git" if no_git is not None else "")
    rows.append(row("packages", f"`grizzly vendor`, then the program builds and runs {what}", vendored, log))
    return rows


def check_doc(ws):
    rows = []
    stock = os.path.join(ws, "stock")
    code, out = sh([grizzly(), "check", "--docs", "--deny-warnings"], cwd=stock)
    rows.append(row("packages", "`grizzly check --docs --deny-warnings`: every public item of `stock` is documented", code == 0, out))
    code, out = sh([grizzly(), "doc"], cwd=stock)
    page = os.path.join(stock, "build", "doc", "stock.html")
    text = ""
    if os.path.isfile(page):
        with open(page, encoding="utf-8") as f:
            text = f.read()
    ok = code == 0 and os.path.isfile(os.path.join(stock, "build", "doc", "index.html")) and all(
        name in text for name in ("Shelf", "Item", "worth", "How many there are"))
    rows.append(row("packages", "`grizzly doc` writes the pages of `stock` with its public items", ok, out + "\n" + tail(text, 10)))
    code, out = sh([grizzly(), "doc", "--list"], cwd=stock)
    rows.append(row("packages", "`grizzly doc --list` prints the public interface", code == 0 and "Shelf" in out and "worth" in out, out))
    return rows


def check_fix(ws):
    """A semicolon taken away from the program, then `grizzly fix`."""
    main = os.path.join(ws, "app", "src", "main.grz")
    with open(main, encoding="utf-8") as f:
        original = f.read()
    broken = original.replace("    io.println(\"{lines} linhas\");", "    io.println(\"{lines} linhas\")", 1)
    with open(main, "w", encoding="utf-8", newline="") as f:
        f.write(broken)
    code, out = sh([grizzly(), "fix"], cwd=os.path.join(ws, "app"))
    with open(main, encoding="utf-8") as f:
        fixed = f.read()
    ok = broken != original and code == 0 and fixed == original
    return [row("packages", "`grizzly fix` puts back a semicolon taken from the program, and it checks again", ok, out)]


class Lsp:
    """A client of `grizzly lsp` on standard input and output."""

    def __init__(self, cwd):
        self.proc = subprocess.Popen([grizzly(), "lsp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, cwd=cwd)
        self.messages = []
        self.cond = threading.Condition()
        self.next = 0
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        out = self.proc.stdout
        while True:
            length = None
            while True:
                line = out.readline()
                if not line:
                    return
                line = line.strip()
                if not line:
                    break
                if line.lower().startswith(b"content-length:"):
                    length = int(line.split(b":")[1])
            body = out.read(length or 0)
            with self.cond:
                self.messages.append(json.loads(body))
                self.cond.notify_all()

    def send(self, message):
        body = json.dumps(dict(message, jsonrpc="2.0")).encode("utf-8")
        self.proc.stdin.write(b"Content-Length: %d\r\n\r\n" % len(body) + body)
        self.proc.stdin.flush()

    def wait(self, test, seconds=30):
        with self.cond:
            end = time.monotonic() + seconds
            while True:
                for i, m in enumerate(self.messages):
                    if test(m):
                        return self.messages.pop(i)
                left = end - time.monotonic()
                if left <= 0:
                    return None
                self.cond.wait(left)

    def request(self, method, params):
        self.next += 1
        n = self.next
        self.send({"id": n, "method": method, "params": params})
        return self.wait(lambda m: m.get("id") == n)

    def diagnostics(self, uri):
        m = self.wait(lambda m: m.get("method") == "textDocument/publishDiagnostics" and m["params"]["uri"] == uri)
        return None if m is None else [(d.get("code"), d["range"]["start"]["line"]) for d in m["params"]["diagnostics"]]

    def stop(self):
        try:
            self.request("shutdown", None)
            self.send({"method": "exit"})
            self.proc.wait(timeout=10)
        except Exception:
            self.proc.kill()


def check_lsp(ws):
    """The language server on the program's main file: clean as it is, the
    error and its line after a change, clean again after the change back,
    and the definition of a function of the dependency."""
    app = os.path.join(ws, "app")
    main = os.path.join(app, "src", "main.grz")
    with open(main, encoding="utf-8") as f:
        text = f.read()
    uri = file_url(main)
    lines = text.split("\n")
    at = next(i for i, l in enumerate(lines) if "u32 lines = 0;" in l)
    broken = "\n".join(lines[:at] + [lines[at].replace("u32 lines = 0;", "u32 lines = nothing;")] + lines[at + 1:])
    call = next(i for i, l in enumerate(lines) if "stock.find(shelf, name)" in l)
    column = lines[call].index("stock.find(") + len("stock.")
    log = []
    client = Lsp(app)
    try:
        init = client.request("initialize", {"processId": None, "rootUri": file_url(app), "capabilities": {}})
        log.append(f"initialize: {'answered' if init else 'no answer'}")
        client.send({"method": "initialized", "params": {}})
        client.send({"method": "textDocument/didOpen", "params": {"textDocument": {"uri": uri, "languageId": "grizzly", "version": 1, "text": text}}})
        clean = client.diagnostics(uri)
        log.append(f"open: {clean}")
        client.send({"method": "textDocument/didChange", "params": {"textDocument": {"uri": uri, "version": 2}, "contentChanges": [{"text": broken}]}})
        wrong = client.diagnostics(uri)
        log.append(f"change: {wrong}")
        client.send({"method": "textDocument/didChange", "params": {"textDocument": {"uri": uri, "version": 3}, "contentChanges": [{"text": text}]}})
        back = client.diagnostics(uri)
        log.append(f"change back: {back}")
        found = client.request("textDocument/definition", {"textDocument": {"uri": uri}, "position": {"line": call, "character": column}})
        log.append(f"definition: {found and found.get('result')}")
    finally:
        client.stop()
    result = (found or {}).get("result") or []
    target = result[0] if isinstance(result, list) and result else result if isinstance(result, dict) else {}
    rows = [
        row("packages", "the language server: the program as it is has no diagnostic, a mistake gets its code at its line, and fixing it clears it",
            clean == [] and wrong is not None and ("E0101", at) in wrong and back == [], "\n".join(log)),
        row("packages", "the language server: the definition of a function of the dependency is in `stock`",
            str(target.get("uri", "")).replace("\\", "/").endswith("stock/src/lib.grz"), "\n".join(log)),
    ]
    return rows


def check_bytes_test(ws):
    cc = os.environ.get("CC", "clang")
    if "clang" not in os.path.basename(cc):
        return [row("packages", f"`grizzly test --fuzz` on the bytes test of `stock`", False, f"CC is {cc}; the search needs Clang")]
    code, out = sh([grizzly(), "test", "--fuzz", BYTES_TEST, "--seconds", str(BYTES_SECONDS)], cwd=os.path.join(ws, "stock"))
    return [row("packages", f"`grizzly test --fuzz` on the bytes test of `stock` for {BYTES_SECONDS} s finds nothing", code == 0, out)]


def front_packages():
    rows = []
    for check in (check_packages, check_doc, check_fix, check_lsp, check_bytes_test):
        ws = workspace()
        try:
            rows += check(ws)
        except Exception as e:  # a check that breaks is a defect of the round's run, shown with its cause
            rows.append(row("packages", f"{check.__name__} ran to the end", False, f"{type(e).__name__}: {e}"))
        finally:
            shutil.rmtree(os.path.dirname(ws), ignore_errors=True)
    return rows


def front_boards():
    """The two chips in their emulators (Chapters 29 and 30). The toolchains
    come from GRIZZLY_BOARDS, as in the Boards workflow."""
    rows = []
    boards = {"GRIZZLY_BOARDS_REQUIRED": "1", "GRIZZLY_SKIP_SANITIZERS": "1"}
    for what, command, env in (
        ("the driver of Chapter 29, the heartbeat of Chapter 31 and the echoes by interrupt answer in the emulators, and the programs of the Uno are near the size of C", ["--test", "boards"], boards),
        ("the programs for a chip give their output in the emulators", ["--test", "suite", "--", "etapa-8"], boards),
        ("the programs of the computer give the same output on the ESP32-S3", ["--test", "suite"], {"GRIZZLY_SUITE_TARGET": "esp32s3"}),
        ("the programs of the computer compile for the Uno", ["--test", "suite"], {"GRIZZLY_SUITE_TARGET": "atmega328p"}),
    ):
        code, out = sh(["cargo", "test", *command], env=env)
        rows.append(row("boards", what, code == 0, out))
    code, out = sh([sys.executable, os.path.join("tests", "boards", "long.py"), "--grizzly", grizzly()])
    rows.append(row("boards", "ten minutes of tasks that calculate, talk and are interrupted end right on both chips", code == 0, out))
    return rows


def front_c():
    """Libraries of C that the round downloads: their headers, and a
    calculation (Chapter 30)."""
    rows = []
    for what, only in (
        ("the C of a program that calls every function of ggml, OpenCL and HIP agrees with their headers", "headers"),
        ("a layer calculated by ggml has the same bits from Grizzly and from C", "ggml"),
    ):
        code, out = sh([sys.executable, os.path.join("tests", "c", "others.py"), "--only", only])
        rows.append(row("c", what, code == 0, out))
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
    code, out = sh([sys.executable, os.path.join(ROOT, "tests", "fuzz", "drops.py"), "--programs", str(DROPS), "--seed", str(seed)], cwd=ROOT)
    rows += front_owners(seconds, seed)
    rows += front_both_times(seed)
    rows.append(row("fuzzing", f"{DROPS} programs of moves, `take` and early exits end each value once, in the order of the model", code == 0, out))
    return rows


def front_owners(seconds, seed):
    """The programs that mix owners and references (rule 14 of
    specs/035-measures)."""
    import owners

    result = owners.fuzz(seconds, seed, grizzly())
    summary = f"{result['programs']} programs, {result['lines']} lines, in {result['elapsed']} s (budget {seconds} s, seed {seed})"
    what = "no crash, no C warning, no sanitizer report, the same output in both builds and in the order written"
    rows = [row("fuzzing", f"programs that mix owners and references for {seconds} s: {what}", not result["findings"], summary)]
    for f in result["findings"]:
        evidence = f"seed {f['seed']} (tests/fuzz/owners.py)\n{f['program']}\n--- what went wrong\n{f['detail']}"
        rows.append(row("fuzzing", f"finding of the `{f['oracle']}` oracle: {f['kind']}", False, evidence))
    return rows


def front_both_times(seed):
    """What a function gives in the compiler is what it gives in the program."""
    import both_times

    rows = []
    for what, result in [
        (f"{BOTH_TIMES} functions", both_times.fuzz(BOTH_TIMES, seed, grizzly())),
        ("the functions of the suite with no parameters", both_times.suite(grizzly())),
    ]:
        findings = result.pop("findings")
        summary = ", ".join(f"{v} {k}" for k, v in result.items()) + f" (seed {seed})"
        check = f"{what} give the same in the compiler and in the program, or end in the same trap"
        rows.append(row("fuzzing", check, not findings, "\n\n".join([summary] + findings)))
    return rows


def front_service(seconds, seed=None):
    sys.path.insert(0, HERE)
    import load

    seed = seed if seed is not None else int(time.time())
    code, out = sh([grizzly(), "fmt", "--check", load.SERVICE])
    rows = [row("service", "`grizzly fmt --check` leaves the service as it is", code == 0, out)]
    for build, problems, summary in load.run(seconds, seed, grizzly()):
        what = f"the {build} build under load: {summary}"
        rows.append(row("service", what, not problems, "\n".join(problems[:EVIDENCE_LINES]) or summary))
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
        "packages": "Packages, the language server, `doc` and `fix` end to end",
        "boards": "The ESP32-S3 and the Arduino Uno in their emulators",
        "c": "Libraries of C: ggml, OpenCL and HIP",
        "fuzzing": "Attack on the guarantees: fuzzing of the compiler and of the generated programs",
        "service": "A long-running service under load",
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


def run_round(version, skip=(), installation_run=None, fixed=(), fuzz_seconds=FUZZ_SECONDS, fuzz_seed=None, service_seconds=SERVICE_SECONDS):
    if any(f not in skip for f in FRONTS if f != "installation"):
        code, out = sh(["cargo", "build"])
        if code != 0:
            raise RuntimeError("cargo build failed:\n" + tail(out))
    rows = []
    if "program" not in skip:
        rows += front_program()
    if "tools" not in skip:
        rows += front_tools()
    if "packages" not in skip:
        rows += front_packages()
    if "boards" not in skip:
        rows += front_boards()
    if "c" not in skip:
        rows += front_c()
    if "fuzzing" not in skip:
        rows += front_fuzzing(fuzz_seconds, fuzz_seed)
    if "service" not in skip:
        rows += front_service(service_seconds, fuzz_seed)
    # Last: a hosted machine can take long to come, and nothing here waits.
    if "installation" not in skip:
        rows += front_installation(installation_run)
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
    parser.add_argument("--fuzz-seed", type=int, help="the seed of the fuzzing and service fronts, to repeat a round")
    parser.add_argument("--service-seconds", type=int, default=SERVICE_SECONDS, help="the budget of the service under load")
    args = parser.parse_args(argv)
    if args.save and args.skip:
        parser.error("a saved round runs every front")
    version = args.save or args.version
    fixed = [b for b in args.fixed.split(",") if b]
    result = run_round(version, set(args.skip), args.installation_run, fixed, args.fuzz_seconds, args.fuzz_seed, args.service_seconds)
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
