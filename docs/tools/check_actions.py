"""The workflows that build and publish a release run only actions named by a
full commit, with the version in a comment: a tag or a branch can move to
other code (docs/architecture/distribution.md).

It starts at release.yml and tag-on-merge.yml and follows the workflows they
call, so one that joins the release is held to the same.

    python docs/tools/check_actions.py
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FIRST = ["release.yml", "tag-on-merge.yml"]
USES = re.compile(r"""^\s*(?:-\s+)?["']?uses["']?\s*:\s*["']?([^\s"'#]+)["']?\s*(#.*)?$""")
LOCAL = "./.github/workflows/"
PINNED = re.compile(r"[\w.-]+/[\w./-]+@[0-9a-f]{40}")


def check(folder, first=FIRST):
    """The workflows of the release, and what is wrong in them."""
    seen, wrong = list(first), []
    for name in seen:
        text = (Path(folder) / name).read_text(encoding="utf-8")
        for number, line in enumerate(text.splitlines(), 1):
            if line.lstrip().startswith("#") or not re.search(r"\buses\b[\"']?\s*:", line):
                continue
            m = USES.match(line)
            used = m[1] if m else line.strip()
            if used.startswith(LOCAL):
                called = used[len(LOCAL):]
                if called not in seen:
                    seen.append(called)
            elif not PINNED.fullmatch(used):
                wrong.append(f"{name}:{number}: `{used}` is not named by a full commit")
            elif not (m[2] or "").strip("# "):
                wrong.append(f"{name}:{number}: `{used}` needs its version in a comment")
    return seen, wrong


def main():
    seen, wrong = check(ROOT / ".github" / "workflows")
    print("\n".join(wrong) or f"the actions of {len(seen)} workflows are named by commit")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
