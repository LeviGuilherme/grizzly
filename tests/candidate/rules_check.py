"""Checks the rules of `dev` and `main` on GitHub (MT-GOV-001).

    python tests/candidate/rules_check.py [--repo owner/name]

Reads the repository's rulesets through GitHub's API (`gh api`) and checks
that each ruleset of .github/rulesets/ is imported, active, and holds the same
conditions, bypass list and rules as its file: changes only through a pull
request with a code owner's approval, the required checks with `conformance`
among them, no force push and no deletion. Also checks that CODEOWNERS gives
every path to an owner. Exits 1 with what differed.
"""

import argparse
import glob
import json
import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
RULESETS = os.path.join(ROOT, ".github", "rulesets")
CODEOWNERS = os.path.join(ROOT, ".github", "CODEOWNERS")
COMPARED = ("target", "enforcement", "conditions", "bypass_actors")


def gh_api(path):
    proc = subprocess.run(["gh", "api", path], stdout=subprocess.PIPE, stderr=subprocess.PIPE, encoding="utf-8")
    if proc.returncode != 0:
        raise RuntimeError(f"gh api {path}: {proc.stderr.strip()}")
    return json.loads(proc.stdout)


def rules_problems(name, expected, live):
    """Each rule of the file is live with the same parameters; GitHub adds
    parameters with their default values, which the file leaves out."""
    problems = []
    live_by_type = {r["type"]: r.get("parameters", {}) for r in live}
    for rule in expected:
        if rule["type"] not in live_by_type:
            problems.append(f"`{name}`: no `{rule['type']}` rule")
            continue
        params = live_by_type[rule["type"]]
        for key, value in rule.get("parameters", {}).items():
            if json.dumps(params.get(key), sort_keys=True) != json.dumps(value, sort_keys=True):
                problems.append(f"`{name}`: `{rule['type']}` has {key} = {json.dumps(params.get(key))}, expected {json.dumps(value)}")
    extra = set(live_by_type) - {r["type"] for r in expected}
    problems += [f"`{name}`: a `{t}` rule that is not in the file" for t in sorted(extra)]
    return problems


def compare(expected, live):
    """The differences between a ruleset file and the live ruleset."""
    problems = []
    for key in COMPARED:
        if key == "bypass_actors" and key not in live:
            # Only an administrator's token sees the bypass list.
            print(f"`{expected['name']}`: the bypass list is not visible to this token; not compared")
            continue
        if json.dumps(expected.get(key), sort_keys=True) != json.dumps(live.get(key), sort_keys=True):
            problems.append(f"`{expected['name']}`: {key} is {json.dumps(live.get(key))}, expected {json.dumps(expected.get(key))}")
    return problems + rules_problems(expected["name"], expected.get("rules", []), live.get("rules", []))


def required_rules_present(files):
    """The rules the manual test asked for, in the files themselves."""
    types = {r["type"] for f in files for r in f.get("rules", [])}
    problems = [f"no `{t}` rule in .github/rulesets" for t in ("pull_request", "non_fast_forward", "deletion", "required_status_checks") if t not in types]
    for f in files:
        for r in f.get("rules", []):
            params = r.get("parameters", {})
            if r["type"] == "pull_request" and not params.get("require_code_owner_review"):
                problems.append("the pull request rule does not require a code owner's review")
            if r["type"] == "required_status_checks":
                contexts = {c["context"] for c in params.get("required_status_checks", [])}
                if "conformance" not in contexts:
                    problems.append("the `conformance` check is not required")
        refs = f.get("conditions", {}).get("ref_name", {}).get("include", [])
        for branch in ("refs/heads/main", "refs/heads/dev"):
            if branch not in refs:
                problems.append(f"`{f['name']}` does not cover {branch}")
    return problems


def codeowners_problems():
    with open(CODEOWNERS, encoding="utf-8") as f:
        lines = [line.split() for line in f if line.strip() and not line.startswith("#")]
    if not any(parts[0] == "*" and len(parts) > 1 for parts in lines):
        return ["CODEOWNERS gives no owner to every path (`*`)"]
    return []


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--repo", default=os.environ.get("GITHUB_REPOSITORY", "LeviGuilherme/grizzly"))
    args = parser.parse_args(argv)
    files = []
    for path in sorted(glob.glob(os.path.join(RULESETS, "*.json"))):
        with open(path, encoding="utf-8") as f:
            files.append(json.load(f))
    problems = required_rules_present(files) + codeowners_problems()
    live = {r["name"]: r for r in gh_api(f"repos/{args.repo}/rulesets")}
    for expected in files:
        summary = live.get(expected["name"])
        if summary is None:
            problems.append(f"`{expected['name']}` is not imported in the repository")
            continue
        detail = gh_api(f"repos/{args.repo}/rulesets/{summary['id']}")
        problems += compare(expected, detail)
        print(f"`{expected['name']}`: {detail['enforcement']}, {len(detail.get('rules', []))} rules")
    for p in problems:
        print(f"FAIL: {p}")
    if not problems:
        print("ok")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
