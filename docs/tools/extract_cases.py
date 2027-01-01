"""Turns the examples of the book into acceptance cases.

Usage: python docs/tools/extract_cases.py [--check] [-v]
       python docs/tools/extract_cases.py --lang <xx> --src <dir> [--check]

Reads the chapters of the current stage and writes one case per complete
program into tests/book/, in the format of tests/README.md:

- a program followed by `$ grizzly run ...` and its output is a `pass/` case;
  a line that answers an `io.ask_<T>` question becomes standard input;
- a program marked "Gera trap" is a `trap/` case, with the trap its output shows;
- a program marked "Não compila" is a `fail/` case, with the error and line
  its output shows;
- any other complete program is a `build/` case, which must only compile.

Pieces of programs (no `main`) and blocks marked "Comportamento indesejado"
are skipped and listed with -v. With --check nothing is written: the command
fails when tests/book/ is not what the book says, so CI catches a book change
that was not extracted.

With --lang, the chapters come from --src, the book of that language as
mdbook writes it (docs/tools/book.py cases does this), and the cases go to
tests/book-<xx>/: the translated programs must print what the translated book
shows.
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
BOOK = ROOT / "docs" / "src"
OUT = ROOT / "tests" / "book"

# The chapters each stage of specs/roteiro.md covers. Chapters 9 to 12 join
# as the compiler learns them (specs/009-cases-and-errors).
CHAPTERS = [
    "ch01-hello-world",
    "ch02-primeiros-passos",
    "ch03-hailstone",
    "ch04-conceitos-comuns",
    "ch05-palavras",
    "ch06-dono-unico",
    "ch07-ring-buffer",
    "ch08-structs",
    "ch09-command-parser",
    "ch10-enums",
    "ch11-config-reader",
    "ch12-erros",
    "ch15-registry",
    "ch16-colecoes",
    "ch17-generic-queue",
    "ch18-generics",
    "ch21-hex-dump",
    "ch22-closures-iteradores",
    "ch23-task-graph",
    "ch24-pools",
    "ch25-sensor-pipeline",
    "ch26-concorrencia",
    "ch32-compilacao",
    "ap-g-outras-linguagens",
]

# A chapter the compiler knows only in part: its cases stop before the
# `## ` section with this number (counted from 1), or before the `### `
# section with this position among them (counted from 1), so they stay the
# same in every language. Chapter 26 is known up to the network, which the
# next plans of stage 7 bring with what follows it.
UNTIL_SECTION = {"ch26-concorrencia": 4}


# A transcript of a program run after the change the text asks for: the
# change, by chapter and block, so the case runs what the transcript shows.
# Chapter 15 runs the registry with a capacity of 4.
CHANGED_FOR_RUN = {("ch15-registry", 9): ("List<Entry, 32>", "List<Entry, 4>")}


def known_part(chapter, text):
    """The part of a chapter's text the compiler already knows."""
    stop = UNTIL_SECTION.get(chapter)
    if stop is None:
        return text
    mark, stop = stop if isinstance(stop, tuple) else ("## ", stop)
    lines = text.split("\n")
    seen = 0
    for i, line in enumerate(lines):
        if line.startswith(mark):
            seen += 1
            if seen == stop:
                return "\n".join(lines[:i]) + "\n"
    return text

MARKS = {"Não compila": "fail", "Gera trap": "trap", "Comportamento indesejado": "skip"}
SOURCE_NAME = "docs/src"


def marks_of(lang):
    """The marks as the book of a language writes them."""
    po = (ROOT / "docs" / "po" / f"{lang}.po").read_text(encoding="utf-8")
    marks = {}
    for mark, kind in MARKS.items():
        m = re.search(r'^msgid "' + re.escape(f"**{mark}**") + r'"\nmsgstr "(.*)"$', po, re.M)
        marks[m.group(1).strip("*") if m else mark] = kind
    return marks


def use_language(lang, src):
    """Read the book of another language: its chapters and its marks."""
    global BOOK, OUT, MARKS, SOURCE_NAME
    BOOK, OUT, MARKS = pathlib.Path(src), ROOT / "tests" / f"book-{lang}", marks_of(lang)
    SOURCE_NAME = f"the {lang} book, docs/src"
