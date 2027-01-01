"""Tests of the compiler fuzzer (tests/fuzz/fuzz.py): each oracle against a
stand-in for the compiler that breaks it on purpose, the reduction, and the
generator's programs, which the real compiler must mostly accept.

    python3 -m unittest discover -s tests/fuzz -p 'test_*.py'
"""

import os
import random
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import both_times  # noqa: E402
import drops  # noqa: E402
import owners  # noqa: E402
import fuzz  # noqa: E402

# A compiler that reads what to do from the program: `check` and `build`,
# and a program that does what its source says.
FAKE = r'''#!/usr/bin/env python3
import os, sys, time
cmd, src = sys.argv[1], sys.argv[2]
text = open(src).read()
if "PANIC" in text:
    sys.stderr.write("thread 'main' panicked at src/check.rs:1:1\n")
    sys.exit(101)
if "SLOW" in text:
    time.sleep(30)
if "REFUSE" in text:
    sys.stderr.write("error[E0101]: no\n")
    sys.exit(1)
if cmd == "check":
    sys.exit(0)
out = sys.argv[sys.argv.index("-o") + 1]
release = "--release" in sys.argv
if "CWARN" in text:
    sys.stderr.write("x.c:1:1: error: self [-Werror,-Wself-assign]\n")
    sys.exit(1)
lines = ["import sys"]
if "ASAN" in text:
    lines.append("sys.stderr.write('==1==ERROR: AddressSanitizer: heap-use-after-free on address 0x1\\n'); sys.exit(1)")
if "LEAKTRAP" in text:
    lines.append("sys.stderr.write('trap: bounds at a.grz:3\\n==1==ERROR: LeakSanitizer: detected memory leaks\\n'); sys.exit(101)")
if "SPIN" in text and not release:
    lines.append("import time; time.sleep(30)")
if "DIFF" in text and release:
    lines.append("print('2')")
else:
    lines.append("print('1')")
with open(out, "w") as f:
    f.write("#!/usr/bin/env python3\n" + "\n".join(lines) + "\n")
os.chmod(out, 0o755)
'''


class Programs(unittest.TestCase):
    def test_a_program_for_a_chip_is_left_out(self):
        targets = [line for text in fuzz.book_programs() for line in text.split("\n") if line.startswith("// target: ")]
        self.assertTrue(targets)
        self.assertEqual([t for t in targets if "host" not in t], [])


@unittest.skipIf(os.name == "nt", "the stand-in compiler is a script with a shebang")
class Oracles(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix="grizzly-fuzz-test-")
        self.fake = os.path.join(self.dir, "grizzly")
        with open(self.fake, "w") as f:
            f.write(FAKE)
        os.chmod(self.fake, os.stat(self.fake).st_mode | stat.S_IEXEC)
        self.work = os.path.join(self.dir, "work")
        os.makedirs(self.work)

    def tearDown(self):
        shutil.rmtree(self.dir, ignore_errors=True)

    def judged(self, text):
        return fuzz.judged(text, self.fake, self.work)

    def test_a_clean_program_breaks_nothing(self):
        self.assertEqual(self.judged("ok"), (None, True))

    def test_a_refused_program_breaks_nothing(self):
        self.assertEqual(self.judged("REFUSE"), (None, False))

    def test_a_panic_is_a_crash(self):
        found, _ = self.judged("PANIC")
        self.assertEqual(found[0], "crash")
        self.assertIn("panicked at", fuzz.kind_of(*found))

    def test_a_compiler_that_never_ends_is_a_crash(self):
        old = fuzz.COMPILE_LIMIT
        fuzz.COMPILE_LIMIT = 1
        try:
            found, _ = self.judged("SLOW")
        finally:
            fuzz.COMPILE_LIMIT = old
        self.assertEqual(found[0], "crash")

    def test_a_warning_of_the_c_compiler_is_a_finding(self):
        found, accepted = self.judged("CWARN")
        self.assertTrue(accepted)
        self.assertEqual((found[0], fuzz.kind_of(*found)), ("c", "[-Werror,-Wself-assign]"))

    def test_a_report_of_the_sanitizers_is_a_finding(self):
        found, _ = self.judged("ASAN")
        self.assertEqual((found[0], fuzz.kind_of(*found)), ("sanitizer", "AddressSanitizer: heap-use-after-free"))

    def test_a_leak_after_a_trap_is_no_finding(self):
        self.assertEqual(self.judged("LEAKTRAP"), (None, True))

    def test_builds_that_print_differently_are_a_finding(self):
        found, _ = self.judged("DIFF")
        self.assertEqual(found[0], "release")

    def test_a_build_that_runs_out_of_time_is_no_finding(self):
        old = fuzz.RUN_LIMIT
        fuzz.RUN_LIMIT = 1
        try:
            self.assertEqual(self.judged("SPIN DIFF"), (None, True))
        finally:
            fuzz.RUN_LIMIT = old

    def test_a_finding_is_reduced_to_what_makes_it(self):
        text = "\n".join(["a", "b", "PANIC", "c", "d", "e", "f"])
        small = fuzz.reduce(text, "crash", fuzz.kind_of("crash", "panicked at src/check.rs:1:1"), self.fake, self.work, deadline=1e12)
        self.assertEqual(small.strip(), "PANIC")


