"""Conformance check of a pull request against the contribution rules.

Reads the pull request's description and changed files and fails when the
documentation its path of the Dev Cycle Protocol requires is missing
(ADR 0013, specs/007-contribution-governance/contracts/pull-request-description.md).

    python docs/tools/check_contribution.py --event "$GITHUB_EVENT_PATH"
    python docs/tools/check_contribution.py --body-file body.md --base origin/dev --head HEAD
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Callable, Optional

AGREEMENT = "I agree to the Contributor License Agreement in CONTRIBUTING.md."
CLARIFICATION_MARKER = "[NEEDS " + "CLARIFICATION"
CODE_PATHS = ("src/", "installer/", "editors/", "install.sh")
SPEC_FILES = ("spec.md", "plan.md", "tasks.md")
FIRST_TIME_ASSOCIATIONS = {"FIRST_TIME_CONTRIBUTOR", "FIRST_TIMER", "NONE"}
ARCHITECTURE_RECORDS = ("docs/adr/", "docs/architecture/compiler.md")

PATH_LINE = re.compile(r"^\s*path:\s*(full|short|release)\b", re.IGNORECASE | re.MULTILINE)
BACKLOG_ID = re.compile(r"\b(?:FEAT|BUG|IMP|ADJ)-\d+\b")
SPEC_FOLDER = re.compile(r"^specs/(\d{3}-[^/]+)/")
HTML_COMMENT = re.compile(r"<!--.*?-->", re.DOTALL)

GUIDE = "See CONTRIBUTING.md"


@dataclass(frozen=True)
class Change:
    status: str
    path: str

    @property
    def kept(self) -> bool:
        return not self.status.startswith("D")


@dataclass
class PullRequest:
    body: str
    changes: list[Change]
    author_association: str
    base: str
    head: str
    read_spec_file: Callable[[str, str], Optional[str]]


@dataclass(frozen=True)
class Failure:
    rule: str
    message: str


def declared_path(body: str) -> Optional[str]:
    match = PATH_LINE.search(HTML_COMMENT.sub("", body))
    return match.group(1).lower() if match else None


def touches_code(changes: list[Change]) -> bool:
    return any(c.path.startswith(CODE_PATHS) or c.path == "install.sh" for c in changes)


def changed_spec_folders(changes: list[Change]) -> list[str]:
    folders = []
    for change in changes:
        match = SPEC_FOLDER.match(change.path)
        if change.kept and match and match.group(1) not in folders:
            folders.append(match.group(1))
    return folders


def changes_plan(changes: list[Change]) -> bool:
    return any(c.kept and c.path.startswith("docs/plans/") and c.path.endswith(".md") for c in changes)


def check_full(pr: PullRequest) -> list[Failure]:
    folders = changed_spec_folders(pr.changes)
    has_plan = changes_plan(pr.changes)
    if not touches_code(pr.changes):
        if folders or has_plan:
            return []
        return [Failure("spec", f"A full-path pull request brings its spec folder (specs/NNN-slug/) or its plan (docs/plans/). Use the short path for a small change. {GUIDE}, \"Paths\".")]

    failures = []
    complete = [f for f in folders if all(pr.read_spec_file(f, name) is not None for name in SPEC_FILES)]
    if not complete:
        failures.append(Failure("spec", f"This pull request changes code on the full path but brings no complete spec folder: specs/NNN-slug/ with {', '.join(SPEC_FILES)}. Run /speckit-specify, /speckit-plan and /speckit-tasks. {GUIDE}, \"Full path\"."))
    if not has_plan:
        failures.append(Failure("plan", f"This pull request changes code on the full path but brings no plan in docs/plans/. Save it with plan-memory save_plan --spec-dir. {GUIDE}, \"Full path\"."))
    for folder in complete:
        open_files = [name for name in SPEC_FILES if CLARIFICATION_MARKER in (pr.read_spec_file(folder, name) or "")]
        if open_files:
            failures.append(Failure("clarify", f"specs/{folder}/ still has an open clarification in {', '.join(open_files)}. Run /speckit-clarify. {GUIDE}, \"Full path\"."))
    return failures


def check_short(pr: PullRequest) -> list[Failure]:
    if BACKLOG_ID.search(pr.body):
        return []
    return [Failure("backlog", f"A short-path pull request names the backlog item it closes (FEAT-, BUG-, IMP- or ADJ-). Add it with /backlog first if it is not there. {GUIDE}, \"Short path\".")]


def check_release(pr: PullRequest) -> list[Failure]:
    if pr.base == "main" and pr.head == "dev":
        return []
    return [Failure("release", f"The release path only takes dev into main; this pull request goes from {pr.head} into {pr.base}. {GUIDE}, \"Paths\".")]


def check_architecture_record(pr: PullRequest) -> list[Failure]:
    added = [c.path for c in pr.changes if c.status.startswith("A") and c.path.startswith("src/")]
    if not added:
        return []
    if any(c.kept and c.path.startswith(ARCHITECTURE_RECORDS) for c in pr.changes):
        return []
    return [Failure("adr", f"New files in src/ ({', '.join(added)}) need a decision: an ADR in docs/adr/ or an update of docs/architecture/compiler.md, and their phase in tests/architecture.rs. {GUIDE}, \"Architecture\".")]


def check_agreement(pr: PullRequest) -> list[Failure]:
    if pr.author_association not in FIRST_TIME_ASSOCIATIONS or AGREEMENT in pr.body:
        return []
    return [Failure("agreement", f"A first contribution includes this sentence in the description: \"{AGREEMENT}\" {GUIDE}, \"Contributor License Agreement\".")]


PATH_CHECKS = {"full": check_full, "short": check_short, "release": check_release}


def check(pr: PullRequest) -> list[Failure]:
    path = declared_path(pr.body)
    failures = []
    if path is None:
        failures.append(Failure("path", f"Declare the path of the change in the description: \"Path: full\", \"Path: short\" or \"Path: release\" (the pull request template has it). {GUIDE}, \"Paths\"."))
    else:
        failures += PATH_CHECKS[path](pr)
    if path != "release":
        failures += check_architecture_record(pr)
    failures += check_agreement(pr)
    return failures


def git_changes(base: str, head: str) -> list[Change]:
    output = subprocess.run(
        ["git", "diff", "--name-status", "-M", f"{base}...{head}"],
        check=True, capture_output=True, text=True,
    ).stdout
    changes = []
    for line in output.splitlines():
        fields = line.split("\t")
        changes.append(Change(fields[0], fields[-1]))
    return changes


def working_tree_reader(root: Path) -> Callable[[str, str], Optional[str]]:
    def read(folder: str, name: str) -> Optional[str]:
        path = root / "specs" / folder / name
        return path.read_text(encoding="utf-8") if path.is_file() else None

    return read


def from_event(event_path: str) -> PullRequest:
    event = json.loads(Path(event_path).read_text(encoding="utf-8"))
    pr = event["pull_request"]
    return PullRequest(
        body=pr.get("body") or "",
        changes=git_changes(pr["base"]["sha"], pr["head"]["sha"]),
        author_association=pr.get("author_association", "NONE"),
        base=pr["base"]["ref"],
        head=pr["head"]["ref"],
        read_spec_file=working_tree_reader(Path.cwd()),
    )


def from_arguments(args: argparse.Namespace) -> PullRequest:
    return PullRequest(
        body=Path(args.body_file).read_text(encoding="utf-8"),
        changes=git_changes(args.base, args.head),
        author_association=args.association,
        base=args.base_branch,
        head=args.head_branch,
        read_spec_file=working_tree_reader(Path.cwd()),
    )


def report(failures: list[Failure]) -> None:
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    in_actions = os.environ.get("GITHUB_ACTIONS") == "true"
    lines = []
    for failure in failures:
        print(f"::error title=Conformance ({failure.rule})::{failure.message}" if in_actions else f"[{failure.rule}] {failure.message}")
        lines.append(f"- **{failure.rule}**: {failure.message}")
    if not failures:
        print("Conformance check passed.")
        lines.append("Conformance check passed.")
    if summary:
        with open(summary, "a", encoding="utf-8") as out:
            out.write("## Conformance\n\n" + "\n".join(lines) + "\n")


def main(argv: Optional[list[str]] = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--event", help="GitHub pull_request event file")
    parser.add_argument("--body-file", help="Pull request description, for a local run")
    parser.add_argument("--base", default="origin/dev", help="Base commit for a local run")
    parser.add_argument("--head", default="HEAD", help="Head commit for a local run")
    parser.add_argument("--base-branch", default="dev")
    parser.add_argument("--head-branch", default="local")
    parser.add_argument("--association", default="CONTRIBUTOR")
    args = parser.parse_args(argv)
    if not args.event and not args.body_file:
        parser.error("give --event or --body-file")
    pr = from_event(args.event) if args.event else from_arguments(args)
    failures = check(pr)
    report(failures)
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
