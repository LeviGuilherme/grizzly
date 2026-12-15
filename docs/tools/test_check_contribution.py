"""Tests of the conformance check of pull requests (check_contribution.py)."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from check_contribution import AGREEMENT, Change, PullRequest, check  # noqa: E402

SPEC_FILES = {"spec.md": "# Spec\n", "plan.md": "# Plan\n", "tasks.md": "# Tasks\n"}


def spec_reader(files=None):
    files = SPEC_FILES if files is None else files

    def read(folder, name):
        return files.get(name)

    return read


def pull_request(body, changes, association="OWNER", base="dev", head="feat/001-x", read=None):
    return PullRequest(
        body=body,
        changes=[Change(status, path) for status, path in changes],
        author_association=association,
        base=base,
        head=head,
        read_spec_file=read or spec_reader(),
    )


def rules(pr):
    return [failure.rule for failure in check(pr)]


FULL_FEATURE = [
    ("M", "src/check.rs"),
    ("A", "specs/007-x/spec.md"),
    ("A", "docs/plans/x.md"),
]


class PathTests(unittest.TestCase):
    def test_missing_path_fails(self):
        self.assertEqual(rules(pull_request("No path here", FULL_FEATURE)), ["path"])

    def test_path_inside_a_comment_does_not_count(self):
        body = "<!-- Path: full -->"
        self.assertEqual(rules(pull_request(body, FULL_FEATURE)), ["path"])

    def test_path_is_case_insensitive(self):
        self.assertEqual(rules(pull_request("path: FULL", FULL_FEATURE)), [])


class FullPathTests(unittest.TestCase):
    def test_feature_with_spec_and_plan_passes(self):
        self.assertEqual(rules(pull_request("Path: full", FULL_FEATURE)), [])

    def test_code_without_spec_fails(self):
        changes = [("M", "src/check.rs"), ("A", "docs/plans/x.md")]
        self.assertEqual(rules(pull_request("Path: full", changes)), ["spec"])

    def test_code_without_plan_fails(self):
        changes = [("M", "installer/grizzly.iss"), ("A", "specs/007-x/spec.md")]
        self.assertEqual(rules(pull_request("Path: full", changes)), ["plan"])

    def test_spec_folder_missing_a_file_fails(self):
        read = spec_reader({"spec.md": "# Spec\n", "plan.md": "# Plan\n"})
        self.assertEqual(rules(pull_request("Path: full", FULL_FEATURE, read=read)), ["spec"])

    def test_open_clarification_fails(self):
        marker = "[NEEDS " + "CLARIFICATION: which one?]"
        read = spec_reader({**SPEC_FILES, "spec.md": "# Spec\n" + marker})
        self.assertEqual(rules(pull_request("Path: full", FULL_FEATURE, read=read)), ["clarify"])

    def test_no_code_needs_spec_or_plan(self):
        self.assertEqual(rules(pull_request("Path: full", [("M", ".github/workflows/ci.yml")])), ["spec"])
        self.assertEqual(rules(pull_request("Path: full", [("M", ".github/workflows/ci.yml"), ("A", "docs/plans/x.md")])), [])

    def test_deleted_spec_files_do_not_count(self):
        changes = [("M", "src/check.rs"), ("D", "specs/001-old/spec.md"), ("A", "docs/plans/x.md")]
        self.assertEqual(rules(pull_request("Path: full", changes)), ["spec"])


class ShortPathTests(unittest.TestCase):
    def test_backlog_item_passes(self):
        self.assertEqual(rules(pull_request("Path: short\nFixes BUG-004", [("M", "src/lexer.rs")])), [])

    def test_without_backlog_item_fails(self):
        self.assertEqual(rules(pull_request("Path: short", [("M", "src/lexer.rs")])), ["backlog"])

    def test_documentation_only_passes(self):
        self.assertEqual(rules(pull_request("Path: short\nADJ-002", [("M", "README.md")])), [])


class ReleasePathTests(unittest.TestCase):
    def test_dev_into_main_passes(self):
        pr = pull_request("Path: release", [("M", "src/check.rs")], base="main", head="dev")
        self.assertEqual(rules(pr), [])

    def test_other_branches_fail(self):
        pr = pull_request("Path: release", [("M", "src/check.rs")], base="dev", head="feat/001-x")
        self.assertEqual(rules(pr), ["release"])


class ArchitectureRecordTests(unittest.TestCase):
    def test_new_module_without_decision_fails(self):
        changes = FULL_FEATURE + [("A", "src/infer.rs")]
        self.assertEqual(rules(pull_request("Path: full", changes)), ["adr"])

    def test_new_module_with_adr_passes(self):
        changes = FULL_FEATURE + [("A", "src/infer.rs"), ("A", "docs/adr/0014-infer.md")]
        self.assertEqual(rules(pull_request("Path: full", changes)), [])

    def test_new_module_with_compiler_page_passes(self):
        changes = FULL_FEATURE + [("A", "src/infer.rs"), ("M", "docs/architecture/compiler.md")]
        self.assertEqual(rules(pull_request("Path: full", changes)), [])

    def test_release_is_exempt(self):
        pr = pull_request("Path: release", [("A", "src/infer.rs")], base="main", head="dev")
        self.assertEqual(rules(pr), [])


class AgreementTests(unittest.TestCase):
    def test_first_time_contributor_without_sentence_fails(self):
        for association in ("FIRST_TIME_CONTRIBUTOR", "FIRST_TIMER", "NONE"):
            pr = pull_request("Path: full", FULL_FEATURE, association=association)
            self.assertEqual(rules(pr), ["agreement"], association)

    def test_first_time_contributor_with_sentence_passes(self):
        pr = pull_request("Path: full\n\n" + AGREEMENT, FULL_FEATURE, association="FIRST_TIME_CONTRIBUTOR")
        self.assertEqual(rules(pr), [])

    def test_known_contributor_needs_no_sentence(self):
        pr = pull_request("Path: full", FULL_FEATURE, association="CONTRIBUTOR")
        self.assertEqual(rules(pr), [])


class MessageTests(unittest.TestCase):
    def test_every_failure_says_how_to_fix_it(self):
        pr = pull_request("", [("A", "src/infer.rs")], association="NONE")
        for failure in check(pr):
            self.assertTrue(failure.message, failure.rule)
            self.assertIn("CONTRIBUTING.md", failure.message, failure.rule)


if __name__ == "__main__":
    unittest.main()