# Grizzly blocks are fenced as `c,grizzly`: the translation tools extract
# their comments and strings as C, and the book colors them as Grizzly.
GRIZZLY = "c,grizzly"
C_MARKS = ("#include", "#line", "typedef", "int32_t", "volatile", "->")


def fenced_blocks(text):
    """Yields (lang, body, marker) for each fenced block, in order."""
    for _, lang, body, marker in numbered_blocks(text, MARKS):
        yield lang, body, marker


def numbered_blocks(text, marks):
    """Yields (line of the fence, lang, body, marker) for each fenced block,
    in order; `marks` are the marks of the language of the page."""
    lines = text.split("\n")
    i = 0
    last_text = ""
    while i < len(lines):
        m = re.match(r"^```([\w,]*)\s*$", lines[i])
        if not m:
            if lines[i].strip():
                last_text = lines[i].strip()
            i += 1
            continue
        lang = m.group(1)
        body = []
        start = i + 1
        i += 1
        while i < len(lines) and not lines[i].startswith("```"):
            body.append(lines[i])
            i += 1
        i += 1
        yield start, lang, body, marks.get(last_text.strip("*"))
        last_text = ""


BUILTIN_CALLS = {"if", "while", "for", "return", "wrap", "sat", "switch", "checked", "panic", "i8", "i16", "i32", "i64",
                 "u8", "u16", "u32", "u64", "usize", "f32", "f64", "main", "take", "fn"}
BUILTIN_TYPES = {"Self", "Zero", "Eq", "Ord", "Hash", "Show", "Add", "Sub", "Mul", "Copy", "Drop", "Linear", "Iterator", "Closure"}


def top_level(body):
    """The structs and functions a block defines at the top level: name ->
    lines of the whole definition."""
    found = {}
    i = 0
    while i < len(body):
        line = body[i]
        m = (re.match(r"^(?:pub (?:ref )?)?(?:struct|enum) (\w+)[^{]*\{", line)
             or re.match(r"^(?:pub )?(?:const )?(?:Closure<.*>|[\w!?][\w.!?\[\]<>]*)\s+(\w+)(?:<[^(]*>)?\(.*\{\s*$", line))
        t = (re.match(r"^type (\w+) = .*;\s*$", line)
             or re.match(r"^(?:pub )?pool (\w+) : .*;\s*$", line))
        if t:
            found[t.group(1)] = [line]
            i += 1
            continue
        if not m:
            i += 1
            continue
        depth, j = 0, i
        while j < len(body):
            depth += body[j].count("{") - body[j].count("}")
            j += 1
            if depth <= 0:
                break
        found[m.group(1)] = body[i:j]
        i = j
    return found


def add_cases(earlier, body):
    """A block of `case` lines only adds cases to an earlier `switch` over the
    same enum: they go after that switch's last case. Returns whether the
    block was such a piece."""
    lines = [l for l in body if l.strip()]
    if not lines or not all(re.match(r"^\s+case ", l) for l in lines):
        return False
    m = re.match(r"^\s+case (\w+)\.", lines[0])
    if not m:
        return False
    for name, definition in earlier.items():
        last = max((i for i, l in enumerate(definition)
                    if re.match(r"^\s+case " + m.group(1) + r"\.", l)), default=None)
        if last is not None:
            want = len(definition[last]) - len(definition[last].lstrip())
            have = min(len(l) - len(l.lstrip()) for l in lines)
            moved = [(" " * (want - have) + l if want > have else l[have - want:]) if l.strip() else l
                     for l in body]
            earlier[name] = definition[:last + 1] + moved + definition[last + 1:]
            return True
    return False


