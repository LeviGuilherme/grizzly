"""Unit tests of the runner's pure parts: python3 -m unittest bench/test_run.py"""
import sys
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


if __name__ == "__main__":
    unittest.main()
