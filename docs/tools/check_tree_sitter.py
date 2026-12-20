"""Parses every Grizzly code block of the book with the Tree-sitter grammar.

Usage: python docs/tools/check_tree_sitter.py [-v]
Needs the `tree-sitter` command (npm install -g tree-sitter-cli) and the
parser generated in editors/tree-sitter. A block that the book marks as not
compiling may fail; any other block fails the check when its tree holds an
ERROR or MISSING node.
"""
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
GRAMMAR = ROOT / "editors" / "tree-sitter"
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

from check_grammar import blocks  # noqa: E402

PROBLEM = re.compile(r"\((ERROR|MISSING)[^)]*\[(\d+), (\d+)\]")


def main():
    verbose = "-v" in sys.argv
    tool = os.environ.get("TREE_SITTER") or shutil.which("tree-sitter")
    if not tool:
        print("tree-sitter is not on the PATH (npm install -g tree-sitter-cli)")
        return 1
    found = list(blocks())
    failed = 0
    with tempfile.TemporaryDirectory() as work:
        paths = []
        for number, (_, _, code, _) in enumerate(found):
            path = pathlib.Path(work) / f"block{number}.grz"
            path.write_text(code, encoding="utf-8")
            paths.append(str(path))
        result = subprocess.run(
            [tool, "parse", "--quiet", "--grammar-path", str(GRAMMAR), *paths],
            capture_output=True, text=True, cwd=GRAMMAR)
        if result.returncode != 0 and not result.stdout:
            print(result.stderr)
            return 1
        for row in result.stdout.splitlines():
            name = re.search(r"block(\d+)\.grz", row)
            problem = PROBLEM.search(row)
            if not name or not problem:
                continue
            page, line, code, may_fail = found[int(name.group(1))]
            if may_fail:
                continue
            failed += 1
            at = int(problem.group(2))
            lines = code.split("\n")
            where = lines[at].strip() if at < len(lines) else "end of block"
            print(f"FAIL {page}:{line + at}: {where[:100]}")
            if verbose:
                print(code)
    total = len(found)
    print(f"{total} blocks, {failed} do not parse")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