def missing(code):
    """The functions a piece of code calls and the types it names that it
    does not define."""
    code = re.sub(r'"(?:[^"\\]|\\.)*"' + r"|'(?:[^'\\]|\\.)*'|//[^\n]*", '""', code)
    defined = set(re.findall(r"^(?:pub )?(?:const )?(?:ref\?? )?(?:Closure<.*>|\w[\w.!?\[\]<>]*)\s+(\w+)(?:<[^(]*>)?\(", code, re.M))
    defined |= set(re.findall(r"^(?:pub (?:ref )?)?(?:struct|enum|type|pool) (\w+)", code, re.M))
    defined |= set(re.findall(r"^    (?!try |return )(?:pub )?(?:const )?(?:ref\?? )?\w[\w.!?\[\]<>]*\s+(\w+)\(", code, re.M))
    # `import queue: Queue;` names what another file defines.
    for names in re.findall(r"^import [\w.]+: ([\w, ]+);", code, re.M):
        defined |= {n.strip() for n in names.split(",")}
    for body in re.findall(r"^(?:pub )?enum \w+[^{]*\{(.*?)^\}", code, re.M | re.S):
        defined |= set(re.findall(r"^    ([A-Z]\w*)\s*[(,=\n]", body + "\n", re.M))
    # A parameter, a variable or a field that holds a function: `bool fn(u8) test`.
    defined |= set(re.findall(r"(?:\)|>|\b[A-Z]\w*)\s+([a-z]\w*)\s*[,;)=]", code))
    called = set(re.findall(r"(?<![\w.])(\w+)\(", code)) - BUILTIN_CALLS
    methods = set(re.findall(r"(?<=[\w\])]\.)(\w+)\(", code)) - BUILTIN_METHODS
    called |= methods - set(re.findall(r"^(?:import|const) .*?\b(\w+)\b", code, re.M))
    types = set(re.findall(r"(?<![\w.])([A-Z][a-z]\w*)\b", code)) - BUILTIN_TYPES
    return (called | types) - defined


# Functions of the standard library and of the types every program has,
# called with a dot.
BUILTIN_METHODS = {"len", "print", "println", "read_line", "ask_str", "bit", "with_bit", "field",
                   "with_field", "rotl", "rotr", "trailing_zeros", "leading_zeros", "count_ones", "wrap", "sat", "write", "open", "create", "from",
                   # The collections of Chapter 16.
                   "push", "pop", "insert", "remove", "clear", "cap", "sort", "set", "append",
                   "format", "get", "has", "put", "find", "edit",
                   "contains", "starts_with", "ends_with", "find_last", "strip_prefix",
                   "strip_suffix", "trim", "trim_start", "trim_end", "eq_nocase_ascii",
                   "lower_ascii", "upper_ascii", "to_lower_ascii", "to_upper_ascii",
                   "replace", "replace_first",
                   # The files of Chapter 21 and the iterators of Chapter 22.
                   "words", "split", "lines", "is_letter", "is_digit_ascii",
                   "read", "next", "iter", "runes", "count", "any", "all", "filter", "map", "limit",
                   "skip", "add_all",
                   # The pools of Chapter 24.
                   "add", "ids",
                   # The tasks, the channels and the time of Chapter 25.
                   "group", "spawn", "start", "start_at", "stop", "join", "stopping", "sleep",
                   "sender", "receiver", "send", "receive", "ms", "timer", "done"} | {
    f"ask_{t}" for t in ("i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64", "usize")}


def local_imports(code):
    """The modules of the program's own folder that a file imports by name,
    as `import queue: Queue;`: module -> names."""
    return {m: [n.strip() for n in names.split(",")]
            for m, names in re.findall(r"^import (\w+): ([\w, ]+);", code, re.M) if m != "std"}


def module_files(body, earlier):
    """The other files of a program whose `main.grz` is `body`: each module
    it imports, made of the latest definitions of the chapter's earlier
    blocks of the names it imports and of what they use. None when one is
    not in the chapter; {} for a program of one file."""
    files = {}
    for module, names in local_imports("\n".join(body)).items():
        chosen = set()
        need = set(names)
        while need:
            if not earlier or any(n not in earlier for n in need):
                return None
            chosen |= need
            lines = [l for n, d in earlier.items() if n in chosen for l in d + [""]]
            need = missing("\n".join(lines)) - chosen
        files[f"{module}.grz"] = lines[:-1]
    return files


