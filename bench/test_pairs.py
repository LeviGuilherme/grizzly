"""Unit tests of the pieces beside other languages, on recorded outputs:
python3 -m unittest bench/test_pairs.py"""
import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import pairs  # noqa: E402
import run  # noqa: E402
import safety  # noqa: E402


def ran(code, stdout=b"", stderr=b"", timed_out=False):
    return run.Run(code, stdout, stderr, 0.01, 1000, timed_out)


class TheList(unittest.TestCase):
    def setUp(self):
        self.pieces = pairs.pieces()

    def test_24_pieces_in_four_groups(self):
        self.assertEqual(len(self.pieces), 24)
        self.assertEqual(len({p["name"] for p in self.pieces}), 24)
        self.assertEqual(len({p["group"] for p in self.pieces}), 4)

    def test_every_folder_is_a_piece(self):
        folders = {p.name for p in pairs.PAIRS.iterdir() if p.is_dir()}
        defects = {p.name for p in safety.SAFETY.iterdir() if p.is_dir() and p.name != safety.MANY}
        self.assertEqual({p["name"] for p in self.pieces}, folders | defects)
        self.assertEqual(folders & defects, set())

    def test_every_language_is_written_or_has_a_reason(self):
        for p in self.pieces:
            for lang in pairs.LANGS:
                with self.subTest(piece=p["name"], lang=lang):
                    self.assertNotEqual(pairs.source(p["name"], lang).exists(), bool(p["missing"].get(lang)))

    def test_a_piece_is_short(self):
        for p in self.pieces:
            for lang in set(pairs.LANGS) - set(p["missing"]):
                with self.subTest(piece=p["name"], lang=lang):
                    text = pairs.source(p["name"], lang).read_text(encoding="utf-8")
                    self.assertLessEqual(run.code_lines(text), pairs.MAX_LINES)

    def test_every_outcome_is_kept(self):
        kept = json.loads(pairs.OUTCOMES.read_text(encoding="utf-8"))
        self.assertEqual(set(kept["versions"]), set(pairs.LANGS))
        self.assertEqual({p["name"]: set(pairs.LANGS) - set(p["missing"]) for p in self.pieces},
                         {name: set(langs) for name, langs in kept["pieces"].items()})


class WhatACompilerSays(unittest.TestCase):
    def refused(self, output, name, marked=7):
        return pairs.outcome(output, "", None, name, {marked}, None)

    def test_grizzly_and_rust(self):
        out = "error[E0503]: `log` was moved\n --> /tmp/a.grz:7:15\n  |\nerror: could not compile\n"
        self.assertEqual(self.refused(out, "a.grz"),
                         {"kind": "compile", "code": "E0503", "line": 7, "says": "`log` was moved"})

    def test_go(self):
        out = "# command-line-arguments\n/tmp/a.go:7:16: cannot use n as uint8 value\n"
        self.assertEqual(self.refused(out, "a.go"),
                         {"kind": "compile", "code": None, "line": 7, "says": "cannot use n as uint8 value"})

    def test_blood(self):
        out = ("[access] rejected view_escapes: borrowed view (borrowed at expr 6) (a:a.squares) at a.blood:7:5 (expr 6)\n"
               " --> a.blood:7:5\n")
        self.assertEqual(self.refused(out, "a.blood"),
                         {"kind": "compile", "code": "view_escapes", "line": 7, "says": "borrowed view"})

    def test_blood_without_words(self):
        out = "[check] rejected invalid_index_type (a.main) at a.blood:7:28 (expr 27)\n  --> a.blood:7:28\n"
        self.assertEqual(self.refused(out, "a.blood")["code"], "invalid_index_type")

    def test_the_error_on_the_defect_comes_before_the_first_one(self):
        out = "error[E0001]: one\n --> a.rs:2:1\nerror[E0002]: two\n --> a.rs:7:1\n"
        self.assertEqual(self.refused(out, "a.rs")["code"], "E0002")

    def test_an_error_elsewhere_keeps_its_own_line(self):
        self.assertEqual(self.refused("error[E0001]: one\n --> a.rs:2:1\n", "a.rs")["line"], 2)

    def test_a_version_without_defect_has_to_build(self):
        with self.assertRaises(RuntimeError):
            pairs.outcome("error[E0001]: one\n --> a.rs:2:1\n", "", None, "a.rs", set(), None)

    def test_a_warning_on_the_defect(self):
        out = "a.c:7:13: warning: enumeration value 'STOPPED' not handled in switch [-Wswitch]\n"
        found = pairs.outcome(None, out, ran(0), "a.c", {7}, None)
        self.assertEqual(found["kind"], "silent")
        self.assertEqual(found["warning"]["code"], "-Wswitch")

    def test_a_warning_elsewhere_is_left_out(self):
        out = "a.c:3:13: warning: unused variable 'x' [-Wunused-variable]\n"
        self.assertEqual(pairs.outcome(None, out, ran(0), "a.c", {7}, None), {"kind": "silent"})


class WhatARunSays(unittest.TestCase):
    def stopped(self, stderr, name):
        return pairs.outcome(None, "", ran(1, stderr=stderr), name, {7}, None)

    def test_the_trap_of_grizzly(self):
        self.assertEqual(self.stopped(b"trap: bounds at /x/a.grz:7\n", "a.grz"),
                         {"kind": "run, line", "line": 7, "says": "bounds"})

    def test_the_panic_of_rust(self):
        text = b"\nthread 'main' (41) panicked at a.rs:7:20:\nattempt to divide by zero\nnote: run with\n"
        self.assertEqual(self.stopped(text, "a.rs")["says"], "attempt to divide by zero")

    def test_the_panic_of_go(self):
        text = b"panic: runtime error: integer divide by zero\n\ngoroutine 1 [running]:\n\t/x/a.go:7 +0x1d\n"
        self.assertEqual(self.stopped(text, "a.go")["says"], "runtime error: integer divide by zero")

    def test_a_signal_names_nothing(self):
        found = pairs.outcome(None, "", ran(-8), "a.c", {7}, None)
        self.assertEqual(found, {"kind": "run", "line": None, "says": None})

    def test_a_version_without_defect_prints_the_same(self):
        self.assertEqual(pairs.outcome(None, "", ran(0, b"3\r\n"), "a.c", set(), b"3\n"), {"kind": "prints"})
        with self.assertRaises(RuntimeError):
            pairs.outcome(None, "", ran(0, b"4\n"), "a.c", set(), b"3\n")


class TheCheck(unittest.TestCase):
    KEPT = {"a": {"c": {"kind": "silent"}, "rust": {"kind": "compile", "code": "E1", "line": 7, "says": "one"}}}

    def test_other_words_are_the_same_outcome(self):
        now = {"a": {"c": {"kind": "silent"}, "rust": {"kind": "compile", "code": "E1", "line": 7, "says": "two"}}}
        self.assertEqual(pairs.differences(self.KEPT, now), [])

    def test_another_outcome_names_the_piece_and_the_language(self):
        found = pairs.differences(self.KEPT, {"a": {"c": {"kind": "run", "line": None, "says": None}}})
        self.assertEqual(len(found), 1)
        self.assertTrue(found[0].startswith("a, c: "))

    def test_a_warning_that_is_gone_is_another_outcome(self):
        kept = self.KEPT | {"a": self.KEPT["a"] | {"c": {"kind": "silent", "warning": {"code": "-Wswitch", "line": 7, "says": "x"}}}}
        self.assertEqual(len(pairs.differences(kept, self.KEPT)), 1)


if __name__ == "__main__":
    unittest.main()
