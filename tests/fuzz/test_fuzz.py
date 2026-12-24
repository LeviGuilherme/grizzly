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


if __name__ == "__main__":
    unittest.main()
