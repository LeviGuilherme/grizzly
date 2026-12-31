"""Tests of the steps of book.py that give one translation to what repeats:
the mark of a footnote, the title of a page, the labels of the box under it
and the words of the book's project. Each runs on a small catalog, with no
network and without mdBook."""
import sys
import unittest
from pathlib import Path

import polib

sys.path.insert(0, str(Path(__file__).resolve().parent))
import book  # noqa: E402

TERMS = """
[labels]
"Onde estamos" = { en = "Where we are", fr = "Où nous en sommes", es = "Dónde estamos" }
"Capítulo {n} de {total}" = { en = "Chapter {n} of {total}", fr = "Chapitre {n} sur {total}", es = "Capítulo {n} de {total}" }
"prática" = { en = "practice", fr = "pratique", es = "práctica" }
"Neste capítulo." = { en = "In this chapter.", fr = "Dans ce chapitre.", es = "En este capítulo." }
"Parte V: Até o metal" = { en = "Part V: Down to the metal", fr = "Partie V : Jusqu'au métal", es = "Parte V: Hasta el metal" }
"O projeto do livro" = { en = "The book's project", fr = "Le projet du livre", es = "El proyecto del libro" }

[words.condutor]
forms = ["condutor", "condutores"]
unless = ["driver", "drivers"]
en = ["conductor", "conductors"]
fr = ["conducteur", "conducteurs"]
es = ["conductor", "conductores"]

[words.condutor.fixes.en]
"driver" = "conductor"
"drivers" = "conductors"

[words.condutor.fixes.fr]
"pilote" = "conducteur"
"chef d'orchestre" = "conducteur"

[words.condutor.fixes.es]
"controlador" = "conductor"

[words.placa]
forms = ["placa", "placas"]
unless = ["placa de rede", "placas de rede"]
en = ["board", "boards"]
fr = ["carte", "cartes"]
es = ["placa", "placas"]

[words.placa.fixes.en]
"card" = "board"

[words.placa.fixes.fr]
"le tableau" = "la carte"
"tableau" = "carte"
"""
SUMMARY = "src/SUMMARY.md"
HEADER = "**Onde estamos** · [Parte II: Memória e tipos](parte-2.md) · Capítulo 9 de 35 · prática"


def catalog(*entries):
    """A catalog of `(Portuguese, translation, page, ...)`; the page is a chapter when none is given."""
    po = polib.POFile(wrapwidth=0)
    for msgid, msgstr, *pages in entries:
        po.append(polib.POEntry(msgid=msgid, msgstr=msgstr, occurrences=[(page, "") for page in pages or ["src/ch09.md"]]))
    return po


def text_of(po, msgid):
    return po.find(msgid).msgstr


