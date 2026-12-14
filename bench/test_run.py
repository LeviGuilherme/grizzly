"""Unit tests of the runner's pure parts: python3 -m unittest bench/test_run.py"""
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import run  # noqa: E402


class Statistics(unittest.TestCase):
    def test_median_and_iqr(self):
        self.assertEqual(run.median_iqr([1.0, 2.0, 3.0, 4.0, 5.0]), (3.0, 2.0))

    def test_one_run_has_no_spread(self):
        self.assertEqual(run.median_iqr([0.5]), (0.5, 0.0))


class Regression(unittest.TestCase):
    def test_slower_beyond_five_percent_and_noise(self):
        self.assertTrue(run.regressed(2.0, 0.0, 1.0, 2.2, 0.0, 1.1))

    def test_within_five_percent(self):
        self.assertFalse(run.regressed(2.0, 0.0, 1.0, 2.08, 0.0, 1.04))

    def test_within_the_noise(self):
        # 10% slower, but each run spreads by 10% of its median.
        self.assertFalse(run.regressed(2.0, 0.1, 1.0, 2.2, 0.11, 1.1))

    def test_faster_is_never_a_regression(self):
        self.assertFalse(run.regressed(2.0, 0.0, 1.0, 1.5, 0.0, 0.75))


class Table(unittest.TestCase):
    def rows(self, ratio):
        return [{"name": "p", "rows": [
            {"lang": "c", "median_s": 1.0, "iqr_s": 0.0, "ratio_c": 1.0},
            {"lang": "grizzly", "median_s": ratio, "iqr_s": 0.0, "ratio_c": ratio},
        ]}]

    def test_marks_a_slower_grizzly(self):
        text = run.table(self.rows(2.5), {"programs": self.rows(2.0)})
        self.assertIn("slower", text)

    def test_no_mark_when_equal(self):
        text = run.table(self.rows(2.0), {"programs": self.rows(2.0)})
        self.assertNotIn("slower", text)


class Sources(unittest.TestCase):
    """The files handed to each compiler, for a program of one file and one of several."""

    def folder(self, *names):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        program = Path(tmp.name) / "prog"
        program.mkdir()
        for name in names:
            (program / name).write_text("", encoding="utf-8")
        return program

    def test_one_file_per_language(self):
        program = self.folder("prog.grz", "prog.c", "prog.cpp", "prog.rs", "prog.go")
        for ext in ("grz", "c", "cpp", "rs", "go"):
            self.assertEqual(run.sources(program, run.Version(ext, ext)), [program / f"prog.{ext}"])

    def test_several_files_come_after_the_program(self):
        program = self.folder("prog.c", "a.c", "step.h", "prog.cpp", "step.cpp", "prog.go", "step.go")
        self.assertEqual(run.sources(program, run.Version("c", "c")), [program / "prog.c", program / "a.c"])
        self.assertEqual(run.sources(program, run.Version("cpp", "cpp")),
                         [program / "prog.cpp", program / "step.cpp"])
        self.assertEqual(run.sources(program, run.Version("go", "go")), [program / "prog.go", program / "step.go"])

    def test_rust_finds_its_own_modules(self):
        program = self.folder("prog.rs", "step.rs")
        self.assertEqual(run.sources(program, run.Version("rust", "rs")), [program / "prog.rs"])

    def test_a_grizzly_folder_is_built_from_main(self):
        program = self.folder("main.grz", "step.grz")
        self.assertEqual(run.sources(program, run.Version("grizzly", "grz")), [program])


class Versions(unittest.TestCase):
    def test_cpp_only_with_a_cpp_compiler(self):
        langs = [v.lang for v in run.versions_for({"cc": ["clang"], "cxx": ["clang++"]})]
        self.assertIn("cpp", langs)
        langs = [v.lang for v in run.versions_for({"cc": ["clang"]})]
        self.assertNotIn("cpp", langs)


class Seconds(unittest.TestCase):
    def test_short_times_keep_a_digit(self):
        self.assertEqual(run.seconds(0.2351), "0.235")
        self.assertEqual(run.seconds(0.00123), "0.0012")
        self.assertEqual(run.seconds(0.0), "0.000")


if __name__ == "__main__":
    unittest.main()
