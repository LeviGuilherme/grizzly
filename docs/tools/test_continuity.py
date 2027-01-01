"""Tests of continuity.py: each problem it reports is provoked on a small book
written in a temporary folder, with no network and without mdBook."""
import contextlib
import io
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import continuity  # noqa: E402

SUMMARY = """# Sumário

[O projeto do livro](projeto.md)

- [Parte I: O começo](parte-1.md)
  - [1. Um comando](ch01-comando.md)
  - [2. Enums](ch02-enums.md)
  - [3. O servidor](ch03-servidor.md)

[Glossário](glossario.md)
"""

PRACTICE = """# Um comando

> **Onde estamos** · [Parte I: O começo](parte-1.md) · Capítulo 1 de 3 · prática
>
> **O projeto até aqui.** Nada ainda.
>
> **Neste capítulo.** O aparelho passa a entender comandos.
>
> **Depois.** O [Capítulo 2](ch02-enums.md) explica o `enum`, e o [Capítulo 3](ch03-servidor.md) leva os comandos a um servidor.
>
> **Termos.** O *aparelho* é o programa `probe`.

O aparelho lê um comando e liga a saída de sinal, um pino que pulsa. Veja a seção [O laço](#laco).

## O laço {#laco}

```c,grizzly
import std.io;

void main() {
    io.println("ok");
}
```

```console
$ grizzly run probe.grz
ok
```
"""

CONCEPT = """# Enums

> **Onde estamos** · [Parte I: O começo](parte-1.md) · Capítulo 2 de 3 · conceito
>
> **Explica a prática.** O [Capítulo 1](ch01-comando.md), em que o programa passou a entender comandos.
>
> **Você precisa de:** o [Capítulo 1](ch01-comando.md).
>
> **Neste capítulo.** O `enum` e as variantes.
>
> **Depois.** O [Capítulo 3](ch03-servidor.md) usa um `enum`.

Cada possibilidade se chama **variante**.

**Não compila**

```c,grizzly
    Mode mode = 7;
```

```console
error[E0201]: expected `Mode`, found `i32`
 --> mode.grz:4:17
```

**Gera trap**

```c,grizzly
import std.io;

void main() {
    u8 level = 255;
    level += 1;
    io.println("{level}");
}
```

```console
$ grizzly run level.grz
trap: overflow at level.grz:5
```
"""

# Not revised: it has its box, and its links, its programs and a retired word
# the sheet says is waiting are no problem.
OLDER = """# O servidor

> **Onde estamos** · [Parte I: O começo](parte-1.md) · Capítulo 3 de 3 · prática
>
> **O projeto até aqui.** O [Capítulo 1](ch01-comando.md) lê comandos.
>
> **Neste capítulo.** Um servidor. Ele é um estudo.
>
> **Depois.** O livro termina.

O instrumento do Capítulo 1 ganha um servidor, com um registrador.

```c,grizzly
void main() {
    io.println("sem import");
}
```

**Não compila**

```c,grizzly
    u8 x = 300;
```
"""

PART = """# Parte I: O começo

*Capítulos 1 a 3 · fase do projeto: o começo*

## Termos desta parte

| Termo | O que quer dizer | Onde é explicado |
| --- | --- | --- |
| **saída de sinal** | Um pino que pulsa. | [Capítulo 1](ch01-comando.md) |
| **variante** | Cada possibilidade de um `enum`. | [Capítulo 2](ch02-enums.md) |
| **registrador** | Uma posição de memória do chip. | [Capítulo 3](ch03-servidor.md) |
"""

GLOSSARY = """# Glossário

## O projeto {#projeto}

<div class="glossary">

| Termo | O que quer dizer | Onde é explicado |
| --- | --- | --- |
| **aparelho** | O programa `probe`. | [O projeto do livro](projeto.md#caminho) |
| **saída de sinal** | Um pino que pulsa. | [Capítulo 1](ch01-comando.md) |

</div>

## A linguagem {#linguagem}

<div class="glossary">

| Termo | O que quer dizer | Onde é explicado |
| --- | --- | --- |
| **registrador** | Uma posição de memória do chip. | [Capítulo 3](ch03-servidor.md) |
| **variante** | Cada possibilidade de um `enum`. | [Capítulo 2](ch02-enums.md) |

</div>
"""

PROJECT = """# O projeto do livro

## O caminho {#caminho}

| Capítulo | Peça | O que a prática escreve | O código segue? |
| --- | --- | --- | --- |
| [1](ch01-comando.md) | Aparelho | `probe.grz`: os comandos | Sim, até o [Capítulo 3](ch03-servidor.md) |
| [3](ch03-servidor.md) | Aparelho | `server`: o servidor de comandos | Estudo |

## Os comandos {#comandos}

| Capítulos | O que o aparelho faz | Comandos |
| --- | --- | --- |
| [1](ch01-comando.md) | Controla a saída de sinal | `on` e `off` |
"""

SHEET = """pages = ["projeto.md", "parte-1.md", "glossario.md"]
ordinary = ["comando"]

[retired]
janela = { now = "slice" }
instrumento = { now = "aparelho", shown_in = ["glossario.md"], waiting = ["ch03-servidor.md"] }

[chapters.1]
kind = "practice"
presents = ["saída de sinal"]
programs = [{ name = "probe.grz", piece = "aparelho", goes_to = 3 }]
commands = ["on", "off"]
promises = [{ chapter = 2, what = "explains the enum of the practice" }]
revised = true

[chapters.2]
kind = "concept"
assumes = [1]
presents = ["variante"]
revised = true

[chapters.3]
kind = "practice"
assumes = [1]
presents = ["registrador"]
programs = [{ name = "server", piece = "aparelho", study = true }]
"""

PAGES = {
    "SUMMARY.md": SUMMARY,
    "ch01-comando.md": PRACTICE,
    "ch02-enums.md": CONCEPT,
    "ch03-servidor.md": OLDER,
    "parte-1.md": PART,
    "glossario.md": GLOSSARY,
    "projeto.md": PROJECT,
}


class Small(unittest.TestCase):
    """A small book in a temporary folder: `self.check()` returns the lines the
    check prints for it."""

    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.docs = Path(self.folder.name) / "docs"
        (self.docs / "src").mkdir(parents=True)
        self.pages = dict(PAGES)
        self.sheet = SHEET

    def swap(self, page, old, new):
        self.assertIn(old, self.pages[page])
        self.pages[page] = self.pages[page].replace(old, new)

    def swap_sheet(self, old, new):
        self.assertIn(old, self.sheet)
        self.sheet = self.sheet.replace(old, new)

    def write(self):
        for name, text in self.pages.items():
            (self.docs / "src" / name).write_text(text, encoding="utf-8")
        (self.docs / "continuity.toml").write_text(self.sheet, encoding="utf-8")

    def check(self):
        self.write()
        return [str(problem) for problem in continuity.check(self.docs)]

    def run_command(self, *args):
        """The exit code and the output of the command on the small book."""
        self.write()
        return self.run_command_as_written(*args)

    def run_command_as_written(self, *args):
        """The same, on the files as they are in the folder."""
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            code = continuity.main([*args, "--docs", str(self.docs)])
        return code, out.getvalue()

    def assertProblem(self, text, where=None):
        found = self.check()
        matching = [line for line in found if text in line and (where is None or line.startswith(where))]
        self.assertTrue(matching, f"no problem with {text!r} at {where!r} in:\n" + "\n".join(found))
        return found


class GoodBook(Small):
    def test_a_book_with_no_problem(self):
        self.assertEqual(self.check(), [])

    def test_a_chapter_not_revised_is_counted_and_is_not_an_error(self):
        self.write()
        book, problems = continuity.load(self.docs)
        self.assertEqual(problems, [])
        self.assertEqual(continuity.not_revised(book), [3])
        code, out = self.run_command("check")
        self.assertEqual(code, 0)
        self.assertIn("2 of 3 chapters are revised; not revised yet, and its links and programs not checked: 3", out)

    def test_the_command_fails_when_there_is_a_problem(self):
        self.swap("ch01-comando.md", "> **Depois.**", "> **Mais tarde.**")
        code, out = self.run_command("check")
        self.assertEqual(code, 1)
        self.assertIn("docs/src/ch01-comando.md:9: ", out)
        self.assertIn("2 problems", out)

    def test_every_problem_is_reported_in_one_run(self):
        self.swap("ch01-comando.md", "Capítulo 1 de 3", "Capítulo 4 de 3")
        self.swap("ch02-enums.md", "se chama **variante**", "se chama **variante**, como no Capítulo 1")
        found = self.check()
        self.assertEqual(len(found), 2)
        self.assertEqual(found, sorted(found))