class Repeats(unittest.TestCase):
    def setUp(self):
        self.terms = book.parse_terms(TERMS)

    def apply(self, po, lang="en"):
        return [(entry.msgid, what) for entry, what in book.apply_repeats(po, lang, self.terms)]

    def test_a_footnote_mark_is_kept_out_of_the_translation(self):
        # The label of the second mark is a word the glossary keeps: the mark is kept whole.
        text = "O aparelho[^aparelho] guarda o valor num lugar fixo.[^pool]"
        protected, kept = book.protect(text, book.re.compile(r"(?<![\w`])pool(?![\w`])"))
        self.assertNotIn("[^", protected)
        self.assertEqual(kept, ["[^aparelho]", "[^pool]"])
        self.assertEqual(book.restore(protected.replace("O aparelho", "The device"), kept),
                         "The device[^aparelho] guarda o valor num lugar fixo.[^pool]")

    def test_a_numbered_title_takes_the_translation_of_its_title(self):
        po = catalog(("9. Interpretando comandos", "", SUMMARY), ("Interpretando comandos", "Interpreting commands"))
        self.assertEqual(self.apply(po), [])
        self.assertEqual(text_of(po, "9. Interpretando comandos"), "9. Interpreting commands")

    def test_a_numbered_title_follows_its_title_when_it_changes(self):
        po = catalog(("9. Interpretando comandos", "9. Interpreting commands", SUMMARY),
                     ("Interpretando comandos", "Parsing commands"))
        self.apply(po)
        self.assertEqual(text_of(po, "9. Interpretando comandos"), "9. Parsing commands")

    def test_a_numbered_title_waits_for_its_title(self):
        po = catalog(("9. Interpretando comandos", "", SUMMARY), ("Interpretando comandos", ""))
        self.apply(po)
        self.assertEqual(text_of(po, "9. Interpretando comandos"), "")
        self.assertIn("9. Interpretando comandos", book.repeats(po, "en", self.terms))

    def test_a_numbered_item_outside_the_table_of_contents_is_an_ordinary_message(self):
        po = catalog(("1. Abra o arquivo", "", "src/ch01.md"), ("Abra o arquivo", "Open the file"))
        self.apply(po)
        self.assertEqual(text_of(po, "1. Abra o arquivo"), "")
        self.assertNotIn("1. Abra o arquivo", book.repeats(po, "en", self.terms))

    def test_a_link_with_the_title_of_a_page_takes_its_translation(self):
        po = catalog(
            ("Parte II: Memória e tipos", "Part II: Memory and types", SUMMARY, "src/parte-2.md"),
            ("9. Interpretando comandos", "", SUMMARY), ("Interpretando comandos", "Interpreting commands"),
            ("Leia [Parte II: Memória e tipos](parte-2.md), depois [9. Interpretando comandos](ch09.md) e o [Capítulo 5](ch05.md).",
             "Read [Part II: Memory and Types](parte-2.md), then [9. Interpreting orders](ch09.md) and [Chapter 5](ch05.md)."),
        )
        self.apply(po)
        self.assertEqual(
            po[3].msgstr,
            "Read [Part II: Memory and types](parte-2.md), then [9. Interpreting commands](ch09.md) and [Chapter 5](ch05.md).",
        )

    def test_a_link_is_left_alone_when_the_translation_lost_it(self):
        po = catalog(("Parte II: Memória e tipos", "Part II: Memory and types", SUMMARY),
                     ("Veja [Parte II: Memória e tipos](parte-2.md).", "See Part II."))
        self.apply(po)
        self.assertEqual(po[1].msgstr, "See Part II.")

    def test_a_title_the_translation_lost_with_its_link_is_reported(self):
        source = "Veja [Parte II: Memória e tipos](parte-2.md)."
        po = catalog(("Parte II: Memória e tipos", "Part II: Memory and types", SUMMARY), (source, "See Part II."))
        self.assertEqual(self.apply(po), [(source, 'the title "Part II: Memory and types" in a link to parte-2.md')])

    def test_a_link_with_the_title_of_a_page_outside_the_parts_takes_the_label(self):
        # Such a page has no message of its own in the table of contents: its line comes joined to the next ones.
        sentence = "O sistema inteiro está em [O projeto do livro](projeto.md#sistema), e não em [outra página](outra.md)."
        cell = "[O projeto do livro](projeto.md#caminho)"
        po = catalog(
            ("Introdução O projeto do livro", "", SUMMARY), ("O projeto do livro", "The project of the book", "src/projeto.md"),
            (sentence, "The whole system is in [The Book Project](projeto.md#sistema), and not in [another page](outra.md)."),
            (cell, ""),
        )
        self.assertEqual(self.apply(po), [])
        self.assertEqual(text_of(po, "O projeto do livro"), "The book's project")
        self.assertEqual(text_of(po, sentence),
                         "The whole system is in [The book's project](projeto.md#sistema), and not in [another page](outra.md).")
        self.assertEqual(text_of(po, cell), "[The book's project](projeto.md#caminho)")
        self.assertEqual(text_of(po, "Introdução O projeto do livro"), "")
        first = [entry.msgstr for entry in po]
        self.apply(po)
        self.assertEqual([entry.msgstr for entry in po], first)

    def test_two_links_to_one_page_that_want_different_texts_are_left_alone(self):
        # The translation may change their order, and the address does not tell them apart.
        source = "Leia a [abertura da parte](parte-2.md), a [Parte II: Memória e tipos](parte-2.md)."
        said = "Read [Part II: Memory and Types](parte-2.md), the [opening of the part](parte-2.md)."
        po = catalog(("Parte II: Memória e tipos", "Part II: Memory and types", SUMMARY), (source, said))
        self.apply(po)
        self.assertEqual(text_of(po, source), said)

    def test_two_links_to_one_page_that_want_different_texts_are_reported_while_the_title_is_not_shown(self):
        source = "Leia a [abertura da parte](parte-2.md), a [Parte II: Memória e tipos](parte-2.md)."
        title = ("Parte II: Memória e tipos", "Part II: Memory and types", SUMMARY)
        po = catalog(title, (source, "Read [Part II: Memory and Types](parte-2.md), the [opening of the part](parte-2.md)."))
        self.assertEqual(self.apply(po), [(source, 'the title "Part II: Memory and types" in a link to parte-2.md')])
        # Corrected by hand, in the order the translation chose, it lacks nothing.
        po = catalog(title, (source, "Read [Part II: Memory and types](parte-2.md), the [opening of the part](parte-2.md)."))
        self.assertEqual(self.apply(po), [])

    def test_a_link_the_translation_repeated_lacks_nothing_while_the_title_is_shown(self):
        source = "Veja [Parte II: Memória e tipos](parte-2.md)."
        said = "See [Part II: Memory and types](parte-2.md), and [again](parte-2.md)."
        po = catalog(("Parte II: Memória e tipos", "Part II: Memory and types", SUMMARY), (source, said))
        self.assertEqual(self.apply(po), [])
        self.assertEqual(text_of(po, source), said)

    def test_a_link_whose_text_is_no_title_is_never_reported(self):
        source = "Veja [a abertura](parte-2.md) e [a abertura](parte-2.md)."
        po = catalog(("Parte II: Memória e tipos", "Part II: Memory and types", SUMMARY), (source, "See [the opening](parte-2.md)."))
        self.assertEqual(self.apply(po), [])

    def test_two_links_to_one_page_with_the_same_title(self):
        source = "Da [Parte II: Memória e tipos](parte-2.md) à [Parte II: Memória e tipos](parte-2.md)."
        po = catalog(("Parte II: Memória e tipos", "Part II: Memory and types", SUMMARY),
                     (source, "From [Part II](parte-2.md) to [Part 2: memory](parte-2.md)."))
        self.apply(po)
        self.assertEqual(text_of(po, source),
                         "From [Part II: Memory and types](parte-2.md) to [Part II: Memory and types](parte-2.md).")

    def test_the_first_line_of_the_box_is_made_of_fixed_pieces(self):
        po = catalog(("Parte II: Memória e tipos", "Part II: Memory and types", SUMMARY), (HEADER, ""))
        self.assertEqual(self.apply(po), [])
        self.assertEqual(text_of(po, HEADER), "**Where we are** · [Part II: Memory and types](parte-2.md) · Chapter 9 of 35 · practice")
        self.assertEqual(self.apply(po, "fr"), [])

    def test_the_first_line_of_the_box_waits_for_the_title_of_its_part(self):
        po = catalog(("Parte II: Memória e tipos", "", SUMMARY), (HEADER, ""))
        self.apply(po)
        self.assertEqual(text_of(po, HEADER), "")
        self.assertIn(HEADER, book.repeats(po, "en", self.terms))

    def test_a_line_with_a_piece_that_is_not_fixed_is_an_ordinary_message(self):
        line = "*Capítulos 5 a 12 · fase do projeto: as primeiras peças*"
        po = catalog((line, "*Chapters 5 to 12 · phase of the project: the first pieces*"))
        self.apply(po)
        self.assertNotIn(line, book.repeats(po, "en", self.terms))
        self.assertEqual(po[0].msgstr, "*Chapters 5 to 12 · phase of the project: the first pieces*")

    def test_a_whole_message_that_is_a_label_takes_its_translation(self):
        po = catalog(("prática", "practical"))
        self.apply(po, "es")
        self.assertEqual(po[0].msgstr, "práctica")

    def test_a_line_of_the_box_takes_the_fixed_label(self):
        po = catalog(("**Neste capítulo.** O programa ganha comandos.", "**In this chapter:** The program gains commands."))
        self.assertEqual(self.apply(po), [])
        self.assertEqual(po[0].msgstr, "**In this chapter.** The program gains commands.")

    def test_a_title_that_is_a_label_reaches_what_is_made_from_it_in_one_run(self):
        cell = "[Parte V: Até o metal](parte-5.md)"
        sentence = "A [Parte V: Até o metal](parte-5.md) leva o programa para a placa."
        po = catalog(
            (cell, ""), (sentence, "[Part V: Even the metal](parte-5.md) takes the program to the board."),
            ("Parte V: Até o metal", "Even the metal", SUMMARY, "src/parte-5.md"),
        )
        self.assertEqual(self.apply(po), [])
        self.assertEqual(text_of(po, "Parte V: Até o metal"), "Part V: Down to the metal")
        self.assertEqual(text_of(po, cell), "[Part V: Down to the metal](parte-5.md)")
        self.assertEqual(text_of(po, sentence), "[Part V: Down to the metal](parte-5.md) takes the program to the board.")
        first = [entry.msgstr for entry in po]
        self.apply(po)
        self.assertEqual([entry.msgstr for entry in po], first)

    def test_a_line_that_lost_its_label_is_reported(self):
        po = catalog(("**Neste capítulo.** O programa ganha comandos.", "The program gains commands in this chapter."))
        self.assertEqual(self.apply(po), [("**Neste capítulo.** O programa ganha comandos.", 'the label "In this chapter."')])
        self.assertEqual(po[0].msgstr, "The program gains commands in this chapter.")

    def test_a_bold_start_that_is_not_a_label_is_left_alone(self):
        po = catalog(("**Não compila** neste caso.", "**Does not compile** in this case."))
        self.assertEqual(self.apply(po), [])
        self.assertEqual(po[0].msgstr, "**Does not compile** in this case.")

    def test_a_word_of_the_project_is_corrected(self):
        po = catalog(("O condutor opera o aparelho.", "The driver operates the device."),
                     ("Condutores não confiam no modelo.", "Drivers do not trust the model."))
        self.assertEqual(self.apply(po), [])
        self.assertEqual(po[0].msgstr, "The conductor operates the device.")
        self.assertEqual(po[1].msgstr, "Conductors do not trust the model.")

    def test_a_correction_needs_the_word_in_the_portuguese(self):
        po = catalog(("Você vai escrever um driver de UART.", "You will write a UART driver."))
        self.assertEqual(self.apply(po), [])
        self.assertEqual(po[0].msgstr, "You will write a UART driver.")

    def test_a_correction_is_skipped_when_the_source_has_a_word_of_unless(self):
        source = "O condutor usa o **driver** do Capítulo 29."
        po = catalog((source, "The driver uses the **driver** from Chapter 29."))
        self.assertEqual(self.apply(po), [(source, 'the word "conductor" for "condutor"')])
        self.assertEqual(po[0].msgstr, "The driver uses the **driver** from Chapter 29.")

    def test_another_sense_of_the_word_is_left_alone_and_not_reported(self):
        po = catalog(("O driver de uma placa de rede num computador.", "The driver of a network card in a computer."),
                     ("Uma placa de rede não é a placa do aparelho.", "A network card is not the card of the device."))
        self.assertEqual(self.apply(po), [(po[1].msgid, 'the word "board" for "placa"')])
        self.assertEqual(po[0].msgstr, "The driver of a network card in a computer.")
        self.assertEqual(po[1].msgstr, "A network card is not the card of the device.")

    def test_a_word_inside_code_or_in_the_address_of_a_link_is_not_a_word_of_the_sentence(self):
        source = "O condutor chama `driver.open()`, do [Capítulo 29](ch29-uart-driver.md)."
        po = catalog((source, "The driver calls `driver.open()`, from [Chapter 29](ch29-uart-driver.md)."))
        self.assertEqual(self.apply(po), [])
        self.assertEqual(po[0].msgstr, "The conductor calls `driver.open()`, from [Chapter 29](ch29-uart-driver.md).")

    def test_the_longest_correction_comes_first(self):
        po = catalog(("O aparelho vai para a placa.", "L'appareil va sur le tableau."),
                     ("Nenhuma placa é necessária.", "Aucun tableau n'est nécessaire."))
        self.apply(po, "fr")
        self.assertEqual(po[0].msgstr, "L'appareil va sur la carte.")
        self.assertEqual(po[1].msgstr, "Aucun carte n'est nécessaire.")

    def test_a_message_that_lacks_the_right_word_is_reported(self):
        source = "Escreva um teste do condutor."
        po = catalog((source, "Écrivez un test de conduite."), ("O condutor espera.", ""))
        self.assertEqual(self.apply(po, "fr"), [(source, 'the word "conducteur" for "condutor"')])

    def test_a_block_of_code_is_not_a_sentence(self):
        po = catalog(("```console\n$ ranger --placa esp32\n```", "```console\n$ ranger --placa esp32\n```"))
        self.assertEqual(self.apply(po), [])

    def test_a_second_run_changes_nothing(self):
        po = catalog(
            ("Parte II: Memória e tipos", "Part II: Memory and types", SUMMARY), (HEADER, ""),
            ("27. O servidor de comandos e o condutor", "", SUMMARY),
            ("O servidor de comandos e o condutor", "The command server and the driver"),
            ("**Neste capítulo.** O condutor fala com a placa, veja [27. O servidor de comandos e o condutor](ch27.md).",
             "**In this chapter** the driver talks to the board, see [27. The command server and the driver](ch27.md)."),
        )
        self.apply(po)
        first = [entry.msgstr for entry in po]
        self.assertEqual(first[2], "27. The command server and the conductor")
        self.assertEqual(first[4], "**In this chapter.** the conductor talks to the board, see "
                                   "[27. The command server and the conductor](ch27.md).")
        self.assertEqual(self.apply(po), [])
        self.assertEqual([entry.msgstr for entry in po], first)


