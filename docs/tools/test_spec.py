"""Tests of spec.py: a small specification that passes, and one change to it
for each defect the check looks for."""
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import spec  # noqa: E402

FILES = {
    "docs/src/ap-c-erros.md": "| `E0501` | a | 5 |\n| `E0511` | b | 26 |\n| `stack` | c | 26 |\n| `div` | d | 4 |\n",
    "docs/src/ch26-tasks.md": "# Tasks\n",
    "docs/grammar/grizzly.lark": '?stmt: select_stmt\n    | block\nselect_stmt: "select" block\nblock: "{" "}"\n'
                                 "// ---- only for the checker\nfragment: stmt\n",
    "tests/etapa-7/fail/f01_locks.grz": "",
    "tests/etapa-7/pass/p01_tasks.grz": "",
    "tests/etapa-7/pass/p10_other.grz": "",
    "tests/etapa-6/pass/p01_old.grz": "",
    "docs/spec/src/SUMMARY.md": "[a](tasks.md) [b](unspecified.md) [c](missing.md) [d](rules.md)\n",
    "docs/spec/src/tasks.md": "# Tasks\n\n{{grammar select_stmt}}\n\nr[task.lock]\nLocks shall have one order (`E0511`).\n"
                              "@ 26: etapa-7/fail/f01\n\nr[task.stack]\nA task that needs more traps with `stack`. How much\n"
                              "is not specified.\n@ 26: etapa-7/pass/p01\n",
    "docs/spec/ids.txt": "task.lock\ntask.stack\n",
    "docs/spec/pending.toml": 'retired = ["task.old"]\n[errors]\nmissing = ["E0501"]\n[traps]\nmissing = ["div"]\n'
                              '[grammar]\nmissing = ["stmt", "block"]\n',
    "docs/spec/cases.toml": 'stages = ["etapa-7"]\n[other]\n"etapa-7/pass/p10" = "a defect"\n',
}
PAGE, PENDING, CASES = "docs/spec/src/tasks.md", "docs/spec/pending.toml", "docs/spec/cases.toml"


class Small(unittest.TestCase):
    def spec(self, *changes, add=None):
        """The small specification with `(file, old, new)` changes."""
        files = {**FILES, **(add or {})}
        for name, old, new in changes:
            self.assertIn(old, files[name])
            files[name] = files[name].replace(old, new)
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        for name, text in files.items():
            path = Path(tmp.name) / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8")
        return spec.Spec(Path(tmp.name))

    def fails(self, words, *changes, add=None):
        problems = self.spec(*changes, add=add).check()
        self.assertEqual(len([p for p in problems if words in p]), 1, problems)