class TheSheet(Small):
    def test_a_sheet_that_does_not_parse(self):
        self.sheet = SHEET + "\n[chapters.4\n"
        found = self.check()
        self.assertEqual(len(found), 1)
        self.assertRegex(found[0], r"^docs/continuity\.toml:\d+: the sheet does not parse: ")

    def test_a_sheet_that_is_missing(self):
        self.write()
        (self.docs / "continuity.toml").unlink()
        found = [str(problem) for problem in continuity.check(self.docs)]
        self.assertEqual(found, ["docs/continuity.toml:1: the sheet is missing"])

    def test_a_key_that_names_no_chapter(self):
        self.sheet = SHEET + '\n[chapters.9]\nkind = "practice"\n'
        self.assertProblem("[chapters.9] names no chapter of the table of contents", "docs/continuity.toml:")

    def test_a_chapter_without_an_entry(self):
        self.sheet = SHEET[: SHEET.index("[chapters.3]")]
        self.swap("projeto.md", "| [3](ch03-servidor.md) | Aparelho | `server`: o servidor de comandos | Estudo |\n", "")
        self.swap("parte-1.md", "| **registrador** | Uma posição de memória do chip. | [Capítulo 3](ch03-servidor.md) |\n", "")
        self.swap("glossario.md", "| **registrador** | Uma posição de memória do chip. | [Capítulo 3](ch03-servidor.md) |\n", "")
        self.swap_sheet("goes_to = 3", "study = true")
        self.swap("projeto.md", "Sim, até o [Capítulo 3](ch03-servidor.md)", "Estudo")
        self.assertProblem("Chapter 3 has no entry in the sheet", "docs/src/SUMMARY.md:8:")

    def test_a_key_that_is_a_number_written_another_way(self):
        # The number of a chapter is written as the table of contents counts it: 3, never 03.
        self.swap_sheet("[chapters.3]", "[chapters.03]")
        found = self.assertProblem("[chapters.03] names no chapter of the table of contents", "docs/continuity.toml:22:")
        self.assertIn("docs/src/SUMMARY.md:8: Chapter 3 has no entry in the sheet", found)

    def test_a_key_that_is_a_digit_and_no_number(self):
        self.sheet = SHEET + '\n[chapters."²"]\nkind = "practice"\n'
        self.assertEqual(self.check(), ["docs/continuity.toml:28: [chapters.²] names no chapter of the table of contents"])

    def test_a_key_that_is_a_pattern(self):
        # A key is looked for in the sheet as it is written, never as a pattern.
        self.sheet = SHEET + '\n[chapters."("]\nkind = "practice"\n'
        self.assertEqual(self.check(), ["docs/continuity.toml:28: [chapters.(] names no chapter of the table of contents"])
        self.sheet = SHEET.replace("[retired]\n", '[retired]\n"a(b" = { now = "slice", since = 3 }\n')
        self.assertEqual(self.check(), ["docs/continuity.toml:5: [retired] a(b: since is not a key of a word the book retired"])

    def test_a_word_with_forms_that_is_a_pattern(self):
        self.sheet = SHEET.replace("[retired]\n", '[forms]\n"c++" = ["cpp"]\n\n[retired]\n')
        self.swap_sheet('presents = ["variante"]', 'presents = ["variante", "c++"]')
        row = "| **c++** | Outra linguagem. | [Capítulo 2](ch02-enums.md) |\n"
        self.swap("parte-1.md", "| **registrador** |", row + "| **registrador** |")
        self.swap("glossario.md", "| **variante** |", row + "| **variante** |")
        self.assertEqual(self.check(), [])
        self.swap("ch01-comando.md", "um pino que pulsa.", "um pino que pulsa. Em cpp seria igual.")
        self.assertProblem('"c++" is used before Chapter 2, which presents it', "docs/src/ch01-comando.md:13:")

    def test_a_sheet_that_is_not_written_in_utf_8(self):
        self.write()
        (self.docs / "continuity.toml").write_bytes(SHEET.replace("explains", "explica a saída").encode("latin-1"))
        found = [str(problem) for problem in continuity.check(self.docs)]
        self.assertEqual(found, ["docs/continuity.toml:1: the sheet is not written in UTF-8"])

    def test_a_page_that_is_not_written_in_utf_8(self):
        self.write()
        (self.docs / "src" / "ch01-comando.md").write_bytes(PRACTICE.encode("latin-1"))
        (self.docs / "src" / "SUMMARY.md").write_bytes(SUMMARY.encode("latin-1"))
        found = [str(problem) for problem in continuity.check(self.docs)]
        self.assertEqual(found, ["docs/src/SUMMARY.md:1: the page is not written in UTF-8",
                                 "docs/src/ch01-comando.md:1: the page is not written in UTF-8"])
        code, out = self.run_command_as_written("check")
        self.assertEqual(code, 1)
        self.assertNotIn("Traceback", out)

    def test_a_key_that_is_not_of_a_promise(self):
        self.swap_sheet('what = "explains the enum of the practice" }', 'what = "explains the enum of the practice", when = "soon" }')
        self.assertProblem("[chapters.1]: when is not a key of a promise", "docs/continuity.toml:")

    def test_a_key_the_sheet_does_not_have(self):
        self.swap_sheet('kind = "concept"', 'kind = "concept"\ncolour = "blue"')
        self.assertProblem("[chapters.2]: colour is not a key of a chapter", "docs/continuity.toml:")

    def test_a_kind_that_does_not_exist(self):
        self.swap_sheet('kind = "concept"', 'kind = "theory"')
        self.assertProblem('[chapters.2]: kind is "theory"', "docs/continuity.toml:")

    def test_a_chapter_assumes_a_later_one(self):
        self.swap_sheet('kind = "concept"\nassumes = [1]', 'kind = "concept"\nassumes = [3]')
        self.assertProblem("[chapters.2]: assumes Chapter 3, which does not come before it", "docs/continuity.toml:")

    def test_a_promise_about_an_earlier_chapter(self):
        self.swap_sheet("{ chapter = 2, what", "{ chapter = 1, what")
        self.assertProblem("[chapters.1]: promises something of Chapter 1, which does not come after it", "docs/continuity.toml:")

    def test_a_term_presented_by_two_chapters(self):
        self.swap_sheet('presents = ["variante"]', 'presents = ["variante", "saída de sinal"]')
        self.assertProblem('"saída de sinal" is presented by Chapter 1 and by Chapter 2', "docs/continuity.toml:")

    def test_a_revised_page_that_is_missing(self):
        self.swap_sheet('"glossario.md"]\nordinary', '"glossario.md", "apendice.md"]\nordinary')
        self.assertProblem("pages: apendice.md is not a page of the book", "docs/continuity.toml:")

    def test_a_key_that_is_not_of_the_sheet(self):
        self.sheet = 'colour = "blue"\n' + SHEET
        self.assertProblem("colour is not a key of the sheet", "docs/continuity.toml:1:")

    def test_a_retired_word_shown_in_a_page_that_is_missing(self):
        self.swap_sheet('shown_in = ["glossario.md"]', 'shown_in = ["notas.md"]')
        self.assertProblem("[retired] instrumento: notas.md is not a page of the book", "docs/continuity.toml:6:")

    def test_a_retired_word_waiting_in_a_page_that_is_missing(self):
        self.swap_sheet('waiting = ["ch03-servidor.md"]', 'waiting = ["ch03-servidor.md", "ch09-fim.md"]')
        self.assertProblem("[retired] instrumento: ch09-fim.md is not a page of the book", "docs/continuity.toml:6:")

    def test_a_key_that_is_not_of_a_retired_word(self):
        self.swap_sheet('janela = { now = "slice" }', 'janela = { now = "slice", since = 3 }')
        self.assertProblem("[retired] janela: since is not a key of a word the book retired", "docs/continuity.toml:5:")

    def test_a_key_that_is_not_of_a_program(self):
        self.swap_sheet("goes_to = 3 }", 'goes_to = 3, colour = "blue" }')
        self.assertProblem("[chapters.1]: colour is not a key of a program", "docs/continuity.toml:")

    def test_a_piece_that_is_not_of_the_project(self):
        self.swap_sheet('piece = "aparelho", goes_to = 3', 'piece = "placa", goes_to = 3')
        self.assertProblem('[chapters.1]: the piece of probe.grz is "placa"; the pieces are aparelho, protocolo, condutor',
                           "docs/continuity.toml:")

    def test_code_that_goes_to_an_earlier_chapter(self):
        self.swap_sheet('piece = "aparelho", study = true', 'piece = "aparelho", goes_to = 1')
        self.assertProblem("[chapters.3]: the code of server goes to Chapter 1, which does not come after it",
                           "docs/continuity.toml:")


