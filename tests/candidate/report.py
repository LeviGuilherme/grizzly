"""Merges the rows of every job of candidate.yml into one report.

    python tests/candidate/report.py <rows folder> --subject <tag or commit> --out <folder>

Reads every *.jsonl file below the rows folder, adds a Fail row for each
expected check that no job recorded (a job that did not run or died early),
writes candidate-report.md and candidate-report.json to the out folder,
appends the Markdown to $GITHUB_STEP_SUMMARY when it is set, and exits 1
when any row failed.
"""

import argparse
import glob
import json
import os
import sys

LINUX, MACOS, WINDOWS = "linux", "macos", "windows"
ALL = (LINUX, MACOS, WINDOWS)

# Every check the workflow runs, with the systems it runs on; the ids are the
# tests that left tests/MANUAL_TESTS.md, or a check of the release itself.
EXPECTED = {
    "assets": (LINUX,),
    "MT-INST-001": (WINDOWS,),
    "MT-INST-002": (WINDOWS,),
    "MT-INST-004": (WINDOWS,),
    "MT-INST-005": (WINDOWS,),
    "wizard-screenshots": (WINDOWS,),
    "MT-INST-003": (MACOS,),
    "MT-INST-006": (MACOS,),
    "MT-INST-007 Git Bash": (WINDOWS,),
    "MT-INST-007 MSYS2": (WINDOWS,),
    "MT-INST-008": (LINUX,),
    "MT-REL-001": ALL,
    "MT-RUN suite": ALL,
    "MT-RUN-002": ALL,
    "MT-RUN-009": ALL,
    "MT-RUN-010": ALL,
    "MT-RUN-011": ALL,
    "MT-RUN-012": ALL,
    "MT-RUN-013": ALL,
    "MT-RUN-014": ALL,
    "MT-RUN-015": ALL,
    "MT-RUN-016": (WINDOWS,),
    "MT-RUN-017": ALL,
    "MT-RUN-018": ALL,
    "MT-DBG-001": ALL,
    "MT-EDIT-001": (LINUX,),
    "MT-GOV-001": (LINUX,),
}

RESULT_TEXT = {"pass": "Pass", "fail": "Fail"}


REPORT_BEGIN = "=== candidate-report.json begin ==="
REPORT_END = "=== candidate-report.json end ==="


def read_rows(folder):
    rows = []
    for path in sorted(glob.glob(os.path.join(folder, "**", "*.jsonl"), recursive=True)):
        with open(path, encoding="utf-8") as f:
            rows.extend(json.loads(line) for line in f if line.strip())
    return rows


def add_missing(rows, expected=None):
    expected = EXPECTED if expected is None else expected
    seen = {(r["id"], r["system"]) for r in rows}
    missing = []
    for check_id, systems in expected.items():
        for system in systems:
            if (check_id, system) not in seen:
                missing.append(
                    {
                        "id": check_id,
                        "system": system,
                        "result": "fail",
                        "evidence": "no job recorded this check: its job did not run or stopped before it",
                    }
                )
    return rows + missing


def order(rows):
    ids = list(EXPECTED)

    def key(r):
        rank = ids.index(r["id"]) if r["id"] in ids else len(ids)
        return (rank, r["id"], ALL.index(r["system"]) if r["system"] in ALL else 9)

    return sorted(rows, key=key)


def markdown(rows, subject):
    failed = [r for r in rows if r["result"] != "pass"]
    lines = [
        f"# Candidate tests: {subject}",
        "",
        f"{len(rows) - len(failed)} of {len(rows)} checks passed."
        + (f" Failed: {', '.join(sorted({r['id'] + ' (' + r['system'] + ')' for r in failed}))}." if failed else ""),
        "",
        "| Test | System | Result |",
        "| --- | --- | --- |",
    ]
    for r in rows:
        lines.append(f"| {r['id']} | {r['system']} | {RESULT_TEXT.get(r['result'], r['result'])} |")
    lines += ["", "## Evidence", ""]
    for r in rows:
        lines += [f"### {r['id']} ({r['system']}): {RESULT_TEXT.get(r['result'], r['result'])}", "", "```text", r["evidence"].replace("```", "'''"), "```", ""]
    return "\n".join(lines)


def build(folder, subject, out, expected=None):
    rows = order(add_missing(read_rows(folder), expected))
    os.makedirs(out, exist_ok=True)
    text = markdown(rows, subject)
    with open(os.path.join(out, "candidate-report.md"), "w", encoding="utf-8") as f:
        f.write(text)
    with open(os.path.join(out, "candidate-report.json"), "w", encoding="utf-8") as f:
        json.dump({"subject": subject, "rows": rows}, f, ensure_ascii=False, indent=2)
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as f:
            f.write(text.split("\n## Evidence")[0] + "\n")
    return rows


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("rows")
    parser.add_argument("--subject", required=True)
    parser.add_argument("--out", required=True)
    args = parser.parse_args(argv)
    rows = build(args.rows, args.subject, args.out)
    # The report in the job's log too, between markers: the integration
    # round reads it there where the artifacts cannot be downloaded.
    print(REPORT_BEGIN)
    print(json.dumps({"subject": args.subject, "rows": rows}, ensure_ascii=False))
    print(REPORT_END)
    failed = [r for r in rows if r["result"] != "pass"]
    print(f"{len(rows) - len(failed)} of {len(rows)} checks passed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