class Programs(unittest.TestCase):
    def test_a_seed_makes_the_same_program(self):
        self.assertEqual(fuzz.Gen(7).program(), fuzz.Gen(7).program())
        self.assertNotEqual(fuzz.Gen(7).program(), fuzz.Gen(8).program())

    def test_a_mutation_of_a_seed_is_the_same(self):
        text = "void main() {\n    u32 x = 1;\n    x = x + 2;\n}\n"
        self.assertEqual(fuzz.mutate(text, random.Random(3)), fuzz.mutate(text, random.Random(3)))

    @unittest.skipUnless(os.path.exists(fuzz.grizzly_path()), "needs cargo build")
    def test_the_compiler_accepts_some_of_the_generated_programs(self):
        work = tempfile.mkdtemp(prefix="grizzly-fuzz-gen-")
        try:
            accepted = 0
            for seed in range(20):
                src = os.path.join(work, "p.grz")
                with open(src, "w", encoding="utf-8") as f:
                    f.write(fuzz.Gen(seed).program())
                p = subprocess.run([fuzz.grizzly_path(), "check", src], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
                self.assertIn(p.returncode, (0, 1), p.stderr)
                accepted += p.returncode == 0
            self.assertGreaterEqual(accepted, 4)
        finally:
            shutil.rmtree(work, ignore_errors=True)


class Drops(unittest.TestCase):
    def test_a_seed_makes_the_same_program(self):
        self.assertEqual(drops.program(3, 4), drops.program(3, 4))
        self.assertNotEqual(drops.program(3, 4)[0], drops.program(3, 5)[0])

    def test_the_model_ends_each_value_once(self):
        # What a program prints as made or refused, it prints once as ended.
        w = drops.World(0)
        w.block([
            drops.Node("", lambda w: w.declare("a", drops.Guard(1))),
            drops.Node("", lambda w: w.declare("b", drops.Many("pair", [drops.Guard(2), drops.Guard(3)]))),
        ])
        self.assertEqual(w.out, ["pair", "3", "2", "1"])

    def test_the_places_of_the_pool_do_not_count(self):
        self.assertEqual(drops.line_of("1/2: 7 5 ok 9 8"), "1/2: 7 5 ok 8 9")
        self.assertNotEqual(drops.line_of("1/2: 7 5 ok"), drops.line_of("1/2: 5 7 ok"))

    @unittest.skipUnless(os.path.exists(fuzz.grizzly_path()) and os.name != "nt", "needs cargo build and the sanitizers")
    def test_a_program_that_prints_something_else_is_found(self):
        n, (text, lines) = 0, drops.program(1, 0)
        work = tempfile.mkdtemp(prefix="grizzly-drops-test-")
        try:
            self.assertIsNone(drops.check(fuzz.grizzly_path(), [(n, text, lines)], work))
            wrong = drops.check(fuzz.grizzly_path(), [(n, text, [lines[0] + " 99"] + lines[1:])], work)
            self.assertIn("expected", wrong)
        finally:
            shutil.rmtree(work, ignore_errors=True)

    @unittest.skipUnless(os.path.exists(fuzz.grizzly_path()) and os.name != "nt", "needs cargo build and the sanitizers")
    def test_each_value_ends_once_at_its_place(self):
        self.assertEqual(drops.main(["--programs", "400"]), 0)


class Owners(unittest.TestCase):
    """The programs that mix owners and references."""

    def setUp(self):
        self.work = tempfile.mkdtemp(prefix="grizzly-owners-test-")
        self.addCleanup(shutil.rmtree, self.work, ignore_errors=True)
        self.src = os.path.join(self.work, "p.grz")

    @staticmethod
    def function(*body):
        return [owners.Block("void p0() {", list(body)), owners.main_of(1)]

    def test_a_seed_makes_the_same_program(self):
        text = [owners.written(owners.program(seed))[0] for seed in (3, 3, 4)]
        self.assertEqual(text[0], text[1])
        self.assertNotEqual(text[0], text[2])

    def test_each_line_knows_its_statement(self):
        inner = owners.Block("if (true) {", ["u32 a = 1;", "u32 b = 2;\nu32 c = 3;"])
        text, owner = owners.written(self.function(inner))
        lines = text.split("\n")
        self.assertEqual(len(lines), len(owner))
        self.assertIs(owner[lines.index("        u32 c = 3;")][1], inner.body[1])
        self.assertIs(owner[lines.index("    }", lines.index("        u32 c = 3;"))][1], inner)

    @unittest.skipUnless(os.path.exists(fuzz.grizzly_path()), "needs cargo build")
    def test_what_the_compiler_refuses_is_taken_out(self):
        made = self.function("List<u32> a = numbers(2);", "_ = end(a);", "io.println(\"{}\", a.len());", "u32 b = 1;")
        refused = []
        text, found = owners.accepted(made, fuzz.grizzly_path(), self.src, refused)
        self.assertIsNone(found)
        self.assertEqual([why for why, _, _ in refused], ["E0503"])
        self.assertIn("u32 b = 1;", text)
        self.assertNotIn(", a.len());", text)

    @unittest.skipUnless(os.path.exists(fuzz.grizzly_path()) and os.name != "nt", "needs cargo build and the sanitizers")
    def test_a_line_out_of_order_is_found_and_reduced(self):
        made = self.function("u32 a = 1;", owners.Block("if (a == 1) {", ["u32 b = 2;", "same(1, 2);"]), "a = 3;")
        found = owners.judge(owners.written(made)[0], fuzz.grizzly_path(), self.work, [0])
        self.assertEqual(found[0], "order")
        small = owners.shrink(made, found, fuzz.grizzly_path(), self.work, deadline=1e12)
        self.assertIn("void p0() {\n    same(1, 2);\n}", small)

    @unittest.skipUnless(os.path.exists(fuzz.grizzly_path()) and os.name != "nt", "needs cargo build and the sanitizers")
    def test_the_compiler_holds_what_it_accepts(self):
        result = owners.fuzz(10, 1, reduce_seconds=0)
        self.assertGreater(result["lines"], 100)
        self.assertEqual(result["findings"], [])



# The compiler, with another program in the place of the one to build.
OTHER = r"""#!/usr/bin/env python3
import subprocess, sys
exe, change = {exe!r}, {change!r}
if sys.argv[1] == "build":
    text = open(sys.argv[2]).read()
    open(sys.argv[2], "w").write(text.replace(*change))
sys.exit(subprocess.run([exe] + sys.argv[1:]).returncode)
"""


class BothTimes(unittest.TestCase):
    """The functions that run in the compiler and in the program."""

    def other(self, *change):
        work = tempfile.mkdtemp(prefix="grizzly-both-test-")
        self.addCleanup(shutil.rmtree, work, ignore_errors=True)
        exe = os.path.join(work, "grizzly")
        with open(exe, "w", encoding="utf-8") as f:
            f.write(OTHER.format(exe=fuzz.grizzly_path(), change=change))
        os.chmod(exe, os.stat(exe).st_mode | stat.S_IXUSR)
        return exe

    @unittest.skipUnless(os.path.exists(fuzz.grizzly_path()), "needs cargo build")
    def test_both_give_the_same(self):
        result = both_times.fuzz(200, 1)
        self.assertGreater(result["traps"], 5)
        self.assertEqual(result["findings"], [])

    @unittest.skipUnless(os.path.exists(fuzz.grizzly_path()) and os.name != "nt", "needs cargo build")
    def test_another_value_is_found(self):
        # The constants keep what the compiler gave, as they are written.
        exe = self.other("main(const str[] args) {\n", "main(const str[] args) {\n    io.println(\"run0 1 2\");\n")
        self.assertIn("1 in the compiler and 2 in the program", "\n".join(both_times.batch(1, exe, 20)[3]))

    @unittest.skipUnless(os.path.exists(fuzz.grizzly_path()) and os.name != "nt", "needs cargo build")
    def test_another_trap_is_found(self):
        exe = self.other("struct Point {", "\n\nstruct Point {")
        found = "\n".join(both_times.batch(1, exe, 60)[3])
        self.assertRegex(found, r"at line \d+ in the compiler, and \(")


if __name__ == "__main__":
    unittest.main()