RETIRED = '[retired]\njanela = { now = "slice" }\ninstrumento = { now = "aparelho", shown_in = ["glossario.md"], waiting = ["ch03-servidor.md"] }\n'
PROMISES = 'promises = [{ chapter = 2, what = "explains the enum of the practice" }]'
PROBE = 'programs = [{ name = "probe.grz", piece = "aparelho", goes_to = 3 }]'
SERVER = 'programs = [{ name = "server", piece = "aparelho", study = true }]'
# What a sheet holds in the place of what the checks read: (what is there,
# what takes its place, the problem). With None, the sheet is the second text.
OTHER_FORMS = [
    ('pages = ["projeto.md", "parte-1.md", "glossario.md"]', 'pages = "projeto.md"', "pages is not a list of names of pages"),
    ('ordinary = ["comando"]', 'ordinary = "comando"', "ordinary is not a list of words"),
    (RETIRED, 'forms = ["registros"]\n\n' + RETIRED, "forms is not a table of the forms of each word"),
    (RETIRED, '[forms]\nregistrador = "registros"\n\n' + RETIRED, "[forms] registrador: not a list of the forms of the word"),
    (RETIRED, 'retired = ["janela"]\n', "retired is not a table of words"),
    ('janela = { now = "slice" }', "janela = { }", "[retired] janela: it does not say what the book says now (now)"),
    ('janela = { now = "slice" }', 'janela = "slice"', "[retired] janela: it does not say what the book says now (now)"),
    ('shown_in = ["glossario.md"]', 'shown_in = "glossario.md"', "[retired] instrumento: shown_in is not a list of names of pages"),
    ('waiting = ["ch03-servidor.md"]', 'waiting = "ch03-servidor.md"', "[retired] instrumento: waiting is not a list of names of pages"),
    (None, "chapters = 3\n", "chapters is not a table of chapters"),
    (None, "[chapters]\n1 = 5\n", "[chapters.1] is not a table"),
    ('kind = "concept"', 'kind = ["concept"]', "[chapters.2]: kind is not a word"),
    ('presents = ["variante"]\nrevised = true', 'presents = ["variante"]\nrevised = "true"', "[chapters.2]: revised is not true or false"),
    ('assumes = [1]\npresents = ["variante"]', 'assumes = 1\npresents = ["variante"]', "[chapters.2]: assumes is not a list of numbers of chapters"),
    ('assumes = [1]\npresents = ["variante"]', 'assumes = [true]\npresents = ["variante"]', "[chapters.2]: assumes is not a list of numbers of chapters"),
    ('presents = ["variante"]', "presents = [7]", "[chapters.2]: presents is not a list of terms"),
    ('commands = ["on", "off"]', 'commands = "on"', "[chapters.1]: commands is not a list of commands"),
    ('commands = ["on", "off"]', 'commands = ["on", "off"]\nother_senses = "registrador"', "[chapters.1]: other_senses is not a list of words"),
    (SERVER, 'programs = "server"', "[chapters.3]: programs is not a list of programs"),
    (SERVER, 'programs = ["server"]', "[chapters.3]: a program has no name"),
    (PROBE, 'programs = [{ piece = "aparelho", goes_to = 3 }]', "[chapters.1]: a program has no name"),
    (SERVER, 'programs = [{ name = "server", piece = 3, study = true }]', "[chapters.3]: the piece of server is not a word"),
    (SERVER, 'programs = [{ name = "server", piece = "aparelho", study = "yes" }]', "[chapters.3]: study of server is not true or false"),
    (PROMISES, 'promises = "soon"', "[chapters.1]: promises is not a list of promises"),
    (PROMISES, 'promises = ["soon"]', "[chapters.1]: a promise does not say of which chapter (chapter)"),
    (PROMISES, 'promises = [{ what = "explains the enum of the practice" }]', "[chapters.1]: a promise does not say of which chapter (chapter)"),
    (PROMISES, "promises = [{ chapter = 2 }]", "[chapters.1]: the promise of Chapter 2 does not say what"),
    (PROMISES, 'promises = [{ chapter = 2, what = "" }]', "[chapters.1]: the promise of Chapter 2 does not say what"),
    (PROMISES, 'promises = [{ chapter = 2, what = "  " }]', "[chapters.1]: the promise of Chapter 2 does not say what"),
    (PROMISES, 'promises = [{ chapter = "2", what = "explains the enum" }]', "[chapters.1]: a promise does not say of which chapter (chapter)"),
    # A number written as a text, and a word with no letters.
    (PROBE, 'programs = [{ name = "probe.grz", piece = "aparelho", goes_to = "3" }]',
     "[chapters.1]: goes_to of probe.grz is not the number of a chapter"),
    (PROBE, 'programs = [{ name = "", piece = "aparelho", goes_to = 3 }]', "[chapters.1]: a program has no name"),
    ('ordinary = ["comando"]', 'ordinary = ["comando", ""]', "ordinary is not a list of words"),
    ('presents = ["variante"]', 'presents = ["variante", " "]', "[chapters.2]: presents is not a list of terms"),
    (RETIRED, '[forms]\nregistrador = ["registros", ""]\n\n' + RETIRED, "[forms] registrador: not a list of the forms of the word"),
    (RETIRED, '[forms]\n"" = ["registros"]\n\n' + RETIRED, "[forms] has a word with no letters"),
    (RETIRED, RETIRED + '" " = { now = "slice" }\n', "[retired] has a word with no letters"),
    ('janela = { now = "slice" }', 'janela = { now = " " }', "[retired] janela: it does not say what the book says now (now)"),
    # A word that is a pattern is looked for as it is written.
    (RETIRED, '[forms]\n"c++" = "cpp"\n\n' + RETIRED, "[forms] c++: not a list of the forms of the word"),
    (RETIRED, RETIRED + '"a(b" = { }\n', "[retired] a(b: it does not say what the book says now (now)"),
    (None, '[chapters]\n"(" = 5\n', "[chapters.(] is not a table"),
]


class TheFormOfTheSheet(Small):
    """A sheet that holds something else where the checks read a list, a
    table or a name is a problem of the sheet, never a failure of the tool,
    and nothing else is compared with it."""

    def test_a_sheet_of_another_form_is_a_problem_and_is_not_read_further(self):
        for old, new, problem in OTHER_FORMS:
            with self.subTest(new=new):
                self.sheet = SHEET
                if old is None:
                    self.sheet = new
                else:
                    self.swap_sheet(old, new)
                found = self.check()
                self.assertTrue(any(line.endswith(": " + problem) for line in found), found)
                self.assertEqual([line for line in found if not line.startswith("docs/continuity.toml:")], [])

    def test_every_problem_of_the_form_is_reported_in_one_run(self):
        self.swap_sheet('ordinary = ["comando"]', 'ordinary = "comando"')
        self.swap_sheet(PROMISES, "promises = [{ chapter = 2 }]")
        self.swap_sheet(SERVER, 'programs = ["server"]')
        self.assertEqual(len(self.check()), 3)

    def test_the_command_fails_and_counts_no_chapter(self):
        self.swap_sheet(PROBE, 'programs = [{ piece = "aparelho", goes_to = 3 }]')
        code, out = self.run_command("check")
        self.assertEqual(code, 1)
        self.assertIn("[chapters.1]: a program has no name", out)
        self.assertNotIn("chapters are revised", out)
        self.assertNotIn("Traceback", out)

    def test_a_chapter_is_not_shown_from_such_a_sheet(self):
        for old, new, problem in OTHER_FORMS:
            with self.subTest(new=new):
                self.sheet = SHEET
                if old is None:
                    self.sheet = new
                else:
                    self.swap_sheet(old, new)
                code, out = self.run_command("show", "1")
                self.assertEqual(code, 1)
                self.assertIn(problem, out)
                self.assertIn("have to be right before a chapter is shown", out)


