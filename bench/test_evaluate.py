"""Unit tests of the evaluation's pure parts: python3 -m unittest bench/test_evaluate.py"""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import evaluate  # noqa: E402

EMITTED = """/* ==== grz_rt.h ==== */
static void grz_trap(const char *kind, const char *f, int l) {}
#define X grz_add_u8(a, b, f, l)
/* ==== grz_program.h ==== */
uint64_t next(uint64_t n);
/* ==== p.c ==== */
    uint64_t t1 = grz_rem_u64(n, ((uint64_t)2), "p.grz", 7);
    uint64_t t2 = grz_div_u64(n, d, "p.grz", 8);
    uint64_t t3 = grz_fmulk_u64(n, ((uint64_t)3), &f5);
    if (f5) grz_trap("overflow", "p.grz", 10);
    uint64_t t4 = grz_mul_u64(((uint64_t)3), n, "p.grz", 10);
    uint64_t t5 = grz_add_u64(t4, ((uint64_t)1), "p.grz", 10);
    uint32_t v = values.data[grz_index_u(i, 4, "p.grz", 12)];
    uint8_t b = grz_from_u_u8((uint64_t)x, "p.grz", 13);
    uint8_t w = grz_wfrom_u_u8((uint64_t)x);
    if (__builtin_expect(!f_where(x), 0)) grz_trap("contract", "p.grz", 14);
"""


class Checks(unittest.TestCase):
    def test_only_the_program_is_read(self):
        code = evaluate.program_code(EMITTED)
        self.assertNotIn("define X", code)
        self.assertNotIn("uint64_t next", code)
        self.assertIn("grz_rem_u64", code)

    def test_lines_per_kind(self):
        counts = evaluate.count_checks(evaluate.program_code(EMITTED))
        # Line 10 keeps two overflow checks in two forms; it is one line.
        self.assertEqual(counts, {"overflow": 1, "bounds": 1, "convert": 1, "division": 1, "shift": 0,
                                  "contract": 1, "utf8": 0, "empty": 0, "handle": 0})

    def test_a_division_by_zero_constant_is_kept(self):
        code = '    x = grz_div_u32(n, ((uint32_t)0), "p.grz", 3);\n'
        self.assertEqual(evaluate.count_checks(code)["division"], 1)


class Targets(unittest.TestCase):
    def test_read_from_the_line(self):
        text = "- Other **9** line\n- The cost of the checks, set by ...: at most **1.5** times ..., in at most **1.05** times.\n"
        self.assertEqual(evaluate.read_targets(text), (1.5, 1.05))

    def test_missing(self):
        with self.assertRaises(ValueError):
            evaluate.read_targets("nothing here\n")


def row(lang, median, **kw):
    base = {"lang": lang, "median_s": median, "iqr_s": 0.0, "ratio_c": 0.0, "spread": 1.0, "peak_kb": 1000,
            "size_bytes": 8000, "build_s": 0.1, "lines": 20}
    base.update(kw)
    return base


SAFE = {"defects": {}, "many_errors": {"grizzly": 3}, "marked": 3}


