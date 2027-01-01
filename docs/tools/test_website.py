"""Tests of the site builder (website.py):

    python -m unittest docs/tools/test_website.py
"""

import json
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import website  # noqa: E402


def row(lang: str, ratio: float, **more) -> dict:
    return {"lang": lang, "ratio_c": ratio, "ratio_go": ratio, "peak_kb": 1500, "size_bytes": 2048, **more}


def report(**own) -> dict:
    return {
        "version": "v9.9.9", "date": "2027-02-03",
        "programs": [
            {"name": "startup", "rows": [row("c", 1), row("grizzly", 3)]},
            {"name": "fast", "rows": [row("c", 1), row("grizzly", 0.5), row("rust", 0.75)]},
            {"name": "slow", "rows": [row("c", 1), row("grizzly", 1.25)]},
        ],
        "tasks": [{"name": "ping", "rows": [row("go", 1), row("grizzly", 0.7)]}],
        "safety": {"defects": {"overflow": {"c": {"kind": "silent"}, "grizzly": {"kind": "run, line"}}}},
        **own,
    }


class Folder(unittest.TestCase):
    def setUp(self):
        made = tempfile.TemporaryDirectory()
        self.addCleanup(made.cleanup)
        self.dir = Path(made.name)

    def write(self, name: str, text: str) -> Path:
        path = self.dir / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        return path


class Tables(Folder):
    def test_the_newest_release_is_the_one_shown(self):
        for name in ("v0.9.0", "v0.10.0", "v0.10.1-rc.1", "ci"):
            self.write(f"{name}-evaluation.json", json.dumps({"version": name}))
        self.assertEqual(website.latest_evaluation(self.dir)["version"], "v0.10.0")

    def test_no_report_is_an_error(self):
        with self.assertRaises(website.SiteError):
            website.latest_evaluation(self.dir)

    def test_speed_has_every_program_and_language_of_the_report(self):
        made = website.speed_table(report())
        self.assertNotIn("startup", made)
        self.assertIn('bench/programs/fast"><code>fast</code></a></th><td>1.00</td><td class="own">0.50</td><td>0.75</td>', made)
        self.assertIn('<td class="own">1.25</td><td>-</td>', made)

    def test_the_programs_behind_are_said_by_name(self):
        self.assertEqual(website.standing(report()),
                         "Grizzly takes the time of C or less in 1 of the 2 programs, and more in <code>slow</code>.")

    def test_a_program_links_to_its_folder_in_the_version_measured(self):
        self.assertIn("/tree/v9.9.9/bench/programs/fast", website.speed_table(report()))
        self.assertIn("/tree/v9.9.9/bench/tasks/ping", website.tasks_table(report()))

    def test_a_bar_is_the_geometric_mean_and_the_longest_fills_the_width(self):
        made = website.bars("Time", website.timed(report()), "ratio_c")
        self.assertIn('<tr class="own-bar"><th scope="row">Grizzly</th>', made)
        self.assertIn("<td>0.79</td>", made)  # the root of 0.5 times 1.25
        self.assertIn('width="100.0%"', made)
        self.assertNotIn("Rust", made)  # one of the programs has no Rust

    def test_memory_size_tasks_and_safety(self):
        self.assertIn("<td>1,500</td>", website.memory_table(report()))
        self.assertIn("<td>2</td>", website.size_table(report()))
        self.assertIn('<td class="own">0.70</td>', website.tasks_table(report()))
        self.assertIn('<span class="o stops">stops at the line</span>', website.safety_table(report()))


class Code(unittest.TestCase):
    def test_words_are_colored_and_text_is_escaped(self):
        self.assertEqual(website.colored('if (a < 3) "x<y"', "c"),
                         '<b class="k">if</b> (a &lt; <b class="n">3</b>) <b class="s">"x&lt;y"</b>')

    def test_some_lines_of_a_piece_and_what_it_did(self):
        kept = {"pieces": {"use_after_free": {"grizzly": {"kind": "compile", "line": 10, "code": "E1", "says": "no"}}}}
        made = website.excerpt("use_after_free", "void!fs.Error main", 6, kept)
        self.assertIn('<span class="l defect" data-n="10">', made)
        self.assertIn("Does not compile. Line 10", made)
        with self.assertRaises(website.SiteError):
            website.excerpt("use_after_free", "nothing like it", 6, kept)

    def test_a_mark_goes_away_and_the_numbers_are_the_ones_of_the_file(self):
        made = website.code("// About.\n\nx;  // defect\n", "c", numbers=True)
        self.assertIn('<span class="l defect" data-n="3">x;\n</span>', made)
        self.assertNotIn("About", made)


