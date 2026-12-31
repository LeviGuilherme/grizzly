"""Tests of what check_highlighting.py reads from Appendix A: the first column
of the tables of two of its sections, found by their headings. Each runs on a
small appendix in a temporary folder; the last one reads the book itself."""
import contextlib
import io
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_highlighting  # noqa: E402

APPENDIX = """# Apêndice A: palavras e tipos

## Funções que fazem parte da linguagem{functions}

| Função | O que faz |
| --- | --- |
| `wrap(x)`, `sat(x)` | Fazem a conta de outro jeito. |
| `panic(msg)` | Para o programa. |

## Tipos básicos{types}

| Tipo | O que guarda |
| --- | --- |
| `u8`, `u16` | Inteiros sem sinal. |
| `bool` | `true` ou `false`. |

## Formas de tipo

| Forma | O que é |
| --- | --- |
| `slice` | Outra tabela, que não entra. |
"""


class TheSectionsOfAppendixA(unittest.TestCase):
    def words(self, text):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        appendix = Path(folder.name) / "ap-a-palavras.md"
        appendix.write_text(text, encoding="utf-8")
        self.addCleanup(setattr, check_highlighting, "APPENDIX", check_highlighting.APPENDIX)
        check_highlighting.APPENDIX = appendix
        return check_highlighting.language_words()

    def test_the_first_column_of_each_section(self):
        _, types, functions = self.words(APPENDIX.format(functions="", types=""))
        self.assertEqual(types, {"u8", "u16", "bool", "void"})
        self.assertEqual(functions, {"wrap", "sat", "panic"})

    def test_a_heading_with_a_fixed_id(self):
        _, types, functions = self.words(APPENDIX.format(functions=" {#funcoes}", types=" {#tipos-basicos}"))
        self.assertEqual(types, {"u8", "u16", "bool", "void"})
        self.assertEqual(functions, {"wrap", "sat", "panic"})

    def test_a_section_that_is_missing_is_said(self):
        text = APPENDIX.format(functions="", types="").replace("## Tipos básicos", "## Os tipos")
        out = io.StringIO()
        with contextlib.redirect_stderr(out), self.assertRaises(SystemExit) as raised:
            self.words(text)
        self.assertEqual(str(raised.exception), 'error: ap-a-palavras.md has no section "Tipos básicos"')

    def test_a_heading_that_only_starts_with_the_title_is_another_section(self):
        text = APPENDIX.format(functions="", types="").replace("## Tipos básicos", "## Tipos básicos e outros")
        with self.assertRaises(SystemExit):
            self.words(text)


class TheBookItself(unittest.TestCase):
    def test_the_words_of_the_language_are_read(self):
        keywords, types, functions = check_highlighting.language_words()
        self.assertIn("switch", keywords)
        self.assertIn("u8", types)
        self.assertIn("wrap", functions)


if __name__ == "__main__":
    unittest.main()