class Check(Small):
    def test_nothing_wrong(self):
        self.assertEqual(self.spec().check(), [])

    def test_identifiers(self):
        self.fails("lower-case words", (PAGE, "r[task.lock]", "r[Lock]"))
        self.fails("already of another rule", (PAGE, "r[task.stack]", "r[task.lock]"))
        self.fails("was retired", (PAGE, "r[task.lock]", "r[task.old]"))
        self.fails("run `spec.py ids`", (PAGE, "r[task.lock]", "r[task.new]"))
        self.fails("task.lock has no rule any more", (PAGE, "r[task.lock]", "r[task.new]"))

    def test_the_line_of_proof(self):
        self.fails("task.lock: has no line of proof", (PAGE, "@ 26: etapa-7/fail/f01\n", ""))
        self.fails("is not `@ chapter: cases`", (PAGE, "@ 26: etapa-7/fail/f01", "@ etapa-7/fail/f01"))
        self.fails("outside a rule", (PAGE, "# Tasks\n", "# Tasks\n@ 26: etapa-7/fail/f01\n"))
        self.fails("does not say why", (PAGE, "@ 26: etapa-7/pass/p01", "@ 26: none"))
        self.fails("says nothing", (PAGE, "Locks shall have one order (`E0511`).\n", ""))

    def test_what_it_names_exists(self):
        self.fails("no chapter 99", (PAGE, "@ 26: etapa-7/fail/f01", "@ 26, 99: etapa-7/fail/f01"))
        self.fails("no case etapa-7/fail/f09", (PAGE, "@ 26: etapa-7/fail/f01", "@ 26: etapa-7/fail/f01 etapa-7/fail/f09"))
        self.fails("no case etapa-7/pass/p1", (PAGE, "@ 26: etapa-7/fail/f01", "@ 26: etapa-7/fail/f01 etapa-7/pass/p1"))
        self.fails("no error E0999", (PAGE, "(`E0511`)", "(`E0511`, `E0999`)"))
        self.fails("no trap `heap`", (PAGE, "with `stack`.", "with `stack` or traps with `heap`."))
        self.fails("no rule loop_stmt", (PAGE, "grammar select_stmt", "grammar select_stmt loop_stmt"))

    def test_nothing_is_left_out_in_silence(self):
        self.fails("E0501 is in no rule", (PENDING, '"E0501"', ""))
        self.fails("div is in no rule", (PENDING, '"div"', ""))
        self.fails("block is in no rule", (PENDING, ', "block"', ""))

    def test_what_is_written_is_not_missing(self):
        self.fails("E0511 is in a rule", (PENDING, '"E0501"', '"E0501", "E0511"'))
        self.fails("select_stmt is in a rule", (PENDING, '"block"', '"block", "select_stmt"'))
        self.fails("there is no E0777", (PENDING, '"E0501"', '"E0501", "E0777"'))

    def test_what_is_partial_may_be_written(self):
        change = (PENDING, 'missing = ["E0501"]', 'missing = ["E0501"]\npartial = ["E0511"]')
        self.assertEqual(self.spec(change).check(), [])

    def test_each_case_of_a_written_stage(self):
        self.fails("no rule names this case", add={"tests/etapa-7/pass/p11_new.grz": ""})
        self.fails("is named by a rule: take it out", (CASES, "[other]\n", '[other]\n"etapa-7/pass/p01" = "x"\n'))
        self.fails("no case etapa-7/pass/p77", (CASES, "[other]\n", '[other]\n"etapa-7/pass/p77" = "x"\n'))
        self.assertEqual(self.spec(add={"tests/etapa-6/pass/p02_new.grz": ""}).check(), [])

    def test_each_page_is_listed(self):
        self.fails("extra.md is not listed", add={"docs/spec/src/extra.md": "# Extra\n"})
        self.fails("there is no gone.md", ("docs/spec/src/SUMMARY.md", "[a]", "[e](gone.md) [a]"))


class Pages(Small):
    def test_a_rule_becomes_a_link_and_its_proof(self):
        small = self.spec()
        text = small.render(small.pages[0], "main")
        self.assertIn('<a class="rule-id" id="task.lock" href="#task.lock">task.lock</a>', text)
        self.assertIn(f'<a href="{spec.REPOSITORY}/blob/main/tests/etapa-7/fail/f01_locks.grz" title="locks">', text)
        self.assertIn('<a href="../en/ch26-tasks.html">Chapter 26</a>', text)
        self.assertIn('```text\nselect_stmt: "select" block\n```', text)
        self.assertNotIn("r[task", text)

    def test_the_lists(self):
        small = self.spec()
        self.assertIn("(tasks.md#task.stack)", small.unspecified_page())
        self.assertNotIn("task.lock", small.unspecified_page())
        self.assertIn("`E0501`", small.missing_page())
        self.assertIn("(tasks.md#task.lock)", small.index_page())

    def test_links_go_somewhere(self):
        small = self.spec()
        site = small.root / "site" / "spec"
        site.mkdir(parents=True)
        (site.parent / "en").mkdir()
        (site / "a.html").write_text('<p id="x"></p><a href="#x"></a><a href="b.html#y"></a>'
                                     '<a href="../en/none.html">b</a>', encoding="utf-8")
        small.check_links(site)
        self.assertEqual([p.split(": ")[1] for p in small.problems],
                         ["the link to b.html#y goes nowhere", "the book has no page en/none.html"])


if __name__ == "__main__":
    unittest.main()
