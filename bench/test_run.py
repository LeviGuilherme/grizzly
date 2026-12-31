"""Unit tests of the runner's pure parts: python3 -m unittest bench/test_run.py"""
import contextlib
import io
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock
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


class Tasks(unittest.TestCase):
    """The programs of tasks have Go in the place of C."""

    def rows(self, ratio):
        return [{"name": "p", "rows": [
            {"lang": "go", "median_s": 1.0, "iqr_s": 0.0, "ratio_go": 1.0},
            {"lang": "grizzly", "median_s": ratio, "iqr_s": 0.0, "ratio_go": ratio},
        ]}]

    def test_go_comes_first(self):
        self.assertEqual([v.lang for v in run.versions_for({"cxx": ["c++"], "go": ["go"]}, "go")], ["go", "grizzly"])

    def test_blood_comes_after_when_installed(self):
        tools = {"go": ["go"], "blood": ["blood"]}
        self.assertEqual([v.lang for v in run.versions_for(tools, "go")], ["go", "grizzly", "blood"])

    def test_the_ratio_is_to_go(self):
        text = run.table(self.rows(2.5), {"tasks": self.rows(2.0)}, "go")
        self.assertIn("/ Go before", text)
        self.assertIn("slower", text)

    def test_nothing_without_go(self):
        self.assertEqual(run.tasks({"cc": ["cc"]}, None, 1, True), [])

    def test_each_program_is_in_every_language(self):
        for program in run.programs_in(run.TASKS, None):
            self.assertTrue((program / "input.py").exists(), program.name)
            with contextlib.redirect_stdout(io.StringIO()):
                versions = run.written(program, run.versions_for({"blood": ["blood"]}, "go"))
            for v in versions:
                for source in run.sources(program, v):
                    self.assertTrue(source.exists(), source)


def folder(test, *names):
    """A program folder `prog` with empty files, removed after the test."""
    tmp = tempfile.TemporaryDirectory()
    test.addCleanup(tmp.cleanup)
    program = Path(tmp.name) / "prog"
    program.mkdir()
    for name in names:
        (program / name).write_text("", encoding="utf-8")
    return program


class CallsToC(unittest.TestCase):
    """A program with a folder `foreign` calls the C that is there."""

    def test_a_package_is_handed_whole_and_its_modules_are_counted(self):
        program = folder(self, "prog.c", "prog.blood", "package.blood", "grizzly.toml")
        for name in ("src", "foreign"):
            (program / name).mkdir()
        (program / "src" / "main.grz").write_text("", encoding="utf-8")
        grizzly = run.Version("grizzly", "grz")
        self.assertEqual(run.sources(program, grizzly), [program])
        self.assertEqual(run.code_files(program, grizzly), [program / "src" / "main.grz"])
        self.assertEqual(run.sources(program, run.Version("blood", "blood")), [program / "prog.blood"])

    def test_no_folder_is_no_object(self):
        self.assertEqual(run.foreign_object(folder(self, "prog.c"), {}, Path(".")), [])


class ExactRow(unittest.TestCase):
    """A program with `<name>.exact.grz` has a second Grizzly row."""

    def test_the_second_row_comes_after_grizzly(self):
        program = folder(self, "prog.go", "prog.grz", "prog.exact.grz")
        versions = run.written(program, run.versions_for({"go": ["go"]}, "go"))
        self.assertEqual([v.lang for v in versions], ["go", "grizzly", "grizzly-exact"])
        self.assertEqual(run.sources(program, versions[2]), [program / "prog.exact.grz"])

    def test_each_row_counts_its_own_lines(self):
        program = folder(self, "prog.grz", "prog.exact.grz")
        self.assertEqual(run.code_files(program, run.Version("grizzly", "grz")), [program / "prog.grz"])
        self.assertEqual(run.code_files(program, run.Version("grizzly-exact", "exact.grz")),
                         [program / "prog.exact.grz"])

    def test_a_program_without_it_has_one_row(self):
        program = folder(self, "prog.go", "prog.grz")
        versions = run.written(program, run.versions_for({"go": ["go"]}, "go"))
        self.assertEqual([v.lang for v in versions], ["go", "grizzly"])


class Sources(unittest.TestCase):
    """The files handed to each compiler, for a program of one file and one of several."""

    def test_one_file_per_language(self):
        program = folder(self, "prog.grz", "prog.c", "prog.cpp", "prog.rs", "prog.go")
        for ext in ("grz", "c", "cpp", "rs", "go"):
            self.assertEqual(run.sources(program, run.Version(ext, ext)), [program / f"prog.{ext}"])

    def test_several_files_come_after_the_program(self):
        program = folder(self, "prog.c", "a.c", "step.h", "prog.cpp", "step.cpp", "prog.go", "step.go")
        self.assertEqual(run.sources(program, run.Version("c", "c")), [program / "prog.c", program / "a.c"])
        self.assertEqual(run.sources(program, run.Version("cpp", "cpp")),
                         [program / "prog.cpp", program / "step.cpp"])
        self.assertEqual(run.sources(program, run.Version("go", "go")), [program / "prog.go", program / "step.go"])

    def test_rust_finds_its_own_modules(self):
        program = folder(self, "prog.rs", "step.rs")
        self.assertEqual(run.sources(program, run.Version("rust", "rs")), [program / "prog.rs"])

    def test_a_grizzly_folder_is_built_from_main(self):
        program = folder(self, "main.grz", "step.grz")
        self.assertEqual(run.sources(program, run.Version("grizzly", "grz")), [program])