class TableOfContents(Small):
    def test_a_chapter_outside_a_part(self):
        self.swap("SUMMARY.md", "  - [2. Enums](ch02-enums.md)\n", "")
        self.swap("SUMMARY.md", "[Glossário]", "[2. Enums](ch02-enums.md)\n[Glossário]")
        self.assertProblem("Chapter 2 is outside a part", "docs/src/SUMMARY.md:9:")

    def test_a_typed_number_that_is_not_the_number_of_the_file(self):
        self.swap("SUMMARY.md", "[2. Enums]", "[4. Enums]")
        self.assertProblem("the number typed is 4, and the file is ch02-enums.md", "docs/src/SUMMARY.md:7:")

    def test_a_chapter_without_its_number(self):
        self.swap("SUMMARY.md", "[2. Enums]", "[Enums]")
        self.assertProblem("the title of Chapter 2 does not start with its number", "docs/src/SUMMARY.md:7:")

    def test_a_page_of_the_table_of_contents_that_does_not_exist(self):
        self.swap("SUMMARY.md", "[Glossário](glossario.md)", "[Glossário](glossario.md)\n[Notas](notas.md)")
        self.assertProblem("notas.md does not exist", "docs/src/SUMMARY.md:11:")

    def test_a_table_of_contents_that_is_missing(self):
        del self.pages["SUMMARY.md"]
        self.assertEqual(self.check(), ["docs/src/SUMMARY.md:1: the table of contents is missing"])
        code, out = self.run_command("show", "1")
        self.assertEqual(code, 1)
        self.assertIn("the table of contents is missing", out)


class TheBox(Small):
    def test_a_revised_chapter_without_the_box(self):
        start = PRACTICE.index("> **Onde estamos**")
        end = PRACTICE.index("O aparelho lê")
        self.pages["ch01-comando.md"] = PRACTICE[:start] + PRACTICE[end:]
        self.swap_sheet('ordinary = ["comando"]', 'ordinary = ["comando", "aparelho"]')
        self.assertProblem('the page has no box "Onde estamos" under its title', "docs/src/ch01-comando.md:")

    def test_the_wrong_part(self):
        self.swap("ch02-enums.md", "[Parte I: O começo](parte-1.md)", "[Parte II: Memória](parte-2.md)")
        self.assertProblem('the box names "Parte II: Memória" (parte-2.md), and the chapter is in "Parte I: O começo" (parte-1.md)',
                           "docs/src/ch02-enums.md:3:")

    def test_the_wrong_number(self):
        self.swap("ch02-enums.md", "Capítulo 2 de 3", "Capítulo 5 de 3")
        self.assertProblem("the box says Chapter 5, and this is Chapter 2", "docs/src/ch02-enums.md:3:")

    def test_the_wrong_total(self):
        self.swap("ch02-enums.md", "Capítulo 2 de 3", "Capítulo 2 de 35")
        self.assertProblem("the box says the book has 35 chapters, and it has 3", "docs/src/ch02-enums.md:3:")

    def test_the_wrong_kind(self):
        self.swap("ch02-enums.md", "de 3 · conceito", "de 3 · prática")
        self.assertProblem('the box says "prática", and the sheet says the chapter is a concept ("conceito")',
                           "docs/src/ch02-enums.md:3:")

    def test_a_first_line_that_is_not_of_the_form(self):
        self.swap("ch02-enums.md", "> **Onde estamos** · [Parte I: O começo](parte-1.md) · Capítulo 2 de 3 · conceito",
                  "> **Onde estamos:** Parte I, Capítulo 2")
        self.assertProblem("the first line of the box is not", "docs/src/ch02-enums.md:3:")

    def test_a_line_of_the_form_that_is_missing(self):
        self.swap("ch02-enums.md", "> **Você precisa de:** o [Capítulo 1](ch01-comando.md).\n>\n", "")
        self.assertProblem('the box of a concept lacks the line "Você precisa de:"', "docs/src/ch02-enums.md:3:")

    def test_a_line_that_is_not_of_the_form(self):
        self.swap("ch01-comando.md", "> **Depois.**", "> **A seguir.**")
        found = self.assertProblem('"A seguir." is not a line of the box', "docs/src/ch01-comando.md:9:")
        self.assertTrue(any('lacks the line "Depois."' in line for line in found))

    def test_the_lines_out_of_order(self):
        self.swap("ch01-comando.md", "> **O projeto até aqui.** Nada ainda.\n>\n> **Neste capítulo.** O aparelho passa a entender comandos.",
                  "> **Neste capítulo.** O aparelho passa a entender comandos.\n>\n> **O projeto até aqui.** Nada ainda.")
        self.assertProblem('the line "O projeto até aqui." comes after "Neste capítulo."', "docs/src/ch01-comando.md:")

    def test_a_chapter_not_revised_without_the_box(self):
        start, end = OLDER.index("> **Onde estamos**"), OLDER.index("O instrumento do")
        self.pages["ch03-servidor.md"] = OLDER[:start] + OLDER[end:]
        self.assertProblem('the page has no box "Onde estamos" under its title', "docs/src/ch03-servidor.md:1:")

    def test_a_practice_that_does_not_say_its_program_is_a_study(self):
        self.swap("ch03-servidor.md", " Ele é um estudo.", "")
        self.assertEqual(self.check(), ["docs/src/ch03-servidor.md:3: the sheet has a program that is a study, "
                                        'and the box does not say "é um estudo"'])

    def test_a_practice_that_calls_a_study_a_program_that_goes_on(self):
        self.swap("ch01-comando.md", "Nada ainda.", "O programa é um estudo.")
        self.assertProblem('the box says "é um estudo", and the sheet has no program that is a study', "docs/src/ch01-comando.md:3:")

    def test_a_practice_that_does_not_link_to_where_its_code_goes(self):
        self.swap("ch01-comando.md", ", e o [Capítulo 3](ch03-servidor.md) leva os comandos a um servidor.", ".")
        self.assertEqual(self.check(), ["docs/src/ch01-comando.md:3: the code of `probe.grz` goes to Chapter 3 in the sheet, "
                                        "and the box does not link to it"])


