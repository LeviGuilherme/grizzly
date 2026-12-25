"""Unit tests of the comparison of places: python3 -m unittest bench/test_places.py"""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import places  # noqa: E402


class Summary(unittest.TestCase):
    def test_the_best_time_of_each_place(self):
        self.assertEqual(places.summary([[3.0, 1.0], [5.0, 2.0], [3.0, 3.0]]), (2.0, 1.0, 3.0))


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