class Versions(unittest.TestCase):
    def test_cpp_only_with_a_cpp_compiler(self):
        langs = [v.lang for v in run.versions_for({"cc": ["clang"], "cxx": ["clang++"]})]
        self.assertIn("cpp", langs)
        langs = [v.lang for v in run.versions_for({"cc": ["clang"]})]
        self.assertNotIn("cpp", langs)


class Blood(unittest.TestCase):
    def test_blood_only_when_installed(self):
        langs = [v.lang for v in run.versions_for({"cc": ["clang"], "blood": ["blood"]})]
        self.assertEqual(langs[-1], "blood")
        self.assertNotIn("blood", [v.lang for v in run.versions_for({"cc": ["clang"]})])

    def test_another_version_of_blood_is_left_out(self):
        out = io.StringIO()
        with mock.patch.object(run.shutil, "which", return_value="/usr/bin/blood"), \
                mock.patch.object(run, "tool_version", return_value="blood 0.0.99"), \
                contextlib.redirect_stdout(out):
            self.assertFalse(run.blood_installed())
        if os.name != "nt":
            self.assertIn(run.BLOOD_VERSION, out.getvalue())
        with mock.patch.object(run.shutil, "which", return_value="/usr/bin/blood"), \
                mock.patch.object(run, "tool_version", return_value=f"blood {run.BLOOD_VERSION}"):
            self.assertEqual(run.blood_installed(), os.name != "nt")

    def test_a_program_not_written_in_blood_says_why(self):
        program = folder(self, "prog.c", "prog.grz", "blood.missing")
        (program / "blood.missing").write_text("no fixed-capacity list\n", encoding="utf-8")
        versions = [run.Version("c", "c"), run.Version("blood", "blood")]
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            kept = run.written(program, versions)
        self.assertEqual([v.lang for v in kept], ["c"])
        self.assertIn("no fixed-capacity list", out.getvalue())

    def test_a_program_with_no_blood_and_no_reason_is_an_error(self):
        program = folder(self, "prog.c", "prog.grz")
        with self.assertRaises(RuntimeError):
            run.written(program, [run.Version("blood", "blood")])

    def test_a_program_written_in_blood_is_kept(self):
        program = folder(self, "prog.c", "prog.blood")
        self.assertEqual(len(run.written(program, [run.Version("c", "c"), run.Version("blood", "blood")])), 2)


class Seconds(unittest.TestCase):
    def test_short_times_keep_a_digit(self):
        self.assertEqual(run.seconds(0.2351), "0.235")
        self.assertEqual(run.seconds(0.00123), "0.0012")
        self.assertEqual(run.seconds(0.0), "0.000")


class Lines(unittest.TestCase):
    def test_blank_lines_and_comments_do_not_count(self):
        text = "// a comment\n\nint x; // after code\n/* a block\n   over lines */\nint y;\n"
        self.assertEqual(run.code_lines(text), 2)

    def test_code_around_a_block_comment_counts(self):
        self.assertEqual(run.code_lines("/* a */ int x;\nint y; /* b\n*/ int z;\n"), 3)

    def test_a_marker_inside_a_string_is_code(self):
        self.assertEqual(run.code_lines('io.println("// not a comment");\n"a \\" /* b";\n'), 2)

    def test_headers_and_modules_are_counted(self):
        program = folder(self, "prog.c", "step.c", "step.h", "prog.rs", "step.rs", "main.grz", "step.grz")
        self.assertEqual(run.code_files(program, run.Version("c", "c")),
                         [program / "prog.c", program / "step.c", program / "step.h"])
        self.assertEqual(run.code_files(program, run.Version("rust", "rs")), [program / "prog.rs", program / "step.rs"])
        self.assertEqual(run.code_files(program, run.Version("grizzly", "grz")),
                         [program / "main.grz", program / "step.grz"])


CC = os.environ.get("CC", "clang")


@unittest.skipUnless(os.name != "nt" and shutil.which(CC) and shutil.which("sh"), "needs a C compiler and sh")
class Execute(unittest.TestCase):
    """bench/measure.c: the exit, the outputs, the peak memory and the time limit."""

    def test_exit_outputs_and_peak(self):
        r = run.execute(["sh", "-c", "cat; echo err >&2; exit 3"], b"in\n", cc=[CC])
        self.assertEqual((r.code, r.stdout, r.stderr, r.timed_out), (3, b"in\n", b"err\n", False))
        self.assertGreater(r.peak_kb, 0)
        self.assertLess(r.peak_kb, 15000)  # the shell's own, not the Python interpreter's

    def test_a_signal_is_a_negative_code(self):
        self.assertEqual(run.execute(["sh", "-c", "kill -9 $$"], b"", cc=[CC]).code, -9)

    def test_the_time_limit_kills(self):
        r = run.execute(["sleep", "5"], b"", timeout=1, cc=[CC])
        self.assertTrue(r.timed_out)
        self.assertLess(r.elapsed, 4)


if __name__ == "__main__":
    unittest.main()