class Terms(Small):
    def test_a_term_used_before_its_chapter(self):
        self.swap("ch01-comando.md", "um pino que pulsa.", "um pino que pulsa. O valor fica num registrador.")
        self.assertProblem('"registrador" is used before Chapter 3, which presents it', "docs/src/ch01-comando.md:13:")

    def test_a_chapter_not_revised_explains_the_words_it_uses(self):
        self.swap("ch03-servidor.md", "com um registrador.", "com um registrador, e o aparelho responde.")
        self.assertProblem('"aparelho" is a word of the project, and the box does not explain it', "docs/src/ch03-servidor.md:11:")

    def test_the_plural_of_a_term_is_the_term(self):
        self.swap("ch01-comando.md", "um pino que pulsa.", "um pino que pulsa. Os valores ficam em registradores.")
        self.assertProblem('"registrador" is used before Chapter 3', "docs/src/ch01-comando.md:13:")

    def test_a_term_with_a_footnote_at_its_first_use(self):
        self.swap("ch01-comando.md", "um pino que pulsa.",
                  "um pino que pulsa. O valor fica num registrador.[^reg]\n\n[^reg]: Uma posição de memória do chip.")
        self.assertEqual(self.check(), [])

    def test_a_term_linked_to_the_glossary_at_its_first_use(self):
        self.swap("ch01-comando.md", "um pino que pulsa.",
                  "um pino que pulsa. O valor fica num [registrador](glossario.md#linguagem).")
        self.assertEqual(self.check(), [])

    def test_a_term_linked_to_the_chapter_that_presents_it(self):
        self.swap("ch01-comando.md", "um pino que pulsa.",
                  "um pino que pulsa. O valor fica num registrador, que o [Capítulo 3](ch03-servidor.md) apresenta.")
        self.assertEqual(self.check(), [])

    def test_a_term_inside_code_is_not_a_use(self):
        self.swap("ch01-comando.md", "um pino que pulsa.", "um pino que pulsa. O campo `registrador` guarda o valor.")
        self.swap("ch01-comando.md", '    io.println("ok");', '    io.println("ok"); // o registrador')
        self.assertEqual(self.check(), [])

    def test_an_ordinary_word_is_not_looked_for(self):
        self.swap("ch01-comando.md", "um pino que pulsa.", "um pino que pulsa. O valor fica num registrador.")
        self.swap_sheet('ordinary = ["comando"]', 'ordinary = ["comando", "registrador"]')
        self.assertEqual(self.check(), [])

    def test_another_sense_of_a_word_on_one_page(self):
        self.swap("ch01-comando.md", "um pino que pulsa.", "um pino que pulsa. O valor fica num registrador.")
        self.swap_sheet('commands = ["on", "off"]', 'commands = ["on", "off"]\nother_senses = ["registrador"]')
        self.assertEqual(self.check(), [])

    def test_a_word_of_the_project_the_box_does_not_explain(self):
        self.swap("ch02-enums.md", "se chama **variante**.", "se chama **variante**. O aparelho usa uma para cada comando.")
        self.assertProblem('"aparelho" is a word of the project, and the box does not explain it', "docs/src/ch02-enums.md:13:")

    def test_a_word_of_the_project_explained_in_the_box(self):
        self.swap("ch02-enums.md", "se chama **variante**.", "se chama **variante**. O aparelho usa uma para cada comando.")
        self.swap("ch02-enums.md", "usa um `enum`.", "usa um `enum`.\n>\n> **Termos.** O *aparelho* é o programa `probe`.")
        self.assertEqual(self.check(), [])

    def test_a_word_of_the_project_used_only_in_the_box_needs_its_line_too(self):
        self.swap("ch01-comando.md", ">\n> **Termos.** O *aparelho* é o programa `probe`.\n", "")
        self.swap("ch01-comando.md", "O aparelho lê um comando", "O programa lê um comando")
        self.assertProblem('"aparelho" is a word of the project, and the box does not explain it', "docs/src/ch01-comando.md:7:")

    def test_a_word_of_the_project_the_line_of_terms_only_uses(self):
        # The line says what the signal output is, and uses "aparelho" to say it.
        self.swap("ch02-enums.md", "se chama **variante**.", "se chama **variante**. O aparelho usa uma para cada comando.")
        self.swap("ch02-enums.md", "usa um `enum`.",
                  "usa um `enum`.\n>\n> **Termos.** A *saída de sinal* é um pino do aparelho que pulsa.")
        self.assertProblem('"aparelho" is a word of the project, and the box does not explain it', "docs/src/ch02-enums.md:13:")

    def test_a_word_of_the_project_only_the_line_of_terms_uses(self):
        # The page has the word nowhere else: the line that explains another word is where a reader meets it.
        self.swap("ch02-enums.md", "usa um `enum`.",
                  "usa um `enum`.\n>\n> **Termos.** A *saída de sinal* é um pino do aparelho que pulsa.")
        self.assertEqual(self.check(), ['docs/src/ch02-enums.md:13: "aparelho" is a word of the project, and the box does not '
                                        'explain it: say what it is in the line "Termos." of the box, with the word in italics'])
        self.swap("ch02-enums.md", "é um pino do aparelho que pulsa.", "é um pino do aparelho que pulsa. O *aparelho* é o programa `probe`.")
        self.assertEqual(self.check(), [])

    def test_a_word_is_explained_in_italics_however_they_are_written(self):
        for written in ("*aparelho*", "_aparelho_", "***aparelho***", "___aparelho___", "*Aparelho*"):
            with self.subTest(written=written):
                self.pages = dict(PAGES)
                self.swap("ch01-comando.md", "O *aparelho* é o programa", f"O {written} é o programa")
                self.assertEqual(self.check(), [])
        for written in ("**aparelho**", "__aparelho__", "aparelho", "`aparelho`"):
            with self.subTest(written=written):
                self.pages = dict(PAGES)
                self.swap("ch01-comando.md", "O *aparelho* é o programa", f"O {written} é o programa")
                self.assertProblem('"aparelho" is a word of the project, and the box does not explain it', "docs/src/ch01-comando.md:")

    def test_a_later_term_the_box_explains(self):
        self.swap("ch01-comando.md", "um pino que pulsa.", "um pino que pulsa. O valor fica num registrador.")
        self.swap("ch01-comando.md", "é o programa `probe`.", "é o programa `probe`. Um *registrador* é uma posição de memória do chip.")
        self.assertEqual(self.check(), [])

    def test_a_later_term_the_box_only_uses(self):
        self.swap("ch01-comando.md", "um pino que pulsa.", "um pino que pulsa. O valor fica num registrador.")
        self.swap("ch01-comando.md", "é o programa `probe`.", "é o programa `probe`, que escreve num registrador.")
        self.assertProblem('"registrador" is used before Chapter 3, which presents it', "docs/src/ch01-comando.md:11:")

    def test_the_chapter_that_presents_a_word_of_the_project_explains_it_in_the_text(self):
        self.assertNotIn("saída de sinal", PRACTICE[: PRACTICE.index("O aparelho lê")])
        self.assertEqual(self.check(), [])


