"""Tests of what skill.py reads from the book: the chapters of the table of
contents, the summary of a chapter and a heading with a fixed id. Each runs
on a small book in a temporary folder, with no catalog; the last one reads
the book itself."""
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import skill  # noqa: E402

SUMMARY = """# Sumário

[Introdução](introducao.md)

- [Parte I: O começo](parte-1.md)
  - [1. Olá, mundo](ch01-hello.md)
  - [2. Enums, `switch` e opcionais](ch02-enums.md)
- [Parte II: Memória e tipos](parte-2.md)
  - [3. Uma fila circular](ch03-ring.md)

---

[Apêndice A: palavras e tipos](ap-a-palavras.md)
"""
CHAPTER = """# Enums, `switch` e opcionais

Texto.

## Resumo{id}

Neste capítulo você viu:

- Um `enum` é um tipo.
- Uma linha longa,
  que continua.

Um parágrafo depois da lista.

## O que vem depois

- Outra lista.
"""
ITEMS = ["- Um `enum` é um tipo.", "- Uma linha longa,", "  que continua."]


class SmallBook(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.src = Path(folder.name)
        self.write("SUMMARY.md", SUMMARY)
        book = skill.BOOK
        self.addCleanup(setattr, skill, "BOOK", book)
        skill.BOOK = str(self.src)

    def write(self, name, text):
        (self.src / name).write_text(text, encoding="utf-8")

    def english(self, catalog):
        """A book with this catalog and no strings of programs."""
        return skill.Book(catalog)


class TheTableOfContents(SmallBook):
    def test_a_chapter_is_read_under_its_part_without_its_number(self):
        self.assertEqual(skill.chapters(), [
            (1, "ch01-hello.md", "Olá, mundo"),
            (2, "ch02-enums.md", "Enums, `switch` e opcionais"),
            (3, "ch03-ring.md", "Uma fila circular"),
        ])

    def test_a_chapter_outside_a_part_and_without_a_number_is_read_too(self):
        self.write("SUMMARY.md", "# Sumário\n\n- [Olá, mundo](ch01-hello.md)\n- [Enums](ch02-enums.md)\n")
        self.assertEqual(skill.chapters(), [(1, "ch01-hello.md", "Olá, mundo"), (2, "ch02-enums.md", "Enums")])

    def test_a_table_of_contents_with_no_chapter_is_a_problem(self):
        self.write("SUMMARY.md", "# Sumário\n\n[Introdução](introducao.md)\n- [Parte I: O começo](parte-1.md)\n")
        with self.assertRaises(skill.Missing) as raised:
            skill.chapters()
        self.assertEqual(str(raised.exception), "SUMMARY.md: no chapter is listed")


class TheSummaryOfAChapter(SmallBook):
    def test_the_list_under_the_heading(self):
        self.write("ch02-enums.md", CHAPTER.format(id=""))
        self.assertEqual(skill.summary_of("ch02-enums.md"), ITEMS)

    def test_the_list_under_a_heading_with_a_fixed_id(self):
        self.write("ch02-enums.md", CHAPTER.format(id=" {#resumo}"))
        self.assertEqual(skill.summary_of("ch02-enums.md"), ITEMS)

    def test_a_chapter_without_a_summary_has_none(self):
        self.write("ch01-hello.md", "# Olá, mundo\n\nTexto.\n\n## O que você fez\n\n- Um programa.\n")
        self.assertIsNone(skill.summary_of("ch01-hello.md"))

    def test_the_summaries_name_each_chapter_that_has_one(self):
        self.write("ch01-hello.md", "# Olá, mundo\n\nTexto.\n")
        self.write("ch02-enums.md", CHAPTER.format(id=" {#resumo}"))
        self.write("ch03-ring.md", "# Uma fila circular\n\nTexto.\n")
        book = self.english({
            "Enums, `switch` e opcionais": "Enums, `switch` and optionals",
            "Um `enum` é um tipo.": "An `enum` is a type.",
            "Uma linha longa,": "A long line,",
            "que continua.": "that goes on.",
        })
        text = skill.summaries(book)
        self.assertIn("## Chapter 2: Enums, `switch` and optionals\n\n- An `enum` is a type.\n", text)
        self.assertNotIn("## Chapter 1", text)
        self.assertNotIn("## Chapter 3", text)


class AHeadingWithAFixedId(SmallBook):
    def test_the_text_is_translated_and_the_id_stays(self):
        book = self.english({"Enums": "Enumerations", "Texto.": "Text.", "Variantes com dados": "Variants with data"})
        page = "# Enums {#enums}\n\nTexto.\n\n### Variantes com dados {#dados}\n\nTexto.\n"
        self.assertEqual(book.page("ch02-enums.md", page.split("\n")),
                         "# Enumerations {#enums}\n\nText.\n\n### Variants with data {#dados}\n\nText.\n")

    def test_braces_in_a_line_that_is_not_a_heading_are_its_text(self):
        book = self.english({"Um valor {#x}": "A value {#x}"})
        self.assertEqual(book.page("ch02-enums.md", ["- Um valor {#x}"]), "- A value {#x}\n")

    def test_a_heading_with_no_english_is_named_without_its_id(self):
        book = self.english({})
        with self.assertRaises(skill.Missing) as raised:
            book.page("ch02-enums.md", ["## Opcionais {#opcionais}"])
        self.assertEqual(str(raised.exception), "ch02-enums.md: no English for: Opcionais")


class TheBoxUnderTheTitle(unittest.TestCase):
    TEXT = ["", "Um texto.", "", "> Uma citação."]

    def test_the_box_is_left_out(self):
        box = ["> **Onde estamos** · Capítulo 1", ">", "> **Depois.** Nada."]
        self.assertEqual(skill.without_box(["# Título", ""] + box + self.TEXT), ["# Título", ""] + self.TEXT[1:])

    def test_a_page_with_no_box_stays_as_it_is(self):
        self.assertEqual(skill.without_box(["# Título"] + self.TEXT), ["# Título"] + self.TEXT)

    def test_another_quote_under_the_title_stays(self):
        self.assertEqual(skill.without_box(["# Título", "", "> Uma citação."]), ["# Título", "", "> Uma citação."])


class TheBookItself(unittest.TestCase):
    def test_every_chapter_with_a_summary_is_read(self):
        src = Path(skill.BOOK)
        with_summary = sorted(
            int(page.name[2:4]) for page in src.glob("ch*.md")
            if any(line.startswith("## Resumo") for line in page.read_text(encoding="utf-8").split("\n"))
        )
        self.assertTrue(with_summary)
        read = [number for number, page, _ in skill.chapters() if skill.summary_of(page)]
        self.assertEqual(read, with_summary)


if __name__ == "__main__":
    unittest.main()
