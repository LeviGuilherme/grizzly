"""Unit tests of the integration round's report (round.py)."""

import importlib.util
import os
import tempfile
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("round_", os.path.join(HERE, "round.py"))
round_ = importlib.util.module_from_spec(spec)
spec.loader.exec_module(round_)


def result(rows, **extra):
    r = {"version": "v9.9.9", "commit": "abc", "date": "2026-01-01", "chapters": [1, 2], "skipped": [], "fixed": [], "rows": rows}
    r.update(extra)
    return r


class Report(unittest.TestCase):
    def test_rounds_are_numbered_from_the_next_free_one(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertEqual(round_.next_round("v9.9.9", d), 1)
            first = round_.save(result([]), d)
            self.assertTrue(first.endswith("v9.9.9-round-1"))
            second = round_.save(result([]), d)
            self.assertTrue(second.endswith("v9.9.9-round-2"))
            self.assertEqual(round_.next_round("v9.9.8", d), 1)

    def test_a_clean_round_says_so_and_lists_what_is_not_covered(self):
        md = round_.markdown(result([round_.row("program", "a check", True, "ok")], round=1))
        self.assertIn("No defect found", md)
        self.assertIn("## Not covered yet", md)
        self.assertNotIn("## Defects", md)
        for what, _ in round_.NOT_COVERED:
            self.assertIn(what, md)

    def test_a_defect_is_counted_and_shown_with_its_evidence(self):
        rows = [round_.row("tools", "the debugger", False, "$ gdb\nno symbol")]
        md = round_.markdown(result(rows, round=2, fixed=["BUG-001"], skipped=["installation"]))
        self.assertIn("1 defect(s) found", md)
        self.assertIn("## Defects", md)
        self.assertIn("no symbol", md)
        self.assertIn("BUG-001", md)
        self.assertIn("`--skip`): installation", md)

    def test_evidence_keeps_the_last_lines(self):
        text = "\n".join(str(n) for n in range(100))
        kept = round_.row("program", "x", True, text)["evidence"].splitlines()
        self.assertEqual(len(kept), round_.EVIDENCE_LINES)
        self.assertEqual(kept[-1], "99")

    def test_answers_leave_out_the_command_and_the_warnings(self):
        out = "$ grizzly run\nwarning: CC is set; only the C compiler of the installation is supported\nparafuso x120 a 25\n3 linhas\n"
        self.assertEqual(round_.answers(out), ["parafuso x120 a 25", "3 linhas", ""])

    def test_the_trap_marker_is_in_the_program(self):
        line = round_.marked_line(round_.MAIN, round_.TRAP_MARKER)
        self.assertIsNotNone(line)

    def test_the_report_is_read_from_the_log_of_the_report_job(self):
        log = (
            "2026-01-01T00:00:00.0000000Z 3 of 3 checks passed\n"
            "2026-01-01T00:00:00.0000000Z === candidate-report.json begin ===\n"
            '2026-01-01T00:00:00.0000000Z {"subject": "v1", "rows": [{"id": "a", "system": "linux", "result": "pass", "evidence": "ok"}]}\n'
            "2026-01-01T00:00:00.0000000Z === candidate-report.json end ===\n"
        ).encode()
        report = round_.report_from_log(log)
        self.assertEqual(report["rows"][0]["id"], "a")
        self.assertIsNone(round_.report_from_log(b"nothing here\n"))

    def test_a_saved_round_cannot_skip_a_front(self):
        with self.assertRaises(SystemExit):
            round_.main(["--save", "v9.9.9", "--skip", "tools"])

    def test_the_fuzzing_front_writes_its_budget_and_seed_and_each_finding(self):
        import sys
        import types

        fake = types.ModuleType("fuzz")
        fake.fuzz = lambda seconds, seed, grizzly: {
            "seconds": seconds, "elapsed": seconds, "seed": seed, "generated": 10, "mutated": 4, "accepted": 6, "refused": 8,
            "findings": [{"oracle": "c", "origin": "generated", "seed": 77, "program": "void main() {}", "detail": "x.c: error: [-Werror,-Wself-assign]"}],
        }
        fake.kind_of = lambda oracle, detail: "[-Werror,-Wself-assign]"
        mixed = types.ModuleType("owners")
        mixed.fuzz = lambda seconds, seed, grizzly: {
            "seconds": seconds, "elapsed": seconds, "seed": seed, "programs": 3, "lines": 400,
            "findings": [{"oracle": "order", "kind": "order", "seed": "5-1", "program": "void main() {}", "detail": "ORDER 1 2"}],
        }
        both = types.ModuleType("both_times")
        both.fuzz = lambda functions, seed, grizzly: {"functions": functions, "traps": 2, "findings": ["seed 9, run1: 1 and 2"]}
        both.suite = lambda grizzly: {"functions": 13, "findings": []}
        sys.modules.update(fuzz=fake, owners=mixed, both_times=both)
        try:
            with mock.patch.object(round_, "DROPS", 50):
                rows = round_.front_fuzzing(30, seed=5)
        finally:
            del sys.modules["fuzz"], sys.modules["owners"], sys.modules["both_times"]
        self.assertEqual(rows[0]["result"], "fail")
        self.assertIn("budget 30 s, seed 5", rows[0]["evidence"])
        self.assertEqual(rows[1]["result"], "fail")
        self.assertIn("seed 77", rows[1]["evidence"])
        self.assertIn("-Wself-assign", rows[1]["check"])
        self.assertIn("3 programs, 400 lines", rows[2]["evidence"])
        self.assertIn("`order` oracle", rows[3]["check"])
        self.assertIn("seed 5-1", rows[3]["evidence"])
        self.assertEqual([r["result"] for r in rows[4:6]], ["fail", "pass"])
        self.assertIn("seed 9, run1", rows[4]["evidence"])
        self.assertIn("13 functions", rows[5]["evidence"])


if __name__ == "__main__":
    unittest.main()