class Links(Small):
    def test_a_mention_of_a_chapter_that_is_not_a_link(self):
        self.swap("ch02-enums.md", "se chama **variante**.", "se chama **variante**, como no Capítulo 1.")
        self.assertProblem('"Capítulo 1" is not a link', "docs/src/ch02-enums.md:13:")

    def test_a_mention_of_two_chapters_an_appendix_and_a_part(self):
        self.swap("ch02-enums.md", "se chama **variante**.",
                  "se chama **variante**. Veja os Capítulos 1 e 3, o Apêndice A e a Parte I.")
        found = self.check()
        for mention in ('"Capítulos 1 e 3"', '"Apêndice A"', '"Parte I"'):
            self.assertTrue(any(mention + " is not a link" in line for line in found), mention)

    def test_the_number_of_a_chapter_is_read_whole(self):
        self.swap("ch02-enums.md", "se chama **variante**.", "se chama **variante**. Este é o Capítulo 12 de 35.")
        self.assertEqual(self.check(), [])
        self.swap("ch02-enums.md", "Capítulo 12 de 35", "Capítulo 12")
        self.assertProblem('"Capítulo 12" is not a link', "docs/src/ch02-enums.md:13:")

    def test_a_number_that_is_not_a_link_among_numbers_that_are(self):
        self.swap("ch02-enums.md", "se chama **variante**.",
                  "se chama **variante**. Veja os Capítulos [1](ch01-comando.md) e [3](ch03-servidor.md).")
        self.assertEqual(self.check(), [])
        self.swap("ch02-enums.md", "e [3](ch03-servidor.md).", "e 3.")
        self.assertProblem('in "Capítulos 1 e 3", 3 is not a link', "docs/src/ch02-enums.md:13:")

    def test_a_link_that_names_a_chapter_and_goes_to_another(self):
        self.swap("ch02-enums.md", "O [Capítulo 3](ch03-servidor.md) usa", "O [Capítulo 3](ch01-comando.md) usa")
        self.assertProblem('the link "Capítulo 3" goes to ch01-comando.md, and that page is ch03-servidor.md',
                           "docs/src/ch02-enums.md:11:")

    def test_a_number_that_links_to_another_chapter(self):
        self.swap("projeto.md", "| [3](ch03-servidor.md) | Aparelho | `server`", "| [2](ch03-servidor.md) | Aparelho | `server`")
        self.assertProblem('the link "2" goes to ch03-servidor.md, and that page is ch02-enums.md', "docs/src/projeto.md:8:")

    def test_a_link_that_names_a_part_or_an_appendix_and_goes_to_another(self):
        for name in ("parte-2.md", "ap-a-palavras.md", "ap-b-operadores.md"):
            self.pages[name] = "# Uma página\n"
        self.swap("ch02-enums.md", "se chama **variante**.",
                  "se chama **variante**. Veja a [Parte II](parte-1.md) e o [Apêndice A](ap-b-operadores.md).")
        found = self.check()
        self.assertIn('docs/src/ch02-enums.md:13: the link "Parte II" goes to parte-1.md, and that page is parte-2.md', found)
        self.assertIn('docs/src/ch02-enums.md:13: the link "Apêndice A" goes to ap-b-operadores.md, and that page is ap-a-palavras.md',
                      found)
        self.assertEqual(len(found), 2)

    def test_a_link_named_after_its_own_page_goes_to_one_of_its_sections(self):
        self.pages["ch02-enums.md"] += "\n## Resumo {#resumo}\n\nO resumo do [Capítulo 2](#resumo) é este.\n"
        self.assertEqual(self.check(), [])
        self.swap("ch02-enums.md", "[Capítulo 2](#resumo)", "[Capítulo 1](#resumo)")
        self.assertEqual(self.check(), ['docs/src/ch02-enums.md:45: the link "Capítulo 1" goes to ch02-enums.md, '
                                        "and that page is ch01-comando.md"])

    def test_a_link_that_names_a_page_the_book_does_not_have(self):
        for label, target in (("Capítulo 99", "ch01-comando.md"), ("Apêndice Z", "ch01-comando.md"), ("Parte IX", "parte-1.md"),
                              ("Parte IIII", "parte-1.md")):
            with self.subTest(label=label):
                self.pages = dict(PAGES)
                self.swap("ch02-enums.md", "se chama **variante**.", f"se chama **variante**. Veja o [{label}]({target}).")
                self.assertEqual(self.check(), [f'docs/src/ch02-enums.md:13: the link "{label}" names a page the book does not have'])

    def test_a_link_that_names_a_chapter_with_its_title_and_goes_to_another(self):
        self.swap("ch02-enums.md", "se chama **variante**.", "se chama **variante**. Veja o [Capítulo 3: O servidor](ch01-comando.md).")
        self.assertEqual(self.check(), ['docs/src/ch02-enums.md:13: the link "Capítulo 3: O servidor" goes to ch01-comando.md, '
                                        "and that page is ch03-servidor.md"])
        self.swap("ch02-enums.md", "[Capítulo 3: O servidor](ch01-comando.md)", "[Capítulo 3: O servidor](ch03-servidor.md#topo)")
        self.assertProblem("the link to ch03-servidor.md#topo points to a section with no fixed id", "docs/src/ch02-enums.md:13:")
        self.assertEqual(len(self.check()), 1)

    def test_a_number_alone_names_a_chapter_only_in_a_link_to_a_chapter(self):
        # A note, a year: a number that is the text of a link is not always the number of a chapter.
        self.swap("ch02-enums.md", "se chama **variante**.",
                  "se chama **variante**. Veja a nota [2](parte-1.md) e o ano de [2024](ch01-comando.md).")
        self.assertEqual(self.check(), [])
        # A digit that is not a number, as the mark of a note.
        self.swap("ch02-enums.md", "[2024](ch01-comando.md)", "[²](ch01-comando.md)")
        self.assertEqual(self.check(), [])

    def test_a_part_and_an_appendix_that_are_not_links_among_ones_that_are(self):
        for name in ("parte-2.md", "ap-a-palavras.md", "ap-b-operadores.md"):
            self.pages[name] = "# Uma página\n"
        self.swap("ch02-enums.md", "se chama **variante**.",
                  "se chama **variante**. Veja as Partes [I](parte-1.md) e II e os Apêndices [A](ap-a-palavras.md) e B.")
        self.assertEqual(self.check(), ['docs/src/ch02-enums.md:13: in "Apêndices A e B", B is not a link',
                                        'docs/src/ch02-enums.md:13: in "Partes I e II", II is not a link'])
        self.swap("ch02-enums.md", "e II e os", "e [II](parte-2.md) e os")
        self.swap("ch02-enums.md", "e B.", "e [B](ap-b-operadores.md).")
        self.assertEqual(self.check(), [])

    def test_several_numbers_that_are_not_links_among_ones_that_are(self):
        self.swap("ch02-enums.md", "se chama **variante**.", "se chama **variante**. Veja os Capítulos 1, [2](ch02-enums.md) e 3.")
        self.assertEqual(self.check(), ['docs/src/ch02-enums.md:13: in "Capítulos 1, 2 e 3", 1 and 3 are not a link'])

    def test_a_range_with_one_end_that_is_a_link(self):
        self.swap("ch02-enums.md", "se chama **variante**.", "se chama **variante**. Veja os Capítulos [1](ch01-comando.md) a 3.")
        self.assertEqual(self.check(), ['docs/src/ch02-enums.md:13: in "Capítulos 1 a 3", only one end is a link'])
        self.swap("ch02-enums.md", "a 3.", "a [3](ch03-servidor.md).")
        self.assertEqual(self.check(), [])
        self.swap("ch02-enums.md", "Capítulos [1](ch01-comando.md) a [3](ch03-servidor.md).", "Capítulos 1 a 3 e o Capítulo 1.")
        self.assertEqual(self.check(), ['docs/src/ch02-enums.md:13: "Capítulo 1" is not a link'])

    def test_a_range_of_parts_and_of_appendices(self):
        self.pages["parte-2.md"] = "# Uma página\n"
        self.swap("ch02-enums.md", "se chama **variante**.",
                  "se chama **variante**. Veja as Partes [I](parte-1.md) a II e os Apêndices A a F.")
        self.assertEqual(self.check(), ['docs/src/ch02-enums.md:13: in "Partes I a II", only one end is a link'])

    def test_a_page_named_inside_code_is_not_a_mention(self):
        self.swap("ch02-enums.md", "se chama **variante**.", "se chama **variante**. O texto `Capítulo 1` é impresso.")
        self.assertEqual(self.check(), [])

    def test_a_range_of_chapters_and_the_title_of_a_page_are_not_mentions(self):
        self.assertIn("*Capítulos 1 a 3", PART)
        self.assertIn("# Parte I: O começo", PART)
        self.assertEqual(self.check(), [])

    def test_a_link_to_a_section_with_no_fixed_id(self):
        self.swap("ch01-comando.md", "## O laço {#laco}", "## O laço")
        self.assertProblem("the link to #laco points to a section with no fixed id", "docs/src/ch01-comando.md:13:")

    def test_a_link_to_a_section_of_another_page_with_no_fixed_id(self):
        self.swap("projeto.md", "## O caminho {#caminho}", "## O caminho")
        self.assertProblem("the link to projeto.md#caminho points to a section with no fixed id", "docs/src/glossario.md:9:")

    def test_a_link_to_a_page_that_does_not_exist(self):
        self.swap("ch02-enums.md", "se chama **variante**.", "se chama **variante**. Veja [as structs](ch08-structs.md).")
        self.assertProblem("the link to ch08-structs.md points to a page that does not exist", "docs/src/ch02-enums.md:13:")

    def test_a_link_to_another_site_is_left_alone(self):
        self.swap("ch02-enums.md", "se chama **variante**.", "se chama **variante**. Veja [o site](https://example.com/a#b).")
        self.assertEqual(self.check(), [])