def as_program(body, earlier=None):
    """The block as a complete program, or None for a piece of one.

    Concept chapters leave out `import std.io;`; it is added when the block
    is otherwise complete. A block that calls a function or names a type it
    does not define continues an earlier program: the latest definitions
    from the earlier blocks of the chapter (`earlier`) are added after it,
    and without them it is a piece.
    """
    code = "\n".join(body)
    # Marks of C outside the text literals: `"{text} -> {value}"` is Grizzly.
    bare = re.sub(r'"(?:[^"\\]|\\.)*"', '""', code)
    if any(mark in bare for mark in C_MARKS):
        return None
    if re.search(r"^void(?:!\w+(?:\.\w+)?)? main\((?:const str\[\] args)?\)", code, re.M) is None:
        return None
    added = []
    modules = module_files(body, earlier)
    if modules is None:
        return None
    # What the other files define counts as defined.
    others = [l for lines in modules.values() for l in lines + [""]]
    need = missing("\n".join(others + body))
    while need:
        name = min(need)  # a fixed order, so the cases do not change between runs
        if not earlier or name not in earlier:
            return None
        added = earlier[name] + [""] + added
        need = missing("\n".join(others + added + body))
    head = []
    if "io." in "\n".join(added + body) and "import std.io;" not in code:
        head = ["import std.io;", ""]
    # The modules of the library that the earlier program imports.
    text = "\n".join(added + body)
    for key, lines in (earlier or {}).items():
        if key.startswith("import ") and lines[0] not in body and lines[0] not in head:
            names = re.findall(r"\w+", lines[0].split("std.")[1])
            module = re.match(r"import std\.\w+", lines[0]).group(0)
            here = any(re.match(rf"{re.escape(module)}\b", line) for line in body)
            if not here and any(re.search(rf"\b{name}[.<]", text) for name in names):
                head = [lines[0]] + (head or [""])
    if not added and not head:
        return body
    rest = [line for line in body if line.strip() != "import std.io;"] if head else body
    lead = 0
    while lead < len(rest) and not rest[lead].strip():
        lead += 1
    # The earlier definitions go after the block, as the book orders a file:
    # `main` first, then what it uses.
    return head + rest[lead:] + ([""] + added[:-1] if added else [])


def replace_line(program, piece):
    """`program` with its one line that starts like the single line of
    `piece` (the same text before `=`) replaced by it, or None."""
    lines = [l for l in piece if l.strip()]
    if not program or len(lines) != 1 or "=" not in lines[0]:
        return None
    head = lines[0].split("=")[0]
    hits = [k for k, l in enumerate(program) if l.split("=")[0] == head]
    if len(hits) != 1:
        return None
    return program[: hits[0]] + lines + program[hits[0] + 1 :]


def expected_run(console, code):
    """The standard input and output a `$ grizzly run` transcript shows."""
    if not console or not console[0].startswith("$ grizzly run"):
        return None
    text = "\n".join(code)
    prompts = re.findall(r'io\.ask_\w+\("((?:[^"\\]|\\.)*)"', text)
    # A program that reads whole lines echoes them in the transcript: a line
    # that no format of the program can write was typed.
    reads_lines = "io.read_line(" in text
    def pattern(f):
        return ".*".join(map(re.escape, re.split(r"\{[^{}]*\}", f.replace("\\n", ""))))

    written = re.findall(r'io\.print(?:ln)?\("((?:[^"\\]|\\.)*)"', text)
    # A line may also be an `io.print` followed by what another call writes.
    starts = re.findall(r'io\.print\("((?:[^"\\]|\\.)*)"', text)
    formats = [re.compile("^" + pattern(f) + "$") for f in written] + [
        re.compile("^" + pattern(a) + pattern(b) + "$") for a in starts for b in written
    ]
    stdin, out, trap = [], "", None
    for line in console[1:]:
        if line.startswith("$ "):
            break
        m = re.match(r"^trap: (\w+) at ", line)
        if m:
            trap = m.group(1)
            break
        prompt = next((p for p in prompts if line.startswith(p)), None)
        if prompt is not None:
            stdin.append(line[len(prompt):])
            out += prompt
            continue
        if reads_lines and not any(f.match(line) for f in formats):
            stdin.append(line)
            continue
        out += line + "\n"
    return stdin, out, trap


