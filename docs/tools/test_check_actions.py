"""Tests of the check of the actions of the release (check_actions.py)."""

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from check_actions import check  # noqa: E402

COMMIT = "0123456789abcdef0123456789abcdef01234567"


class Actions(unittest.TestCase):
    def wrong(self, line, called="steps: []\n"):
        with tempfile.TemporaryDirectory() as folder:
            Path(folder, "first.yml").write_text(f"jobs:\n  a:\n    {line}\n", encoding="utf-8")
            Path(folder, "called.yml").write_text(called, encoding="utf-8")
            return check(folder, ["first.yml"])[1]

    def test_a_full_commit_with_its_version_passes(self):
        self.assertEqual(self.wrong(f"- uses: actions/checkout@{COMMIT} # v4.4.0"), [])

    def test_what_can_move_is_refused(self):
        for used in ["actions/checkout@v4", "a/b@main", f"a/b@{COMMIT[:12]}", "a/b", "./action", "docker://x:1"]:
            for line in [f"- uses: {used} # v4", f"uses: '{used}'", f"- {{ uses: {used} }}"]:
                self.assertEqual(len(self.wrong(line)), 1, line)

    def test_the_version_is_written(self):
        self.assertEqual(len(self.wrong(f"- uses: a/b@{COMMIT}")), 1)

    def test_a_called_workflow_is_followed(self):
        wrong = self.wrong("uses: ./.github/workflows/called.yml", "- uses: a/b@v1\n")
        self.assertEqual(len(wrong), 1)
        self.assertTrue(wrong[0].startswith("called.yml:1:"))

    def test_a_comment_is_no_action(self):
        self.assertEqual(self.wrong("# uses: a/b@v1"), [])


if __name__ == "__main__":
    unittest.main()