class Programs(Small):
    def test_a_program_that_uses_io_without_its_import(self):
        self.swap("ch01-comando.md", "import std.io;\n\n", "")
        self.assertProblem("the program uses `io.` without `import std.io;`", "docs/src/ch01-comando.md:17:")

    def test_a_piece_of_a_program_needs_no_import(self):
        self.swap("ch02-enums.md", "    Mode mode = 7;", '    io.println("{}", 7);')
        self.assertEqual(self.check(), [])

    def test_a_main_that_takes_the_place_of_another_needs_no_import(self):
        self.pages["ch01-comando.md"] += (
            "\nTroque a `main`:\n\n```c,grizzly\nvoid main() {\n    Wave wave = {};\n"
            '    wave.show();\n    io.println("ok");\n}\n```\n'
        )
        self.assertEqual(self.check(), [])

    def test_a_name_that_ends_in_io_is_not_the_module(self):
        self.swap("ch01-comando.md", 'import std.io;\n\nvoid main() {\n    io.println("ok");\n}',
                  "struct Radio {\n    u8 level;\n}\n\nvoid main() {\n    Radio radio = {};\n    radio.level = 1;\n}")
        self.assertEqual(self.check(), [])

    def test_a_field_named_io_is_not_the_module(self):
        self.swap("ch01-comando.md", 'import std.io;\n\nvoid main() {\n    io.println("ok");\n}',
                  "struct Pins {\n    u8 level;\n}\n\nstruct Port {\n    Pins io;\n}\n\n"
                  "void main() {\n    Port port = {};\n    port.io.level = 1;\n}")
        self.assertEqual(self.check(), [])

    def test_a_mark_the_extractor_of_cases_does_not_read(self):
        nothing = ('"{}" marks nothing here: a mark goes alone in its line, as **{}**, '
                   "right before the block of the program (c,grizzly) or of the output (console) it marks")
        for written in ("**Não compila.**", "**Não compila**.", "**Não compila**:", "- **Não compila**", "> **Não compila**",
                        "1. **Não compila**", "*Não compila*", "__Não compila__", "Não compila", "**não compila**",
                        "  **Não compila**", "**Não compila**\n\nVeja o programa:"):
            with self.subTest(written=written):
                self.pages = dict(PAGES)
                self.swap("ch02-enums.md", "**Não compila**", written)
                self.assertEqual(self.check(), ["docs/src/ch02-enums.md:15: " + nothing.format("Não compila", "Não compila")])

    def test_a_mark_on_a_block_that_is_not_a_program_or_an_output(self):
        self.pages["ch02-enums.md"] += "\n**Gera trap**\n\n```text\ntrap: overflow at level.grz:5\n```\n"
        self.assertProblem('"Gera trap" marks nothing here', "docs/src/ch02-enums.md:43:")
        self.assertEqual(len(self.check()), 1)

    def test_a_mark_at_the_end_of_a_page_and_inside_a_block(self):
        self.pages["ch02-enums.md"] += "\n```text\n**Comportamento indesejado**\n```\n\n**Comportamento indesejado**\n"
        self.assertProblem('"Comportamento indesejado" marks nothing here', "docs/src/ch02-enums.md:47:")
        self.assertEqual(len(self.check()), 1)

    def test_the_three_marks_where_the_extractor_reads_them(self):
        self.pages["ch02-enums.md"] += (
            "\n**Comportamento indesejado**\n\n```console\n$ grizzly run level.grz\n7\n```\n"
            "\n**Comportamento indesejado**\n```c,grizzly\n    u8 level = 7;\n```\n"
            "\nO programa não compila, e uma versão dele gera trap.\n\n## Não compila\n\n"
            "| Marca | Significado |\n| --- | --- |\n| **Não compila** | O compilador recusa este código. |\n"
        )
        self.assertEqual(self.check(), [])

    def test_a_mark_on_the_output_of_a_function_written_again(self):
        again = ("\nEscreva a função outra vez:\n\n```c,grizzly\nu8 twice(u8 x) {\n    return x * 300;\n}\n```\n\n"
                 "**Não compila**\n\n```console\n$ grizzly run level.grz\nerror[E0202]: `300` does not fit in `u8`\n```\n")
        self.pages["ch02-enums.md"] += again
        self.assertEqual(self.check(), [])
        self.swap("ch02-enums.md", "error[E0202]: `300` does not fit in `u8`", "44")
        self.assertProblem('"Não compila" without the message of the compiler in the output it marks', "docs/src/ch02-enums.md:53:")

    def test_a_mark_of_a_trap_on_an_output_without_the_trap(self):
        self.pages["ch02-enums.md"] += "\n**Gera trap**\n\n```console\n$ grizzly run level.grz\n0\n```\n"
        self.assertProblem('"Gera trap" without the trap in the output it marks', "docs/src/ch02-enums.md:45:")

    def test_a_refused_program_without_the_message_of_the_compiler(self):
        start = CONCEPT.index("```console\nerror[E0201]")
        end = CONCEPT.index("**Gera trap**")
        self.pages["ch02-enums.md"] = CONCEPT[:start] + CONCEPT[end:]
        self.assertProblem('"Não compila" without the message of the compiler after it', "docs/src/ch02-enums.md:17:")

    def test_a_trap_without_the_trap(self):
        self.swap("ch02-enums.md", "trap: overflow at level.grz:5", "0")
        self.assertProblem('"Gera trap" without the trap after it', "docs/src/ch02-enums.md:28:")


class RetiredWords(Small):
    def test_a_retired_word_in_a_revised_page(self):
        self.swap("ch02-enums.md", "se chama **variante**.", "se chama **variante**. Uma janela mostra as outras.")
        self.assertProblem('"janela" is a word the book no longer uses: it says "slice"', "docs/src/ch02-enums.md:13:")

    def test_a_retired_word_in_a_page_that_shows_it_while_a_chapter_uses_it(self):
        self.swap("glossario.md", "| **saída de sinal** |",
                  "| **instrumento** | O nome antigo do aparelho. | [O projeto do livro](projeto.md#caminho) |\n| **saída de sinal** |")
        self.assertIn("instrumento", OLDER)
        self.assertEqual(self.check(), [])

    def test_an_older_name_still_explained_when_no_page_uses_it(self):
        self.swap("glossario.md", "| **saída de sinal** |",
                  "| **instrumento** | O nome antigo do aparelho. | [O projeto do livro](projeto.md#caminho) |\n| **saída de sinal** |")
        self.swap("ch03-servidor.md", "O instrumento do Capítulo 1", "O programa do Capítulo 1")
        self.assertProblem('"instrumento" is still explained here, and no other page uses it any more', "docs/src/glossario.md:10:")

    def test_a_retired_word_in_a_page_not_revised_that_is_not_waiting(self):
        self.swap("ch03-servidor.md", "com um registrador.", "com um registrador e uma janela.")
        self.assertProblem('"janela" is a word the book no longer uses', "docs/src/ch03-servidor.md:11:")

    def test_a_page_waiting_for_a_word_it_does_not_have_any_more(self):
        self.swap("ch03-servidor.md", "O instrumento do", "O programa do")
        self.assertProblem('"instrumento" is not here any more: take the page out of the ones waiting', "docs/src/ch03-servidor.md:1:")

    def test_a_revised_page_does_not_wait(self):
        self.swap("ch02-enums.md", "se chama **variante**.", "se chama **variante**. O instrumento tem outras.")
        self.swap_sheet('waiting = ["ch03-servidor.md"]', 'waiting = ["ch02-enums.md", "ch03-servidor.md"]')
        self.assertProblem('"instrumento" is a word the book no longer uses', "docs/src/ch02-enums.md:13:")

    def test_another_sense_of_a_retired_word(self):
        self.swap("ch02-enums.md", "se chama **variante**.", "se chama **variante**. Abra outra janela do terminal.")
        self.swap_sheet('presents = ["variante"]', 'presents = ["variante"]\nother_senses = ["janela"]')
        self.assertEqual(self.check(), [])