def run_args(console):
    """What a `$ grizzly run file.grz` transcript gives the program."""
    return console[0].split()[4:]


def expected_error(console):
    """The first error a transcript shows: its code, its line, and the text
    of that line."""
    code = line = source = None
    for text in console:
        m = re.match(r"^error\[(E\d{4})\]", text)
        if m and code is None:
            code = m.group(1)
        m = re.match(r"^\s*--> [^:]+:(\d+):\d+", text)
        if m and line is None:
            line = int(m.group(1))
        m = re.match(r"^\s*(\d+) \| (.*)$", text)
        if m and source is None and line is not None and int(m.group(1)) == line:
            source = m.group(2)
    return (code, line, source) if code and line else None


def error_line(program, book_line, source):
    """The line of the program where the error is: the line with the text
    the transcript shows, nearest the line the book gives."""
    if source is not None:
        found = [i + 1 for i, l in enumerate(program) if l.rstrip() == source.rstrip()]
        if found:
            return min(found, key=lambda n: abs(n - book_line))
    return book_line


def render(source, kind, body, stdin=(), stdout=None, trap=None, error=None, args=(), files=None):
    tool = "docs/tools/book.py cases" if SOURCE_NAME != "docs/src" else "docs/tools/extract_cases.py"
    head = [f"// Extracted from {SOURCE_NAME}/{source}. Do not edit: run {tool}."]
    if kind == "build":
        head.append("// expect-build")
    if kind == "pass":
        head.append("// expect-exit: 0")
    if args:
        head.append("// args: " + " ".join(args))
    for name, lines in (files or {}).items():
        head.append(f"// file: {name}")
        head += [f"// {line}" for line in lines]
    if stdin:
        head.append("// stdin:")
        head += [f"// {s}" for s in stdin]
    if stdout is not None:
        # Two tasks may write their lines in any order.
        if any("task.group()" in line for line in body):
            head.append("// expect-any-order")
        head.append("// expect-stdout:")
        lines = stdout.split("\n")
        if lines and lines[-1] == "":
            lines.pop()
        head += [f"// {s}".rstrip() if s else "//" for s in lines]
    if trap:
        head.append(f"// expect-trap: {trap}")
    if error:
        code, line = error
        head.append(f"// expect-error: {code} @ {line + len(head) + 2}")
    head.append("")
    return "\n".join(head + body).rstrip("\n") + "\n"


