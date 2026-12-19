"""Runs one check of a candidate and records its row for the report.

    python tests/candidate/check.py run --id MT-REL-001 --system linux -- <command...>
    python tests/candidate/check.py record --id MT-INST-007 --system windows --code 0 --log out.txt
    python tests/candidate/check.py finish

`run` runs the command, prints its output, and appends a row
{id, system, result, evidence} to the rows file ($CANDIDATE_ROWS, default
candidate-rows.jsonl); the evidence is the command and the last lines of its
output. It exits 0 either way, so the job goes on with its other checks.
`--id` may name several tests, separated by commas, that the same command
decides. `record` writes the rows of a command that ran in another shell,
from its exit code and the file of its output.
`finish` exits 1 when any row of the file failed, so the job shows it.
"""

import argparse
import json
import os
import subprocess
import sys

EVIDENCE_LINES = 40


def rows_file():
    return os.environ.get("CANDIDATE_ROWS", "candidate-rows.jsonl")


def tail(text, lines=EVIDENCE_LINES):
    kept = text.rstrip("\n").splitlines()[-lines:]
    return "\n".join(kept)


def record(row, path=None):
    with open(path or rows_file(), "a", encoding="utf-8") as f:
        f.write(json.dumps(row, ensure_ascii=False) + "\n")


def rows_for(check_ids, system, shown, output, code):
    result = "pass" if code == 0 else "fail"
    evidence = f"$ {shown}\n{tail(output)}"
    if code != 0:
        evidence += f"\n(exit code {code})"
    rows = []
    for check_id in [i.strip() for i in check_ids.split(",") if i.strip()]:
        row = {"id": check_id, "system": system, "result": result, "evidence": evidence}
        record(row)
        print(f"== {check_id} ({system}): {result.upper()}", flush=True)
        rows.append(row)
    return rows


def run(check_ids, system, command, shell=False):
    shown = command if isinstance(command, str) else " ".join(command)
    print(f"== {check_ids} ({system}): {shown}", flush=True)
    try:
        proc = subprocess.run(
            command,
            shell=shell,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            encoding="utf-8",
            errors="replace",
        )
        output, code = proc.stdout, proc.returncode
    except OSError as e:
        output, code = f"could not run the command: {e}", 127
    print(output, flush=True)
    return rows_for(check_ids, system, shown, output, code)


def read_rows(path):
    if not os.path.exists(path):
        return []
    with open(path, encoding="utf-8") as f:
        return [json.loads(line) for line in f if line.strip()]


def finish(path=None):
    failed = [r for r in read_rows(path or rows_file()) if r["result"] != "pass"]
    for r in failed:
        print(f"FAILED: {r['id']} ({r['system']})")
    return 1 if failed else 0


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="action", required=True)
    r = sub.add_parser("run")
    r.add_argument("--id", required=True)
    r.add_argument("--system", required=True)
    r.add_argument("--shell", action="store_true", help="run the command through the shell")
    r.add_argument("command", nargs=argparse.REMAINDER)
    rec = sub.add_parser("record")
    rec.add_argument("--id", required=True)
    rec.add_argument("--system", required=True)
    rec.add_argument("--code", type=int, required=True)
    rec.add_argument("--log", required=True)
    rec.add_argument("--command", default="", help="the command as shown in the evidence")
    sub.add_parser("finish")
    args = parser.parse_args(argv)
    if args.action == "finish":
        return finish()
    if args.action == "record":
        try:
            with open(args.log, encoding="utf-8", errors="replace") as f:
                output = f.read()
        except OSError as e:
            output = f"no output: {e}"
        rows_for(args.id, args.system, args.command or args.log, output, args.code)
        return 0
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if not command:
        parser.error("run needs a command after --")
    if args.shell:
        command = " ".join(command)
    run(args.id, args.system, command, shell=args.shell)
    return 0


if __name__ == "__main__":
    sys.exit(main())
