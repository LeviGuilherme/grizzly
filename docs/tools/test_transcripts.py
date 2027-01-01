"""Tests of transcripts.py: the file it rebuilds from the steps of a page, and
the comparison of what a program writes with what the page shows. The compiler
is a small script that writes what the comments of the file say."""
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import book  # noqa: E402
import extract_cases  # noqa: E402
import transcripts  # noqa: E402

WHOLE = """import std.io;

void main() {
    u8 level = 1;
    say(level);
}

void say(u8 level) {
    io.println("{level}");
}"""


def grizzly(code):
    return f"```c,grizzly\n{code}\n```\n"


def console(*lines, name="a.grz"):
    return "```console\n" + "\n".join([f"$ grizzly run {name}", *lines]) + "\n```\n"


def read(*pieces):
    return transcripts.read("pt/ch09.md", "\n".join(pieces), extract_cases.MARKS)


def files(reading):
    return ["\n".join(step.program) for step in reading.steps]


class TheFileOfTheReader(unittest.TestCase):
    def test_a_whole_program(self):
        got = read("Crie o arquivo:", grizzly(WHOLE), console("1"))
        self.assertEqual(files(got), [WHOLE])
        self.assertEqual((got.steps[0].name, got.steps[0].line, got.problems), ("a.grz", 15, []))

    def test_a_function_written_again_takes_its_place(self):
        got = read(grizzly(WHOLE), grizzly('void say(u8 level) {\n    io.println("nível {level}");\n}'), console("nível 1"))
        self.assertEqual(files(got), [WHOLE.replace('"{level}"', '"nível {level}"')])

    def test_a_new_function_goes_to_the_end_and_its_import_to_the_top(self):
        got = read(grizzly(WHOLE), grizzly("import std.fs;\n\nvoid other() {\n}"), console("1"))
        self.assertEqual(files(got), [f"import std.fs;\n{WHOLE}\n\nvoid other() {{\n}}"])

    def test_a_main_that_uses_the_file_replaces_only_the_main(self):
        got = read(grizzly(WHOLE), grizzly("void main() {\n    say(7);\n}"), console("7"))
        self.assertEqual(files(got), [WHOLE.replace("    u8 level = 1;\n    say(level);", "    say(7);")])

    def test_a_main_that_uses_nothing_of_the_file_starts_another(self):
        other = "void main() {\n}"
        got = read(grizzly(WHOLE), console("1"), grizzly(other), console(name="b.grz"))
        self.assertEqual(files(got), [WHOLE, other])

    def test_a_refused_line_is_undone(self):
        again = "    say(2);"
        got = read(grizzly(WHOLE), "**Não compila**", grizzly('    u8 level = "x";'), console("error[E0205]: no"),
                   grizzly("void say(u8 level) {\n}"), console())
        self.assertIn('u8 level = "x";', files(got)[0])
        self.assertIn("u8 level = 1;", files(got)[1])
        self.assertNotIn(again, files(got)[1])

    def test_a_refusal_marked_on_the_output_is_undone_too(self):
        got = read(grizzly(WHOLE), grizzly("void say(u8 level) {\n    bad;\n}"), "**Não compila**", console("error[E0101]: no"),
                   console("1"))
        self.assertIn("    bad;", files(got)[0])

    def test_the_case_a_refusal_asked_for_keeps_the_change(self):
        program = "enum E {\n    A,\n}\n\nvoid main() {\n    switch (e()) {\n        case E.A: return;\n    }\n}"
        got = read(grizzly(program), grizzly("enum E {\n    A,\n    B,\n}"), "**Não compila**", console("error[E0601]: no"),
                   grizzly("        case E.B: return;"), console())
        self.assertIn("    B,", files(got)[1])
        self.assertIn("case E.A: return;\n        case E.B: return;", files(got)[1])

    def test_a_program_run_again_after_the_text(self):
        got = read(grizzly(WHOLE), console("1"), "Rode de novo:", console("1"))
        self.assertEqual(files(got), [WHOLE, WHOLE])

    def test_a_step_that_cannot_be_rebuilt_is_a_problem(self):
        got = read(grizzly(WHOLE), grizzly("    nothing(like, it);"), console("1"))
        self.assertEqual(got.steps, [])
        self.assertIn("pt/ch09.md:18: the file `a.grz` cannot be rebuilt", got.problems[0])
        self.assertIn("the block of line 14", got.problems[0])

    def test_a_transcript_with_no_program_before_it(self):
        self.assertIn("cannot be rebuilt", read(console("1")).problems[0])

    def test_a_folder_is_a_problem_and_another_command_is_counted(self):
        got = read(grizzly(WHOLE), console("1", name="probe"), "```console\n$ grizzly emit-c a.grz\n```\n")
        self.assertIn("`probe` is a folder", got.problems[0])
        self.assertEqual(got.others, 1)

    def test_the_marks_of_a_translated_page(self):
        marks = extract_cases.marks_of("en")
        self.assertEqual(sorted(marks.values()), sorted(extract_cases.MARKS.values()))
        self.assertNotIn("Não compila", marks)


class TheComparison(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        # Writes each `//out` and `//err` line of the file, and what it reads.
        self.compiler = Path(folder.name) / "grizzly"
        self.compiler.write_text(
            f"#!{sys.executable}\nimport sys\n"
            "for line in open(sys.argv[2], encoding='utf-8'):\n"
            "    if line.startswith('//out '): print(line[6:-1])\n"
            "    if line.startswith('//err '): print(line[6:-1], file=sys.stderr)\n"
            "    if line.startswith('//ask '): print(line[6:-1] + ' <' + input() + '>')\n"
        )
        self.compiler.chmod(0o755)

    def compare(self, program, *shown):
        step = transcripts.Step("pt/ch09.md", 5, "a.grz", program.split("\n"), ["$ grizzly run a.grz", *shown])
        return transcripts.compare(step, self.compiler)

    def test_the_same_and_another(self):
        self.assertIsNone(self.compare("//out um\n//out dois", "um", "dois"))
        self.assertIn("pt/ch09.md:5: `a.grz` does not write what the page shows", self.compare("//out um", "dois"))

    def test_a_refusal_is_compared_whole(self):
        program = "//err error[E0101]: no\n//err  --> a.grz:25:9\n//err error: could not compile a.grz"
        self.assertIsNone(self.compare(program, "error[E0101]: no", " --> a.grz:25:9"))
        self.assertIsNotNone(self.compare(program, "error[E0101]: no", " --> a.grz:23:9"))

    def test_a_refused_change_the_compiler_accepts(self):
        self.assertIsNotNone(self.compare("//out 1", "error[E0101]: no"))

    def test_a_trap_after_the_output(self):
        self.assertIsNone(self.compare("//out 1\n//err trap: bounds at a.grz:3", "1", "trap: bounds at a.grz:3"))
        self.assertIsNotNone(self.compare("//out 1\n//err trap: bounds at a.grz:3", "1", "trap: bounds at a.grz:4"))

    def test_what_was_typed_reaches_the_program_and_its_output_is_compared(self):
        program = '//ask Nome:\n// io.ask_str("Nome:")'
        self.assertIn(" <Ana>", self.compare(program, "Nome:Ana", "Olá") or "")
        self.assertIsNone(self.compare(program, "Nome:Ana", " <Ana>"))


class TheGlossary(unittest.TestCase):
    def test_struct_and_enum_stay_as_in_the_code(self):
        _, kept = book.protect("Uma struct, as structs, um enum e os enums.", book.load_glossary())
        self.assertEqual(kept, ["struct", "structs", "enum", "enums"])


if __name__ == "__main__":
    unittest.main()
