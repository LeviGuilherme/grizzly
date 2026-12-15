"""Unit tests of the safety set's classification, on recorded outputs:
python3 -m unittest bench/test_safety.py"""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import run  # noqa: E402
import safety  # noqa: E402

MARKED = {7}


def ran(code, stderr=b"", timed_out=False):
    return run.Run(code, b"", stderr, 0.01, 1000, timed_out)


class Marks(unittest.TestCase):
    def test_lines_ending_with_the_mark(self):
        text = "a\nb // defect\nc\n// defect not at the end\nd; // defect  \n"
        self.assertEqual(safety.marked_lines(text), {2, 5})

    def test_lines_named_for_one_file_only(self):
        out = "x/index.grz:7:3 and other_index.grz:9 and index.grz.c:4 then index.grz:8"
        self.assertEqual(safety.lines_named(out, "index.grz"), [7, 8])


class Classify(unittest.TestCase):
    def test_a_compile_error_on_the_marked_line(self):
        out = "error[E0503]: `log` was moved\n --> /tmp/use_after_free.grz:7:15\n"
        self.assertEqual(safety.classify(out, None, "use_after_free.grz", MARKED), safety.Outcome("compile", True))

    def test_a_compile_error_elsewhere(self):
        out = "./null.go:3:1: syntax error\n./null.go:7:2: undefined\n"
        self.assertEqual(safety.classify(out, None, "null.go", MARKED), safety.Outcome("compile", False))

    def test_a_trap_that_names_the_line(self):
        r = ran(1, b"trap: bounds at /home/x/index.grz:7\n")
        self.assertEqual(safety.classify(None, r, "index.grz", MARKED).kind, "run, line")

    def test_a_rust_panic(self):
        r = ran(101, b"thread 'main' panicked at /tmp/index.rs:7:20:\nindex out of bounds\n")
        self.assertEqual(safety.classify(None, r, "index.rs", MARKED).kind, "run, line")

    def test_a_go_panic(self):
        r = ran(2, b"panic: runtime error\n\ngoroutine 1 [running]:\nmain.main()\n\t/tmp/index.go:7 +0x1d\n")
        self.assertEqual(safety.classify(None, r, "index.go", MARKED).kind, "run, line")

    def test_a_signal_without_a_line(self):
        self.assertEqual(safety.classify(None, ran(-11), "null.c", MARKED).kind, "run")

    def test_another_line_is_only_run(self):
        r = ran(1, b"trap: overflow at /tmp/overflow.grz:3\n")
        self.assertEqual(safety.classify(None, r, "overflow.grz", MARKED).kind, "run")

    def test_a_normal_end_is_silent(self):
        self.assertEqual(safety.classify(None, ran(0), "overflow.c", MARKED).kind, "silent")

    def test_a_run_past_the_limit_is_silent(self):
        self.assertEqual(safety.classify(None, ran(-9, timed_out=True), "loop.c", MARKED).kind, "silent")


class ManyErrors(unittest.TestCase):
    def test_distinct_marked_lines(self):
        out = "many.c:6:5: error\nmany.c:6:9: note\nmany.c:11:16: error\nmany.c:20:1: error\n"
        self.assertEqual(safety.count_named(out, "many.c", {6, 11, 15}), 2)


class Table(unittest.TestCase):
    def test_rows_and_the_count(self):
        result = {
            "defects": {"index": {"c": {"kind": "silent", "names_line": None},
                                  "grizzly": {"kind": "compile", "names_line": False}}},
            "many_errors": {"c": 3, "grizzly": 2},
            "marked": 3,
        }
        text = safety.table(result)
        self.assertIn("| index | silent | compile, other line |", text)
        self.assertIn("| many_errors (lines named of 3) | 3 | 2 |", text)


if __name__ == "__main__":
    unittest.main()