class WeakPoints(unittest.TestCase):
    def results(self, *rows, name="p"):
        c = rows[0]["median_s"]
        for r in rows:
            r["ratio_c"] = r["median_s"] / c
        return [{"name": name, "rows": list(rows)}]

    def test_equal_is_not_weak(self):
        res = self.results(row("c", 1.0), row("grizzly", 1.02), row("rust", 1.0))
        self.assertEqual(evaluate.weak_points(res, SAFE, {}, (1.5, 1.05)), [])

    def test_slower_than_c(self):
        res = self.results(row("c", 1.0), row("grizzly", 1.2))
        found = evaluate.weak_points(res, SAFE, {}, (1.5, 1.05))
        self.assertEqual([(w["measure"], w["against"]) for w in found], [("time", "c")])

    def test_within_the_noise(self):
        res = self.results(row("c", 1.0, iqr_s=0.1), row("grizzly", 1.12, iqr_s=0.1))
        self.assertEqual(evaluate.weak_points(res, SAFE, {}, (1.5, 1.05)), [])

    def test_worse_than_the_best_other(self):
        res = self.results(row("c", 1.0, peak_kb=3000), row("grizzly", 1.0, peak_kb=2000),
                           row("rust", 1.0, peak_kb=1000))
        found = evaluate.weak_points(res, SAFE, {}, (1.5, 1.05))
        self.assertEqual([(w["measure"], w["against"]) for w in found], [("peak memory", "rust")])

    def test_over_the_target(self):
        res = self.results(row("c", 1.0), row("grizzly", 1.06), name="loop_proven")
        found = evaluate.weak_points(res, SAFE, {"loop_proven": {"bounds": 1}}, (1.5, 1.05))
        self.assertIn("target", [w["kind"] for w in found])
        self.assertIn("over its target of 1.05", evaluate.describe_weak(found[-1]))

    def test_startup_has_no_target(self):
        res = self.results(row("c", 1.0), row("grizzly", 1.04), name="startup")
        self.assertEqual(evaluate.weak_points(res, SAFE, {}, (1.0, 1.0)), [])

    def test_safety_and_diagnostics(self):
        safe = {"defects": {"index": {"grizzly": {"kind": "silent", "names_line": None}},
                            "null": {"grizzly": {"kind": "compile", "names_line": False}},
                            "div_zero": {"grizzly": {"kind": "run, line", "names_line": None}}},
                "many_errors": {"grizzly": 2}, "marked": 3}
        found = evaluate.weak_points([], safe, {}, (1.5, 1.05))
        self.assertEqual([evaluate.describe_weak(w) for w in found], [
            "safety, index: Grizzly is `silent`",
            "safety, null: Grizzly is `compile, other line`",
            "diagnostics: Grizzly names 2 of the 3 mistakes in one run",
        ])

    def test_incremental_build(self):
        found = evaluate.weak_points([], SAFE, {}, (1.5, 1.05), {"c": 0.05, "grizzly": 0.10, "rust": 0.04})
        self.assertEqual([evaluate.describe_weak(w) for w in found], [
            "modules: incremental build time 0.10 s against c's 0.05 s",
            "modules: incremental build time 0.10 s against rust's 0.04 s",
        ])
        self.assertEqual(evaluate.weak_points([], SAFE, {}, (1.5, 1.05), {"c": 0.10, "grizzly": 0.104}), [])


class Report(unittest.TestCase):
    def test_sections(self):
        results = [{"name": "p", "rows": [row("c", 1.0, ratio_c=1.0), row("grizzly", 1.0, ratio_c=1.0)]},
                   {"name": "startup", "rows": [row("c", 0.001, ratio_c=1.0), row("grizzly", 0.001, ratio_c=1.0)]}]
        report = {"version": "v0", "date": "2026-12-15", "runs": 3, "machine": "m", "os": "o",
                  "tools": {"cc": "clang"}, "programs": results,
                  "safety": {"defects": {"index": {"c": {"kind": "silent", "names_line": None},
                                                   "grizzly": {"kind": "run, line", "names_line": None}}},
                             "many_errors": {"c": 3, "grizzly": 3}, "marked": 3},
                  "checks": {"p": {"overflow": 2}}, "targets": {"program": 1.5, "proven_loop": 1.05},
                  "weak_points": []}
        text = evaluate.report_text(report)
        sections = ["Speed", "Memory and size", "Start-up", "Safety", "Diagnostics", "Cost of the checks",
                    "Compile time", "Predictability", "Code size", "Not measured yet", "Weak points"]
        positions = [text.index(f"## {s}\n") for s in sections]
        self.assertEqual(positions, sorted(positions))
        self.assertIn("| p | 1.00 | 1.5 | within | 2 |", text)
        self.assertIn(evaluate.NOT_MEASURED[0][0], text)
        self.assertIn("None found.", text)
        self.assertNotIn("Building `modules` again", text)
        report["incremental"] = {"c": 0.05, "grizzly": 0.1}
        self.assertIn("| modules | 0.05 | 0.10 |", evaluate.report_text(report))


class BehindInTasks(unittest.TestCase):
    def results(self, time, peak):
        go = {"lang": "go", "median_s": 1.0, "iqr_s": 0.0, "ratio_go": 1.0, "peak_kb": 1000}
        return [{"name": "p", "rows": [go, {**go, "lang": "grizzly", "median_s": time, "ratio_go": time,
                                            "peak_kb": peak}]}]

    def test_time_and_memory(self):
        found = evaluate.behind_in_tasks(self.results(1.2, 2000))
        self.assertEqual([(w["measure"], w["against"]) for w in found], [("time", "go"), ("peak memory", "go")])

    def test_level_or_ahead(self):
        self.assertEqual(evaluate.behind_in_tasks(self.results(1.04, 900)), [])

    def test_the_best_of_the_others(self):
        results = self.results(1.0, 1000)
        results[0]["rows"].append({**results[0]["rows"][0], "lang": "blood", "median_s": 0.5})
        found = evaluate.behind_in_tasks(results)
        self.assertEqual([(w["measure"], w["against"]) for w in found], [("time", "blood")])

    def test_without_a_peak(self):
        self.assertEqual(evaluate.behind_in_tasks(self.results(1.0, None)), [])


if __name__ == "__main__":
    unittest.main()