class Table(unittest.TestCase):
    def problems(self, text):
        with self.assertRaises(ValueError) as raised:
            book.parse_terms(text)
        return str(raised.exception)

    def test_the_table_of_the_book_parses(self):
        terms = book.parse_terms(book.TERMS.read_text(encoding="utf-8"))
        self.assertIn("condutor", [word.name for word in terms.words])

    def test_a_table_that_is_not_toml(self):
        self.assertIn("terms.toml", self.problems("[labels\n"))

    def test_a_label_without_a_language(self):
        self.assertIn('[labels] "Depois.": no translation for es',
                      self.problems('[labels]\n"Depois." = { en = "Next.", fr = "Ensuite." }\n'))

    def test_a_label_whose_translation_lost_a_number(self):
        self.assertIn("{total}", self.problems(
            '[labels]\n"Capítulo {n} de {total}" = { en = "Chapter {n}", fr = "Chapitre {n} sur {total}", es = "Capítulo {n} de {total}" }\n'))

    def test_a_word_without_its_forms_or_a_language(self):
        problems = self.problems('[words.placa]\nen = ["board"]\nfr = ["carte"]\n')
        self.assertIn("[words.placa]: no forms", problems)
        self.assertIn("[words.placa]: no word for es", problems)

    def test_a_correction_that_another_would_correct_again(self):
        problems = self.problems(
            '[words.placa]\nforms = ["placa"]\nen = ["board"]\nfr = ["carte"]\nes = ["placa"]\n'
            '[words.placa.fixes.en]\n"card" = "the plate"\n"plate" = "board"\n')
        self.assertIn('[words.placa.fixes.en] "card" = "the plate" would be corrected again by "plate"', problems)

    def test_a_table_of_another_form_is_a_problem_of_the_table(self):
        word = '[words.placa]\nforms = ["placa"]\nen = ["board"]\nfr = ["carte"]\nes = ["placa"]\n'
        for text, problem in (
            ("labels = 3\n", "[labels]: not a table of labels"),
            ("words = 3\n", "[words]: not a table of words"),
            ('[words]\nplaca = "board"\n', "[words.placa]: not a table"),
            (word.replace('forms = ["placa"]', 'forms = "placa"'), "[words.placa]: forms is not a list of words"),
            (word.replace('en = ["board"]', "en = [3]"), "[words.placa]: en is not a list of words"),
            (word + 'unless = "placa de rede"\n', "[words.placa]: unless is not a list of words"),
            (word + 'fixes = "card"\n', "[words.placa]: fixes is not a table of the corrections of each language"),
            (word + '[words.placa.fixes]\nen = "card"\n', "[words.placa.fixes.en]: not a table of corrections"),
            (word + '[words.placa.fixes.en]\n"card" = 3\n', "[words.placa.fixes.en]: not a table of corrections"),
            ('[labels]\n"Depois." = { en = "Next {}.", fr = "Ensuite.", es = "Después." }\n',
             '[labels] "Depois.": the en translation has a brace that is not a number of the label'),
            ('[labels]\n"Depois." = { en = "Next.", fr = "Ensuite {.", es = "Después." }\n',
             '[labels] "Depois.": the fr translation has a brace that is not a number of the label'),
            ('[labels]\n"De {n} a {n}" = { en = "From {n} to {n}", fr = "De {n} à {n}", es = "De {n} a {n}" }\n',
             '[labels] "De {n} a {n}": two numbers have the same name'),
            # A name that cannot be the name of a group of a pattern, and a brace that
            # reads a part of a number or that says how to write it.
            ('[labels]\n"Passo {1}" = { en = "Step {1}", fr = "Étape {1}", es = "Paso {1}" }\n',
             '[labels] "Passo {1}": {1} is not the name of a number: a name starts with a letter, as {n}'),
            ('[labels]\n"Passo {n}" = { en = "Step {n} {n.real}", fr = "Étape {n}", es = "Paso {n}" }\n',
             '[labels] "Passo {n}": the en translation has a brace that is not a number of the label'),
            ('[labels]\n"Passo {n}" = { en = "Step {n}", fr = "Étape {n} {n[a]}", es = "Paso {n}" }\n',
             '[labels] "Passo {n}": the fr translation has a brace that is not a number of the label'),
            ('[labels]\n"Passo {n}" = { en = "Step {n}", fr = "Étape {n}", es = "Paso {n} {a-b}" }\n',
             '[labels] "Passo {n}": the es translation has a brace that is not a number of the label'),
            ('[labels]\n"Passo {n}" = { en = "Step {n} of {n:>3}", fr = "Étape {n}", es = "Paso {n}" }\n',
             '[labels] "Passo {n}": the en translation has a brace that is not a number of the label'),
            ('[labels]\n"Passo {n}" = { en = "Step {n} ({n!r})", fr = "Étape {n}", es = "Paso {n}" }\n',
             '[labels] "Passo {n}": the en translation has a brace that is not a number of the label'),
            ('[labels]\n"Passo {n}" = { en = "Step {n}", fr = "Étape {n}}", es = "Paso {n}" }\n',
             '[labels] "Passo {n}": the fr translation has a brace that is not a number of the label'),
            # What the table holds that is not of it.
            ('[notes]\nplaca = "board"\n', "[notes]: not a table of this file (labels, words)"),
            (word + 'de = ["Platine"]\n', "[words.placa]: de is not a key of a word (forms, unless, fixes, en, fr, es)"),
            (word + '[words.placa.fixes.de]\n"Karte" = "Platine"\n', "[words.placa.fixes.de]: de is not a language of the book"),
            (word.replace('forms = ["placa"]', 'forms = ["placa", ""]'), "[words.placa]: forms is not a list of words"),
        ):
            with self.subTest(text=text):
                self.assertIn(problem, self.problems(text))

    def test_a_label_with_a_number_is_filled_with_it(self):
        terms = book.parse_terms('[labels]\n"Passo {n} de {total}" = { en = "Step {n} of {total}", '
                                 'fr = "Étape {n} sur {total}", es = "Paso {n} de {total}" }\n')
        self.assertEqual(terms.label("Passo 3 de 12", "fr"), "Étape 3 sur 12")
        self.assertIsNone(terms.label("Passo três de 12", "fr"))

    def test_a_word_of_another_form_is_reported_once(self):
        problems = self.problems('[words.placa]\nforms = "placa"\nen = ["board"]\nfr = ["carte"]\nes = ["placa"]\n')
        self.assertEqual(problems, "terms.toml: [words.placa]: forms is not a list of words")

    def test_a_correction_that_removes_the_right_word(self):
        problems = self.problems(
            '[words.placa]\nforms = ["placa"]\nen = ["board"]\nfr = ["carte"]\nes = ["placa"]\n'
            '[words.placa.fixes.en]\n"board" = "panel"\n')
        self.assertIn('[words.placa.fixes.en] "board" is the right word', problems)


if __name__ == "__main__":
    unittest.main()
