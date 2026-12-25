"""Unit tests of the comparison of places: python3 -m unittest bench/test_places.py"""
import contextlib
import io
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import places  # noqa: E402


class Summary(unittest.TestCase):
    def test_the_best_time_of_each_place(self):
        self.assertEqual(places.summary([[3.0, 1.0], [5.0, 2.0], [3.0, 3.0]]), (2.0, 1.0, 3.0))


@unittest.skipUnless(sys.platform.startswith("linux"), "only on Linux")
class Against(unittest.TestCase):
    def compare(self, now, before, known=True):
        found = {"grizzly": (now, now, now), "previous": (before, before, before)}
        out = io.StringIO()
        with mock.patch.object(places, "measure", return_value=found), \
                mock.patch.object(places, "builds_with", side_effect=lambda p, tools: known or p.name == "hailstone"), \
                mock.patch.object(places.run, "find_tools", return_value={}), contextlib.redirect_stdout(out):
            code = places.main(["--against", "grizzly", "--only", "hailstone", "--only", "graph"])
        return code, out.getvalue()

    def test_a_program_more_than_five_percent_slower_is_marked(self):
        code, out = self.compare(1.06, 1.0)
        self.assertEqual((code, out.count(" slower |")), (1, 2))
        code, out = self.compare(1.04, 1.0)
        self.assertEqual((code, out.count("slower")), (0, 0))

    def test_a_program_the_previous_release_does_not_build_is_named(self):
        code, out = self.compare(1.0, 1.0, known=False)
        self.assertEqual(code, 0)
        self.assertIn("Not in the previous release: graph.", out)


@unittest.skipUnless(sys.platform.startswith("linux"), "only on Linux")
class Linkers(unittest.TestCase):
    def test_the_code_moves_by_sixteen_bytes(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            source = folder / "p.c"
            source.write_text("#include <stdio.h>\n#include <stdint.h>\n"
                              "int main(void) { printf(\"%d\\n\", (int)((uintptr_t)main % 64)); }\n")
            at = []
            for i, cc in enumerate(places.linkers(folder, ["cc"])):
                subprocess.run([str(cc), "-O2", str(source), "-o", str(folder / f"p{i}")], check=True)
                at.append(int(subprocess.run([str(folder / f"p{i}")], capture_output=True, check=True).stdout))
            self.assertEqual([(a - at[0]) % 64 for a in at], list(places.PLACES))


if __name__ == "__main__":
    unittest.main()