class Blog(Folder):
    TOP = "title: {0}\ndate: {1}\nsummary: A & B\n\nText.\n"

    def test_the_newest_article_comes_first(self):
        self.write("a.md", self.TOP.format("Old", "2027-01-01"))
        self.write("b.md", self.TOP.format("New", "2027-02-01"))
        self.assertEqual([a["title"] for a in website.articles(self.dir)], ["New", "Old"])

    def test_an_article_without_its_top_is_an_error(self):
        for text in ("title: A\ndate: 2027-01-01\n\nText.\n", self.TOP.format("A", "yesterday")):
            with self.assertRaises(website.SiteError):
                website.article(self.write("a.md", text))

    def test_the_feed_is_xml_with_one_entry_for_each_article(self):
        self.write("a.md", self.TOP.format("One < two", "2027-01-01"))
        atom = "{http://www.w3.org/2005/Atom}"
        root = ET.fromstring(website.feed(website.articles(self.dir)).encode())
        entries = root.findall(f"{atom}entry")
        self.assertEqual([e.findtext(f"{atom}title") for e in entries], ["One < two"])
        self.assertEqual(entries[0].findtext(f"{atom}id"), website.ADDRESS + "blog/a.html")

    def test_grizzly_in_an_article_comes_from_a_file(self):
        for text in ("```grizzly\nx;\n```\n", "<!-- code: tests/nothing.grz -->\n"):
            with self.assertRaises(website.SiteError):
                website.article_html(text)
        self.assertIn('<pre class="code"', website.article_html("<!-- code: tests/etapa-8/pass/site-home.grz -->\n"))


class Checks(Folder):
    def test_a_link_that_goes_nowhere(self):
        self.write("b.html", '<p id="here">')
        self.write("a.html", '<a href="b.html#here"><a href="b.html#gone"><a href="c.html"><a href="../x.html">'
                             '<a href="https://example.org/"><a href="en/index.html">')
        self.assertEqual(len(website.check_links(self.dir, ["a.html"], alone=True)), 3)
        self.assertEqual(len(website.check_links(self.dir, ["a.html"], alone=False)), 4)

    def test_nothing_from_another_server_and_no_script(self):
        self.write("a.html", '<link rel="stylesheet" href="https://x.org/a.css"><script>1</script><img src="//x.org/a">'
                             '<link rel="canonical" href="https://x.org/"><img src="a.svg">')
        self.assertEqual(len(website.check_words(self.dir, ["a.html"])), 3)

    def test_what_the_license_is_not(self):
        self.write("a.html", "<p>Open source")
        self.assertEqual(len(website.check_words(self.dir, ["a.html"])), 1)

    def test_a_heavy_first_page(self):
        for name in ("index.html", "style.css", "icon.svg", "sky.svg"):
            self.write(name, "x" * 40_000)
        self.assertEqual(len(website.check_weight(self.dir)), 1)

    def test_an_address_that_was_published(self):
        self.write("en/a.html", "a")
        listed = self.write("list.txt", "en/a.html\nen/gone.html\nen/old.html -> en/a.html\nen/lost.html -> en/b.html\n")
        found = website.keep_addresses(self.dir, listed)
        self.assertEqual(["en/gone.html" in found[0], "en/lost.html" in found[1], len(found)], [True, True, 2])
        self.assertIn('url=../en/a.html"', (self.dir / "en/old.html").read_text(encoding="utf-8"))

    def test_the_pages_of_a_release_enter_the_list_once(self):
        self.write("out/en/b.html", "b")
        self.write("out/en/old.html", "moved")
        listed = self.write("list.txt", "en/old.html -> en/b.html\n")
        self.assertEqual([website.add_addresses(self.dir / "out", listed) for _ in range(2)], [1, 0])
        self.assertEqual(listed.read_text(encoding="utf-8"), "en/b.html\nen/old.html -> en/b.html\n")

    def test_a_name_without_a_value(self):
        with self.assertRaises(website.SiteError):
            website.fill("{{nothing}}", {})


if __name__ == "__main__":
    unittest.main()
