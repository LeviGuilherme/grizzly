"""Unit tests of the candidate workflow's scripts: the rows of a check, the
report, and the comparison of the rules."""

import json
import os
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import check  # noqa: E402
import report  # noqa: E402
import rules_check  # noqa: E402


class CheckTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.rows = os.path.join(self.dir.name, "rows.jsonl")
        self.env = mock.patch.dict(os.environ, {"CANDIDATE_ROWS": self.rows})
        self.env.start()

    def tearDown(self):
        self.env.stop()
        self.dir.cleanup()

    def test_a_passing_command_is_one_pass_row_per_id(self):
        check.run("MT-A, MT-B", "linux", [sys.executable, "-c", "print('hello')"])
        rows = check.read_rows(self.rows)
        self.assertEqual([r["id"] for r in rows], ["MT-A", "MT-B"])
        self.assertTrue(all(r["result"] == "pass" for r in rows))
        self.assertIn("hello", rows[0]["evidence"])
        self.assertEqual(check.finish(), 0)

    def test_a_failing_command_fails_the_job_at_finish(self):
        check.run("MT-A", "macos", [sys.executable, "-c", "import sys; sys.exit(3)"])
        rows = check.read_rows(self.rows)
        self.assertEqual(rows[0]["result"], "fail")
        self.assertIn("exit code 3", rows[0]["evidence"])
        self.assertEqual(check.finish(), 1)

    def test_a_missing_program_is_a_fail(self):
        check.run("MT-A", "linux", ["grizzly-candidate-no-such-program"])
        self.assertEqual(check.read_rows(self.rows)[0]["result"], "fail")

    def test_the_evidence_keeps_the_last_lines(self):
        text = "\n".join(str(i) for i in range(100))
        kept = check.tail(text).splitlines()
        self.assertEqual(len(kept), check.EVIDENCE_LINES)
        self.assertEqual(kept[-1], "99")

    def test_record_reads_a_log(self):
        log = os.path.join(self.dir.name, "out.txt")
        with open(log, "w", encoding="utf-8") as f:
            f.write("installed\n")
        self.assertEqual(check.main(["record", "--id", "MT-C", "--system", "windows", "--code", "0", "--log", log]), 0)
        row = check.read_rows(self.rows)[0]
        self.assertEqual((row["id"], row["result"]), ("MT-C", "pass"))


class ReportTest(unittest.TestCase):
    def write_rows(self, folder, rows):
        os.makedirs(os.path.join(folder, "rows-a"), exist_ok=True)
        with open(os.path.join(folder, "rows-a", "a.jsonl"), "w", encoding="utf-8") as f:
            for r in rows:
                f.write(json.dumps(r) + "\n")

    def test_a_check_no_job_recorded_is_a_fail(self):
        rows = report.add_missing([], {"MT-X": ("linux", "macos")})
        self.assertEqual({(r["id"], r["system"], r["result"]) for r in rows}, {("MT-X", "linux", "fail"), ("MT-X", "macos", "fail")})

    def test_the_report_lists_every_row_and_fails_on_a_fail(self):
        with tempfile.TemporaryDirectory() as d:
            self.write_rows(d, [
                {"id": "MT-X", "system": "linux", "result": "pass", "evidence": "$ ok"},
                {"id": "MT-Y", "system": "linux", "result": "fail", "evidence": "$ no"},
            ])
            out = os.path.join(d, "out")
            rows = report.build(d, "v9.9.9-rc.1", out, {"MT-X": ("linux",), "MT-Y": ("linux",)})
            self.assertEqual(len(rows), 2)
            with open(os.path.join(out, "candidate-report.md"), encoding="utf-8") as f:
                text = f.read()
            self.assertIn("| MT-X | linux | Pass |", text)
            self.assertIn("| MT-Y | linux | Fail |", text)
            self.assertIn("1 of 2 checks passed", text)
            with open(os.path.join(out, "candidate-report.json"), encoding="utf-8") as f:
                self.assertEqual(json.load(f)["subject"], "v9.9.9-rc.1")

    def test_every_expected_system_is_known(self):
        for systems in report.EXPECTED.values():
            for s in systems:
                self.assertIn(s, report.ALL)


class RulesTest(unittest.TestCase):
    FILE = {
        "name": "R",
        "target": "branch",
        "enforcement": "active",
        "conditions": {"ref_name": {"include": ["refs/heads/main", "refs/heads/dev"], "exclude": []}},
        "bypass_actors": [],
        "rules": [{"type": "pull_request", "parameters": {"require_code_owner_review": True}}],
    }

    def test_defaults_github_adds_are_not_a_difference(self):
        live = json.loads(json.dumps(self.FILE))
        live["rules"][0]["parameters"]["allowed_merge_methods"] = ["merge"]
        self.assertEqual(rules_check.compare(self.FILE, live), [])

    def test_a_changed_parameter_is_a_difference(self):
        live = json.loads(json.dumps(self.FILE))
        live["rules"][0]["parameters"]["require_code_owner_review"] = False
        self.assertEqual(len(rules_check.compare(self.FILE, live)), 1)

    def test_a_disabled_ruleset_is_a_difference(self):
        live = dict(self.FILE, enforcement="disabled")
        self.assertTrue(rules_check.compare(self.FILE, live))

    def test_a_hidden_bypass_list_is_not_compared(self):
        live = {k: v for k, v in self.FILE.items() if k != "bypass_actors"}
        self.assertEqual(rules_check.compare(self.FILE, live), [])


if __name__ == "__main__":
    unittest.main()