def extract():
    cases, skipped = {}, []
    for chapter in CHAPTERS:
        text = (BOOK / f"{chapter}.md").read_text(encoding="utf-8")
        text = known_part(chapter, text)
        blocks = list(fenced_blocks(text))
        earlier = {}
        last_program = None
        # The file a program of the chapter reads, which the text asks the
        # reader to write first.
        sample = next((body for lang, body, _ in blocks if lang == "text"), None)
        n = 0
        for i, (lang, body, marker) in enumerate(blocks):
            if lang not in (GRIZZLY, "c"):
                continue
            # C blocks still count, so the case names stay stable.
            n += 1
            where = f"{chapter}.md, block {n}"
            program = as_program(body, earlier) if lang == GRIZZLY else None
            if lang == GRIZZLY and marker is None:
                if add_cases(earlier, body):
                    skipped.append(where + " (cases added to the earlier switch)")
                    continue
                pieces = top_level(body)
                for line in body:
                    if re.match(r"^import std\.\w+", line) and line != "import std.io;":
                        earlier["import " + line.split(":")[0].rstrip(";")] = [line]
                replaces = bool(pieces) and all(name in earlier for name in pieces)
                earlier.update(pieces)
                # A piece that rewrites part of the program of a practice
                # chapter and is followed by a transcript: the program as it
                # is now.
                shows = i + 1 < len(blocks) and blocks[i + 1][0] == "console"
                if program is None and shows and replaces and "main" in earlier and "main" not in pieces:
                    program = as_program(earlier["main"] + [""] + body, earlier)
            offset = None
            if program is None and marker == "fail" and lang == GRIZZLY:
                # One line of the latest complete program, written another
                # way: the program with that line changed. The book numbers
                # the error in the whole program.
                program = replace_line(last_program, body)
                if program is None:
                    # A practice shows the whole program at its end.
                    later = (as_program(b, earlier) for l, b, _ in blocks[i + 1:] if l == GRIZZLY)
                    program = replace_line(next((p for p in later if p), None), body)
                offset = 0
            if program is None or marker == "skip":
                skipped.append(where)
                continue
            if marker != "fail":
                last_program = program
            first = next((l for l in body if l.strip() and l.strip() != "import std.io;"), None)
            if offset is None:
                offset = program.index(first) - body.index(first) if first in program else 0
            body = program
            change = CHANGED_FOR_RUN.get((chapter, n))
            if change:
                body = [line.replace(*change) for line in body]
            console = None
            if i + 1 < len(blocks) and blocks[i + 1][0] == "console":
                console = blocks[i + 1][1]
            stem = f"{chapter[:4]}-{n:02d}"
            files = module_files(body, earlier) or {}

            def put(kind, text):
                # A program of several files is a folder with `main.grz`.
                if not files:
                    cases[f"{kind}/{stem}.grz"] = text
                    return
                cases[f"{kind}/{stem}/main.grz"] = text
                for file, lines in files.items():
                    cases[f"{kind}/{stem}/{file}"] = render(f"{chapter}.md", "module", lines)

            shows_error = any(line.startswith("error[") for line in console or [])
            if marker == "fail" or shows_error:
                error = expected_error(console or [])
                if not error:
                    skipped.append(where + " (no error shown)")
                    continue
                line = error_line(body, error[1] + offset, error[2])
                error = (error[0], line)
                put("fail", render(f"{chapter}.md", "fail", body, error=error))
                continue
            run = expected_run(console, body)
            if run is None:
                put("build", render(f"{chapter}.md", "build", body))
                continue
            stdin, out, trap = run
            if marker == "trap" or trap:
                put("trap", render(f"{chapter}.md", "trap", body, stdin=stdin, stdout=out, trap=trap or "?"))
            else:
                args = run_args(console)
                reads = {a: sample for a in args if sample and a.endswith(".txt")}
                put("pass", render(f"{chapter}.md", "pass", body, stdin=stdin, stdout=out, args=args, files=reads))
    return cases, skipped


def main():
    if "--lang" in sys.argv:
        use_language(sys.argv[sys.argv.index("--lang") + 1], sys.argv[sys.argv.index("--src") + 1])
    check = "--check" in sys.argv
    verbose = "-v" in sys.argv
    cases, skipped = extract()
    existing = {p.relative_to(OUT).as_posix(): p for p in OUT.rglob("*.grz")} if OUT.exists() else {}
    stale = sorted(set(existing) - set(cases))
    changed = sorted(k for k, v in cases.items() if k not in existing or existing[k].read_text(encoding="utf-8") != v)
    if check:
        if stale or changed:
            print(f"{OUT.relative_to(ROOT).as_posix()}/ is out of date; run python docs/tools/extract_cases.py")
            for k in stale + changed:
                print("  " + k)
            return 1
        print(f"{OUT.relative_to(ROOT).as_posix()}/ is up to date: {len(cases)} cases")
        return 0
    for k in stale:
        existing[k].unlink()
    for k in changed:
        path = OUT / k
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(cases[k], encoding="utf-8", newline="\n")
    print(f"{len(cases)} cases in {OUT.relative_to(ROOT).as_posix()}/ ({len(changed)} written, {len(stale)} removed), {len(skipped)} pieces skipped")
    if verbose:
        for s in skipped:
            print("  skipped: " + s)
    return 0


if __name__ == "__main__":
    sys.exit(main())