class PagesAgainstTheSheet(Small):
    def test_a_term_that_is_not_in_the_table_of_its_part(self):
        self.swap("parte-1.md", "| **variante** | Cada possibilidade de um `enum`. | [Capítulo 2](ch02-enums.md) |\n", "")
        self.assertProblem('the term "variante", of Chapter 2, is not in the table of the terms of the part', "docs/src/parte-1.md:7:")

    def test_a_term_that_is_not_in_the_glossary(self):
        self.swap("glossario.md", "| **variante** | Cada possibilidade de um `enum`. | [Capítulo 2](ch02-enums.md) |\n", "")
        self.assertProblem('the term "variante", of Chapter 2, is not in the glossary', "docs/src/glossario.md:1:")

    def test_a_meaning_that_differs_between_the_part_and_the_glossary(self):
        self.swap("glossario.md", "| **variante** | Cada possibilidade de um `enum`. |", "| **variante** | Uma possibilidade. |")
        self.assertProblem('"variante" does not say what the page of its part says (parte-1.md:10)', "docs/src/glossario.md:21:")

    def test_a_term_of_a_part_that_no_chapter_presents(self):
        self.swap("parte-1.md", "| **variante** |", "| **enum** | Um tipo com variantes. | [Capítulo 2](ch02-enums.md) |\n| **variante** |")
        self.assertProblem('the term "enum" is not presented by a chapter of this part in the sheet', "docs/src/parte-1.md:10:")

    def test_a_term_of_the_language_that_is_in_no_part(self):
        self.swap("glossario.md", "| **variante** |", "| **struct** | Um tipo com campos. | [Capítulo 2](ch02-enums.md) |\n| **variante** |")
        self.assertProblem('the term "struct" is in the glossary and in the table of no part', "docs/src/glossario.md:21:")

    def test_a_row_of_a_term_that_does_not_link_to_the_chapter_that_presents_it(self):
        row = "| **variante** | Cada possibilidade de um `enum`. | [Capítulo 2](ch02-enums.md) |"
        other = "| **variante** | Cada possibilidade de um `enum`. | [Capítulo 1](ch01-comando.md) |"
        self.swap("parte-1.md", row, other)
        self.assertProblem('the row of "variante" does not link to Chapter 2, which presents it in the sheet', "docs/src/parte-1.md:10:")
        self.pages = dict(PAGES)
        self.swap("glossario.md", row, other)
        self.assertProblem('the row of "variante" does not link to Chapter 2, which presents it in the sheet', "docs/src/glossario.md:21:")

    def test_a_word_of_the_project_no_chapter_presents_links_to_the_page_of_the_project(self):
        self.assertIn("| **aparelho** | O programa `probe`. | [O projeto do livro](projeto.md#caminho) |", GLOSSARY)
        self.assertEqual(self.check(), [])

    def test_a_page_of_the_project_that_is_missing(self):
        del self.pages["projeto.md"]
        self.assertProblem("the page of the project is missing, and the sheet has programs and commands", "docs/src/projeto.md:1:")

    def test_a_study_among_the_programs_of_a_chapter(self):
        self.swap("ch01-comando.md", "Nada ainda.", "Um dos programas é um estudo.")
        self.swap_sheet(PROBE, PROBE[:-1] + ', { name = "sketch.grz", piece = "aparelho", study = true }]')
        self.swap("projeto.md", "`probe.grz`: os comandos", "`probe.grz`: os comandos, e `sketch.grz`")
        self.assertProblem("the row of Chapter 1 does not say which program is a study (`sketch.grz` in the sheet)",
                           "docs/src/projeto.md:7:")
        self.swap("projeto.md", "Sim, até o [Capítulo 3](ch03-servidor.md)",
                  "Sim, até o [Capítulo 3](ch03-servidor.md); o `sketch.grz` é um estudo")
        self.assertEqual(self.check(), [])

    def test_a_program_of_the_page_of_the_project_that_is_not_the_one_of_the_sheet(self):
        self.swap("projeto.md", "`probe.grz`: os comandos", "`parser.grz`: os comandos")
        self.assertProblem("the program `probe.grz` of Chapter 1 is not in its row", "docs/src/projeto.md:7:")

    def test_a_piece_that_is_not_the_one_of_the_sheet(self):
        self.swap("projeto.md", "| [1](ch01-comando.md) | Aparelho |", "| [1](ch01-comando.md) | Condutor |")
        self.assertProblem('the row of Chapter 1 says "Condutor", and the sheet says aparelho', "docs/src/projeto.md:7:")

    def test_a_study_that_the_page_says_goes_on(self):
        self.swap("projeto.md", "o servidor de comandos | Estudo |", "o servidor de comandos | Sim |")
        self.assertProblem('the row of Chapter 3 does not say "Estudo", and the sheet says its program is a study', "docs/src/projeto.md:8:")

    def test_a_program_that_goes_on_without_the_link_to_where(self):
        self.swap("projeto.md", "Sim, até o [Capítulo 3](ch03-servidor.md)", "Sim")
        self.assertProblem("the row of Chapter 1 does not link to Chapter 3, where the sheet says its code goes", "docs/src/projeto.md:7:")

    def test_the_table_of_the_practices_is_found_among_the_tables_of_its_section(self):
        self.swap("projeto.md", "| Capítulo | Peça |", "| Parte | Fase |\n| --- | --- |\n| [Parte I: O começo](parte-1.md) | O começo |\n\n| Capítulo | Peça |")
        self.assertEqual(self.check(), [])

    def test_a_page_of_the_project_without_its_tables(self):
        self.swap("projeto.md", "## O caminho {#caminho}", "## O caminho {#percurso}")
        self.swap("projeto.md", "## Os comandos {#comandos}", "## Os comandos {#lista}")
        self.swap("glossario.md", "projeto.md#caminho", "projeto.md#percurso")
        found = self.check()
        self.assertTrue(any("the page has no table of the practices" in line for line in found), found)
        self.assertTrue(any("the page has no table of the commands" in line for line in found), found)

    def test_a_practice_of_the_sheet_without_its_row(self):
        self.swap("projeto.md", "| [3](ch03-servidor.md) | Aparelho | `server`: o servidor de comandos | Estudo |\n", "")
        self.assertProblem("Chapter 3 has programs in the sheet and no row in the table of the practices", "docs/src/projeto.md:5:")

    def test_a_row_of_a_chapter_with_no_program_in_the_sheet(self):
        self.swap("projeto.md", "| [3](ch03-servidor.md) | Aparelho |", "| [2](ch02-enums.md) | Aparelho |")
        self.assertProblem("the row of Chapter 2 has no program in the sheet", "docs/src/projeto.md:8:")

    def test_a_command_of_the_sheet_that_the_page_does_not_show(self):
        self.swap("projeto.md", "`on` e `off`", "`on` e `toggle`")
        self.assertProblem("the command `off` of Chapter 1 is not in its row", "docs/src/projeto.md:14:")

    def test_commands_of_the_sheet_without_a_row(self):
        self.swap_sheet('programs = [{ name = "server", piece = "aparelho", study = true }]',
                        'programs = [{ name = "server", piece = "aparelho", study = true }]\ncommands = ["get"]')
        self.assertProblem("Chapter 3 has commands in the sheet and no row in the table of the commands", "docs/src/projeto.md:12:")

    def test_a_row_of_commands_of_a_chapter_with_none_in_the_sheet(self):
        self.swap("projeto.md", "| [1](ch01-comando.md) | Controla a saída de sinal |", "| [1](ch01-comando.md) e [2](ch02-enums.md) | Controla a saída de sinal |")
        self.assertProblem("the row names Chapter 2, which has no commands in the sheet", "docs/src/projeto.md:14:")


class Show(Small):
    def test_what_the_other_chapters_say_of_a_chapter(self):
        self.write()
        book, _ = continuity.load(self.docs)
        text = continuity.show(book, 2)
        self.assertIn("Chapter 2: Enums (concept, Parte I: O começo), revised", text)
        self.assertIn("assumes: Chapter 1", text)
        self.assertIn("presents: variante", text)
        self.assertIn("Chapter 1 promises: explains the enum of the practice", text)
        self.assertIn("the commands of the device at its end: on, off (Chapter 1)", text)

    def test_the_code_that_comes_to_a_chapter(self):
        self.write()
        book, _ = continuity.load(self.docs)
        text = continuity.show(book, 3)
        self.assertIn("not revised", text)
        self.assertIn("the code of probe.grz, of Chapter 1, comes here", text)
        self.assertIn("assumes: Chapter 1", text)

    def test_a_chapter_that_does_not_exist(self):
        code, out = self.run_command("show", "7")
        self.assertEqual(code, 1)
        self.assertIn("the book has no Chapter 7", out)

    def test_the_command_prints_the_chapter(self):
        code, out = self.run_command("show", "2")
        self.assertEqual(code, 0)
        self.assertIn("Chapter 2: Enums", out)


class TheBookItself(unittest.TestCase):
    def test_the_sheet_of_the_book_parses(self):
        book, problems = continuity.load(continuity.DOCS)
        self.assertEqual([str(problem) for problem in problems], [])
        self.assertEqual(len(book.chapters), 35)


if __name__ == "__main__":
    unittest.main()
