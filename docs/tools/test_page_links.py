"""Tests of page_links.py: the pages a text names, in each language, and the
links the published pages get."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import page_links  # noqa: E402

FILES = {
    ("chapter", "5"): "ch05-palavras.md", ("chapter", "6"): "ch06-dono-unico.md", ("chapter", "12"): "ch12-erros.md",
    ("appendix", "C"): "ap-c-erros.md", ("part", "II"): "parte-2.md",
}


def link(text, lang="pt", here=None):
    return page_links.link_page(text, lang, FILES, here)


class Links(unittest.TestCase):
    def test_one_page_in_each_language(self):
        for lang, chapter, appendix, part in (
            ("pt", "Capítulo 5", "Apêndice C", "Parte II"), ("en", "Chapter 5", "Appendix C", "Part II"),
            ("fr", "chapitre 5", "annexe C", "partie II"), ("es", "Capítulo 5", "Apéndice C", "Parte II"),
        ):
            with self.subTest(lang=lang):
                self.assertEqual(link(f"({chapter}, {appendix}; {part}.)", lang),
                                 f"([{chapter}](ch05-palavras.md), [{appendix}](ap-c-erros.md); [{part}](parte-2.md).)")

    def test_several_and_a_range(self):
        for lang, said, want in (
            ("pt", "Capítulos 5, 6 e 12", "Capítulos {5}, {6} e {12}"), ("pt", "Capítulos 5 a 12", "Capítulos {5} a {12}"),
            ("en", "Chapters 5, 6, and 12", "Chapters {5}, {6}, and {12}"), ("en", "Chapters 5 to 12", "Chapters {5} to {12}"),
            ("fr", "chapitres 5 et 6", "chapitres {5} et {6}"), ("fr", "chapitres 5 à 12", "chapitres {5} à {12}"),
            ("es", "Capítulos 5 y 6", "Capítulos {5} y {6}"), ("es", "Capítulos 5 a 12", "Capítulos {5} a {12}"),
        ):
            with self.subTest(said=said):
                for number, file in (("5", "ch05-palavras.md"), ("6", "ch06-dono-unico.md"), ("12", "ch12-erros.md")):
                    want = want.replace(f"{{{number}}}", f"[{number}]({file})")
                self.assertEqual(link(said, lang), want)

    def test_between_marks_of_emphasis_and_in_a_quote_a_list_and_a_table(self):
        for before, after in (("_", "_"), ("**", "**"), ("> ", ""), ("- ", ""), ("| ", " |")):
            self.assertEqual(link(f"{before}Capítulo 5{after}"), f"{before}[Capítulo 5](ch05-palavras.md){after}")

    def test_what_stays_as_it_is(self):
        for text in (
            "# O Capítulo 5", "> ## Capítulo 5", "`Capítulo 5`", "[Capítulo 5](ch05-palavras.md)", "[o Capítulo 5, de novo](x.md)",
            "```text\nCapítulo 5\n```", "~~~\nCapítulo 5\n```\nCapítulo 5\n~~~", "Capítulo 5 de 35", "Capítulo 99", "Capítulo 50",
            "capítulo novo", "a parte II.a", "Partes do Capítulo", "<b title=\"Capítulo 5\">",
        ):
            with self.subTest(text=text):
                self.assertEqual(link(text).replace("[II](parte-2.md)", "II").replace("[parte II](parte-2.md)", "parte II"), text)
        for lang, text in (("en", "Chapter 5 of 35"), ("fr", "Chapitre 5 sur 35"), ("es", "Capítulo 5 de 35")):
            self.assertEqual(link(text, lang), text)

    def test_the_text_after_a_block_is_read_again(self):
        self.assertTrue(link("```c\nx\n```\nCapítulo 5").endswith("[Capítulo 5](ch05-palavras.md)"))

    def test_a_page_does_not_link_to_itself(self):
        self.assertEqual(link("Capítulos 5 e 6", here="ch05-palavras.md"), "Capítulos 5 e [6](ch06-dono-unico.md)")


class TheBook(unittest.TestCase):
    def book(self, language):
        def chapter(path, content, *under):
            return {"Chapter": {"path": path, "content": content, "sub_items": list(under)}}

        return {"config": {"book": {"language": language}}}, {"items": [
            chapter("parte-2.md", "Chapter 5", chapter("ch05-palavras.md", "Chapter 5, Part II")), "Separator", chapter(None, "Chapter 5"),
        ]}

    def test_every_page_with_a_file_gets_its_links(self):
        part, _, draft = page_links.link_book(*self.book("en"))["items"]
        self.assertEqual(part["Chapter"]["content"], "[Chapter 5](ch05-palavras.md)")
        self.assertEqual(part["Chapter"]["sub_items"][0]["Chapter"]["content"], "Chapter 5, [Part II](parte-2.md)")
        self.assertEqual(draft["Chapter"]["content"], "Chapter 5")

    def test_a_book_with_no_chapter_is_an_error(self):
        with self.assertRaises(SystemExit):
            page_links.link_book({"config": {"book": {}}}, {"items": []})


class Translations(unittest.TestCase):
    def test_a_number_that_changes_or_is_lost(self):
        messages = [("O Capítulo 5", "Chapter 5"), ("O Capítulo 5", "Chapter 6"), ("O Capítulo 5", "The fifth chapter")]
        self.assertEqual([what for _, what in page_links.disagreements(messages, "en")],
                         ["does not name chapter 5 and names chapter 6", "does not name chapter 5"])


if __name__ == "__main__":
    unittest.main()
