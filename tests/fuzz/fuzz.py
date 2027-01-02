"""Fuzzing of the compiler and of the programs it makes (IMP-044, ADR-0030).

    python3 tests/fuzz/fuzz.py --seconds 600 [--seed N] [--save-findings DIR]

Makes programs from a seed, and changes the programs of the book and of the
suite, and holds the compiler to four oracles:

  crash      `grizzly build` ends with 0 or 1 within 10 s, never with a panic;
  c          a program it accepts builds with the C compiler's warnings as
             errors;
  sanitizer  the program runs with the address and undefined-behaviour
             sanitizers without a report (a trap is an answer, not a finding);
  release    the development and the release builds print the same and end
             with the same code.

Every finding is reduced by deleting lines while it holds, and reported
with its seed. The integration round (tests/integration/round.py) runs this
for the budget it writes in its report; each finding becomes a bug in the
backlog with a failing case in the acceptance suite. Prints a JSON summary;
exits 1 when something was found.
"""

import argparse
import glob
import json
import os
import random
import re
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
BOOK = os.path.join(ROOT, "tests", "book")
STAGES = os.path.join(ROOT, "tests", "etapa-*")
COMPILE_LIMIT = 10
RUN_LIMIT = 10
SANITIZERS = "-fsanitize=address,undefined -fno-sanitize-recover=all"
WARNINGS = "-Wall -Wextra -Werror"


def grizzly_path():
    exe = "grizzly.exe" if os.name == "nt" else "grizzly"
    return os.path.join(ROOT, "target", "debug", exe)


# ---------------------------------------------------------------- generator


class Gen:
    """A random program inside what the stage's book covers, above all
    references: `ref` and `const ref` parameters and results, `ref?`
    locals, slices, `&` arguments, and the shapes the borrow checker reasons
    about (an origin changed while a reference to it lives, across blocks,
    loops, `break`, `defer` and `try`). Most programs are meant to compile;
    some are meant to be refused, and both are useful."""

    def __init__(self, seed):
        self.r = random.Random(seed)
        self.lines = []
        self.depth = 1
        self.n = 0
        self.u32s = []
        self.arrays = []  # (name, length)
        self.lists = []
        self.maps = []  # (name, heap)
        self.refs = []  # u32 references in scope: (name, origin)

    def fresh(self, base):
        self.n += 1
        return f"{base}{self.n}"

    def emit(self, text):
        self.lines.append("    " * self.depth + text)

    def const(self):
        return str(self.r.choice([0, 1, 2, 3, 7, 10, 100, 255, 65535, 4294967295, self.r.randrange(1 << 32)]))

    def index(self, n):
        roll = self.r.random()
        if roll < 0.9:
            return str(self.r.randrange(n))
        if roll < 0.905:
            return str(n)
        if self.u32s:
            return f"usize({self.r.choice(self.u32s)})"
        return str(self.r.randrange(n))

    def atom(self):
        choices = [self.const]
        if self.u32s:
            choices += [lambda: self.r.choice(self.u32s)] * 6
        if self.arrays:
            choices.append(self.field_read)
        if self.refs:
            choices.append(lambda: self.r.choice(self.refs)[0])
        return self.r.choice(choices)()

    def field_read(self):
        name, n = self.r.choice(self.arrays)
        return f"{name}[{self.index(n)}].{self.r.choice(['a', 'b'])}"

    def expr(self, depth=0):
        if depth > 2 or self.r.random() < 0.4:
            return self.atom()
        op = self.r.choice(["+", "-", "*", "/", "%", "&", "|", "^"])
        a, b = self.expr(depth + 1), self.expr(depth + 1)
        # Two constants make a constant, which the compiler checks itself.
        if not re.search("[a-z]", a + b) and (self.u32s or self.arrays):
            a = self.r.choice(self.u32s) if self.u32s else self.field_read()
        mode = self.r.choice(["", "", "wrap", "sat"]) if op in "+-*" else ""
        if mode:
            return f"{mode}({a} {op} {b})"
        return f"({a} {op} {b})"

    def stmt(self, budget):
        kinds = [self.assign, self.assign, self.print_, self.declare]
        if self.arrays:
            kinds += [self.ref_local, self.ref_local, self.find_some, self.optional_ref, self.loop, self.field_write, self.call_bump]
        if self.lists:
            kinds += [self.list_op, self.list_op]
        if self.maps:
            kinds += [self.map_op, self.map_op, self.map_edit]
        if self.u32s:
            kinds += [self.closure, self.kept]
        kinds += [self.chain, self.letters, self.text]
        if budget > 2:
            kinds += [self.block_defer, self.if_]
        self.r.choice(kinds)(budget)

    def body(self, budget):
        # What a block declares ends with it.
        u32s = list(self.u32s)
        for _ in range(self.r.randrange(1, 4)):
            self.stmt(budget - 1)
        self.u32s = u32s

    def assign(self, budget):
        if not self.u32s:
            return self.declare(budget)
        self.emit(f"{self.r.choice(self.u32s)} = {self.expr()};")

    def declare(self, budget):
        name = self.fresh("x")
        self.emit(f"u32 {name} = {self.expr()};")
        self.u32s.append(name)

    def print_(self, budget):
        vals = [self.atom() for _ in range(self.r.randrange(1, 4))]
        vals = [v for v in vals if not v.isdigit()] or ["u32(1)"]
        self.emit('io.println("' + " ".join("{}" for _ in vals) + '", ' + ", ".join(vals) + ");")

    def field_write(self, budget):
        name, n = self.r.choice(self.arrays)
        self.emit(f"{name}[{self.index(n)}].{self.r.choice(['a', 'b'])} = {self.expr()};")

    def call_bump(self, budget):
        name, n = self.r.choice(self.arrays)
        self.emit(f"bump(&{name}[{self.index(n)}], {self.expr()});")

    def ref_local(self, budget):
        name, n = self.r.choice(self.arrays)
        r = self.fresh("r")
        kind = self.r.choice(["pick", "direct", "field"])
        if kind == "pick":
            self.emit(f"ref Item {r} = pick(&{name}, {self.index(n)});")
            fields = [f"{r}.a", f"{r}.b"]
        elif kind == "direct":
            self.emit(f"ref Item {r} = &{name}[{self.index(n)}];")
            fields = [f"{r}.a", f"{r}.b"]
        else:
            self.emit(f"ref u32 {r} = larger(&{name}[{self.index(n)}]);")
            fields = [r]
            self.refs.append((r, name))
        # The origin is not read while the reference lives, except where the
        # program means to be refused.
        hidden = (name, n)
        self.arrays = [a for a in self.arrays if a != hidden]
        for _ in range(self.r.randrange(1, 4)):
            target = self.r.choice(fields)
            if self.r.random() < 0.08:
                # The origin changes while the reference lives: refused
                # when the reference is used after it.
                self.emit(f"{name}[{self.index(n)}].a = {self.expr()};")
            elif self.r.random() < 0.1:
                other = self.fresh("m")
                self.emit(f"Item[{n}] {other} = {name};")
            else:
                self.emit(f"{target} = {self.expr()};")
        self.arrays.append(hidden)
        self.refs = [x for x in self.refs if x[0] != r]

    def find_some(self, budget):
        name, n = self.r.choice(self.arrays)
        s = self.fresh("s")
        self.emit(f"if (find(&{name}, {self.expr()}) is some {s}) {{")
        self.depth += 1
        self.emit(f"{s}.b = {self.expr()};")
        if self.r.random() < 0.2:
            self.emit(f"{name}[0].b = 1;")
            self.emit(f"{s}.a = 2;")
        self.depth -= 1
        self.emit("}")

    def optional_ref(self, budget):
        name, n = self.r.choice(self.arrays)
        o, t = self.fresh("o"), self.fresh("t")
        self.emit(f"ref? Item {o} = find(&{name}, {self.expr()});")
        self.emit(f"switch ({o}) {{")
        self.depth += 1
        self.emit(f"case some {t}: {t}.a = {self.expr()};")
        self.emit('case none: io.println("none");')
        self.depth -= 1
        self.emit("}")
        if self.r.random() < 0.5:
            self.emit(f"ref Item {self.fresh('e')} = find(&{name}, {self.expr()}) else {{")
            self.depth += 1
            self.emit("return;")
            self.depth -= 1
            self.emit("}")

    def loop(self, budget):
        name, n = self.r.choice(self.arrays)
        i = self.fresh("i")
        self.emit(f"for ({i} in 0..{name}.len()) {{")
        self.depth += 1
        r = self.fresh("r")
        self.emit(f"ref Item {r} = pick(&{name}, {i});")
        self.emit(f"{r}.a = {self.r.choice(['wrap', 'sat', ''])}({r}.a + {self.expr()});")
        if self.r.random() < 0.4:
            self.emit(f"if ({r}.b > {self.const()}) {{")
            self.depth += 1
            self.emit(self.r.choice(["break;", "continue;"]))
            self.depth -= 1
            self.emit("}")
        if budget > 1 and self.r.random() < 0.5:
            # The body leaves the array alone while `r` lives.
            hidden = (name, n)
            self.arrays = [a for a in self.arrays if a != hidden]
            self.body(budget - 1)
            self.arrays.append(hidden)
        self.depth -= 1
        self.emit("}")

    def list_op(self, budget):
        name = self.r.choice(self.lists)
        k = self.r.randrange(4)
        if k == 0:
            self.emit(f"try {name}.push({self.expr()}) else {{")
            self.depth += 1
            self.emit('io.println("full");')
            self.depth -= 1
            self.emit("}")
        elif k == 1:
            v = self.fresh("v")
            self.emit(f"if ({name}.pop() is some {v}) {{")
            self.depth += 1
            self.emit(f'io.println("{{}}", {v});')
            self.depth -= 1
            self.emit("}")
        elif k == 2:
            self.emit(f'io.println("{{}}", {name}.len());')
        else:
            v = self.fresh("v")
            self.emit(f"for ({v} in {name}) {{")
            self.depth += 1
            self.emit(f'io.println("{{}}", {v});')
            if self.r.random() < 0.2:
                self.emit(f"try {name}.push(1) else {{ return; }}")
            self.depth -= 1
            self.emit("}")

    def map_op(self, budget):
        name, _ = self.r.choice(self.maps)
        k = self.r.randrange(4)
        if k == 0:
            self.emit(f"try {name}.put({self.expr()} % 16, {self.expr()}) else {{")
            self.depth += 1
            self.emit('io.println("full");')
            self.depth -= 1
            self.emit("}")
        elif k == 1:
            v = self.fresh("v")
            self.emit(f"if ({name}.remove({self.expr()} % 16) is some {v}) {{")
            self.depth += 1
            self.emit(f'io.println("{{}}", {v});')
            self.depth -= 1
            self.emit("}")
        elif k == 2:
            self.emit(f'io.println("{{}} {{}}", {name}.len(), {name}.has({self.expr()} % 16));')
        else:
            v = self.fresh("v")
            self.emit(f"if ({name}.get({self.expr()} % 16) is some {v}) {{")
            self.depth += 1
            self.emit(f'io.println("{{}}", {v});')
            self.depth -= 1
            self.emit("}")

    def map_edit(self, budget):
        name, _ = self.r.choice(self.maps)
        e = self.fresh("e")
        self.emit(f"ref u32 {e} = {name}.edit({self.expr()} % 16) else {{")
        self.depth += 1
        self.emit("return;")
        self.depth -= 1
        self.emit("}")
        if self.r.random() < 0.25:
            # A put that may move every value while the reference lives.
            self.emit(f"try {name}.put({self.expr()} % 16, 1) else {{ return; }}")
        self.emit(f"{e} = {self.expr()};")

    def pure(self, x):
        """A number made from `x` and constants, which never stops."""
        a = self.r.choice([x, f"wrap({x} + {self.const()})", f"({x} ^ {self.const()})"])
        return self.r.choice([a, f"sat({a} * {self.r.randrange(1, 9)})", f"({a} % {self.r.randrange(1, 99)})"])

    def test_of(self, x):
        return f"{self.pure(x)} {self.r.choice(['<', '>=', '==', '!='])} {self.const()}"

    def closure(self, budget):
        """A closure that reads or changes a variable, called by its name and
        handed over; sometimes the variable is touched in between."""
        held, f = self.r.choice(self.u32s), self.fresh("f")
        if self.r.random() < 0.5:
            self.emit(f"u32 fn(u32) {f} = x => {self.r.choice(['wrap', 'sat'])}({self.pure('x')} + {held});")
            uses = [f'io.println("{{}}", {f}({self.expr()}));', f'io.println("{{}}", twice({f}, {self.expr()}));']
            uses.append(f'io.println("{{}}", inlined({f}, {self.expr()}));')
        else:
            self.emit(f"void fn(u32) {f} = x => {{ {held} = wrap({held} + {self.pure('x')}); }};")
            uses = [f"{f}({self.r.randrange(9)});", f"each(3, {f});"]
        for _ in range(self.r.randrange(1, 4)):
            self.emit(self.r.choice(uses))
            if self.r.random() < 0.08:
                self.emit(f"{held} = {self.const()};")

    def kept(self, budget):
        """A closure that takes copies with it, moved and called later."""
        held, c = self.r.choice(self.u32s), self.fresh("c")
        size = self.r.choice(["auto", "auto", "auto", "auto", "4", "4", "8", "8", "2"])
        self.emit(f"Closure<u32 fn(u32), {size}> {c} = [{held}] x => wrap({self.pure('x')} + {held});")
        self.emit(f"{held} = {self.expr()};")
        self.emit(f'io.println("{{}} {{}}", {c}({self.expr()}), twice({c}, 5));')
        if self.r.random() < 0.3:
            d = self.fresh("c")
            self.emit(f"auto {d} = {c};")
            self.emit(f'io.println("{{}}", {self.r.choice([d, d, d, c])}(1));')

    def chain(self, budget):
        """An iterator of a list, of a slice or of a struct, with a few
        methods after it."""
        first = [f"down({self.r.randrange(12)})"]
        first += [f"{l}.iter()" for l in self.lists]
        first += [f"{a}.iter().map<u32>(it => it.a)" for a, _ in self.arrays]
        text = self.r.choice(first)
        if self.r.random() < 0.3:
            it = self.fresh("it")
            self.emit(f"auto {it} = {text};")
            text = it
        for _ in range(self.r.randrange(0, 4)):
            text += self.r.choice([
                f".filter(x => {self.test_of('x')})",
                f".map<u32>(x => {self.pure('x')})",
                f".limit({self.r.randrange(6)})",
                f".skip({self.r.randrange(6)})",
            ])
        k = self.r.randrange(5)
        if k == 0:
            self.emit(f'io.println("{{}}", {text}.count());')
        elif k == 1:
            self.emit(f"io.println(\"{{}}\", {text}.{self.r.choice(['any', 'all'])}(x => {self.test_of('x')}));")
        elif k == 2:
            v = self.fresh("v")
            self.emit(f"if ({text}.find(x => {self.test_of('x')}) is some {v}) {{")
            self.emit(f'    io.println("{{}}", {v});')
            self.emit("}")
        elif k == 3 and self.lists:
            self.emit(f"try {self.r.choice(self.lists)}.add_all({text}) else {{")
            self.emit('    io.println("full");')
            self.emit("}")
        else:
            v = self.fresh("v")
            self.emit(f"for ({v} in {text}) {{")
            self.emit(f'    io.println("{{}}", {v});')
            if self.u32s and self.r.random() < 0.4:
                self.emit(f"    {self.r.choice(self.u32s)} = {v};")
            if self.r.random() < 0.3:
                self.emit(f"    if ({self.test_of(v)}) {{ {self.r.choice(['break', 'continue'])}; }}")
            self.emit("}")

    def letters(self, budget):
        """The letters of a text, one by one, into another."""
        text = "".join(self.r.choice("abz 09éãß界語😀\u0301") for _ in range(self.r.randrange(0, 12)))
        t, r = self.fresh("t"), self.fresh("r")
        size = self.r.choice([4, 16, 64])
        self.emit(f'Text<{size}> {t} = "";')
        self.emit(f'for ({r} in "{text}".runes()) {{')
        edge = self.r.choice(["'z'", "'é'", "'語'"])
        self.emit(f"    if ({r} {self.r.choice(['<', '>', '==', '!='])} {edge}) {{ continue; }}")
        if self.r.random() < 0.5:
            self.emit(f"    {r} = rune.from(wrap(u32({r}) + {self.r.choice(['1', '32', '55000', '4294967295'])})) else 'x';")
        self.emit(f'    try {t}.push({r}) else {{ io.println("full"); }}')
        self.emit("}")
        self.emit(f'io.println("{{{t}}} {{}} {{}}", {t}.len(), {t}.runes().count());')

    def text(self, budget):
        """A text compared, searched, cut in parts and changed."""
        def some(most):
            return "".join(self.r.choice("aab, B=é語 ") for _ in range(self.r.randrange(0, most)))
        t, p, q, w = (self.fresh(n) for n in "tpqw")
        self.emit(f'Text<{self.r.choice([24, 40, 64])}> {t} = "{some(8)}";')
        self.emit(f'str {p} = "{some(3)}";')
        self.emit(f'io.println("{{}} {{}} {{}}", {t} == {p}, {t} < {p}, {t}.contains({p}));')
        self.emit(f"if ({t}.{self.r.choice(['find', 'find_last'])}({p}) is some {q}) {{")
        self.emit(f'    io.println("{{}}|{{}}", {t}[0..{q}], {t}[{q}..{t}.len()].trim());')
        self.emit("}")
        change = self.r.choice([
            f"try {t}.replace({p}, \"{some(4)}\") else {{ io.println(\"full\"); }}",
            f"try {t}.replace_first({p}, \"{some(4)}\") else {{ io.println(\"full\"); }}",
            f"{t}.upper_ascii();",
        ])
        inside = self.r.random() < 0.1
        if not inside:
            self.emit(change)
        parts = self.r.choice(["words()", "lines()", f"split({p})", f"split(\"{some(3)}\")"])
        self.emit(f"for ({w} in {t}.{parts}{self.r.choice(['', '.skip(1)', '.limit(2)'])}) {{")
        self.emit(f'    io.println("[{{}}] {{}}", {w}, {w}.eq_nocase_ascii({p}));')
        if inside:
            self.emit(f"    {change}")
        self.emit("}")

    def block_defer(self, budget):
        self.emit("{")
        self.depth += 1
        self.emit(f'defer io.println("{{}}", {self.atom()});')
        self.body(budget - 1)
        self.depth -= 1
        self.emit("}")

    def if_(self, budget):
        self.emit(f"if ({self.atom()} > {self.atom()}) {{")
        self.depth += 1
        self.body(budget - 1)
        self.depth -= 1
        self.emit("} else {")
        self.depth += 1
        self.body(budget - 1)
        self.depth -= 1
        self.emit("}")

    def program(self):
        head = [
            "import std.io;",
            "import std.mem;",
            "import std.list: List;",
            "import std.map: Map;",
            "import std.closure: Closure;",
            "import std.text: Text;",
            "",
            "struct Item {",
            "    u32 a;",
            "    u32 b;",
            "}",
            "",
            "ref Item pick(ref Item[] all, usize i) {",
            "    return &all[i % all.len()];",
            "}",
            "",
            "ref u32 larger(ref Item it) {",
            "    if (it.a >= it.b) {",
            "        return &it.a;",
            "    }",
            "    return &it.b;",
            "}",
            "",
            "ref? Item find(ref Item[] all, u32 a) {",
            "    for (i in 0..all.len()) {",
            "        if (all[i].a == a) {",
            "            return &all[i];",
            "        }",
            "    }",
            "    return none;",
            "}",
            "",
            "void bump(ref Item it, u32 amount) {",
            "    it.b = wrap(it.b + amount);",
            "}",
            "",
            "u32 twice(u32 fn(u32) f, u32 x) {",
            "    return f(f(x));",
            "}",
            "",
            "u32 inlined<F: u32 fn(u32)>(F f, u32 x) {",
            "    return f(x) ^ f(1);",
            "}",
            "",
            "void each(u32 n, void fn(u32) f) {",
            "    for (i in 0..n) {",
            "        f(i);",
            "    }",
            "}",
            "",
            "struct Down : Iterator<u32> {",
            "    u32 left;",
            "    u32? next(ref Self it) {",
            "        if (it.left == 0) {",
            "            return none;",
            "        }",
            "        it.left -= 1;",
            "        return it.left;",
            "    }",
            "}",
            "",
            "Down down(u32 left) {",
            "    return { .left = left };",
            "}",
            "",
            "void main() {",
        ]
        for _ in range(self.r.randrange(1, 3)):
            name, n = self.fresh("arr"), self.r.randrange(1, 5)
            items = ", ".join(f"{{ .a = {self.r.randrange(4)}, .b = {self.const()} }}" for _ in range(n))
            self.emit(f"Item[{n}] {name} = {{ {items} }};")
            self.arrays.append((name, n))
        if self.r.random() < 0.6:
            name = self.fresh("l")
            if self.r.random() < 0.5:
                self.emit(f"List<u32, 4> {name} = {{}};")
            else:
                self.emit(f"List<u32> {name} = list.new(mem.heap);")
            self.lists.append(name)
        if self.r.random() < 0.6:
            name = self.fresh("mp")
            if self.r.random() < 0.5:
                self.emit(f"Map<u32, u32, 8> {name} = {{}};")
                self.maps.append((name, False))
            else:
                self.emit(f"Map<u32, u32> {name} = map.new(mem.heap);")
                self.maps.append((name, True))
        for _ in range(self.r.randrange(3, 12)):
            self.stmt(3)
        return "\n".join(head + self.lines + ["}", ""])


# ---------------------------------------------------------------- mutator


TOKEN = re.compile(r"[A-Za-z_][A-Za-z0-9_]*|\d+|\"(?:[^\"\\]|\\.)*\"|'(?:[^'\\]|\\.)*'|\S")
SWAPS = [("&", ""), ("const ", ""), ("ref ", "const ref "), ("const ref ", "ref "), ("ref ", ""), ("u32", "u8"), ("<", "<="), ("+", "-"), ("wrap", "sat")]
LIMITS = ["0", "1", "255", "256", "65535", "4294967295", "4294967296", "18446744073709551615"]


def book_programs():
    """The programs of the book, and the ones of the suite of each stage."""
    files = []
    for folder in [BOOK] + sorted(glob.glob(STAGES)):
        for kind in ("pass", "trap"):
            for path in sorted(glob.glob(os.path.join(folder, kind, "*.grz"))):
                with open(path, encoding="utf-8") as f:
                    text = f.read()
                # Programs that read the input would wait for it.
                if "read_line" in text or "stdin" in text:
                    continue
                # One for a chip may count on its single processor, as the
                # order of two priorities does.
                target = re.search(r"^// target: (.*)$", text, re.M)
                if target and "host" not in target.group(1):
                    continue
                files.append(text)
    return files


# How deep the code gets where a number was: inside the limits of Chapter 4
# and past them.
DEPTHS = [3, 100, 240, 300, 5_000, 20_000]


def mutate(text, r):
    lines = text.split("\n")
    for _ in range(r.randrange(1, 4)):
        body = [i for i, l in enumerate(lines) if l.strip() and not l.strip().startswith("//")]
        if not body:
            break
        i = r.choice(body)
        k = r.randrange(7)
        if k == 0:
            del lines[i]
        elif k == 1:
            lines.insert(i, lines[i])
        elif k == 2:
            j = r.choice(body)
            lines[i], lines[j] = lines[j], lines[i]
        elif k == 3:
            a, b = r.choice(SWAPS)
            if a in lines[i]:
                lines[i] = lines[i].replace(a, b, 1)
        elif k == 4:
            nums = list(re.finditer(r"\b\d+\b", lines[i]))
            if nums:
                m = r.choice(nums)
                lines[i] = lines[i][: m.start()] + r.choice(LIMITS) + lines[i][m.end():]
        elif k == 5:
            nums = list(re.finditer(r"\b\d+\b", lines[i]))
            if nums:
                m = r.choice(nums)
                n = r.choice(DEPTHS)
                deep = r.choice(["(" * n + m.group(0) + ")" * n, m.group(0) + " + 0" * n])
                lines[i] = lines[i][: m.start()] + deep + lines[i][m.end():]
        else:
            names = [t for t in TOKEN.findall(lines[i]) if re.match(r"[a-z_]\w*$", t)]
            others = [t for t in TOKEN.findall(text) if re.match(r"[a-z_]\w*$", t)]
            if names and others:
                lines[i] = re.sub(r"\b" + re.escape(r.choice(names)) + r"\b", r.choice(others), lines[i], count=1)
    return "\n".join(lines)


# ---------------------------------------------------------------- oracles

# A program may ask for more memory than there is, as one whose text grows by
# itself at each turn: it gets the error of the allocator, and no report.
ASAN_OPTIONS = "detect_leaks=1:allocator_may_return_null=1"


def run(cmd, limit, env=None, cwd=None):
    try:
        p = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=limit, cwd=cwd,
                           env=dict(os.environ, **(env or {})))
        return p.returncode, p.stdout.decode("utf-8", "replace"), p.stderr.decode("utf-8", "replace"), False
    except subprocess.TimeoutExpired:
        return None, "", "", True


def judge(text, grizzly, work, sanitizers=True):
    """The first oracle the program breaks, as (oracle, detail), or None;
    and whether the compiler accepted the program."""
    found, _ = judged(text, grizzly, work, sanitizers)
    return found


def judged(text, grizzly, work, sanitizers=True):
    src = os.path.join(work, "case.grz")
    with open(src, "w", encoding="utf-8") as f:
        f.write(text)
    dev = os.path.join(work, "dev")
    rel = os.path.join(work, "rel")
    flags = WARNINGS + (" " + SANITIZERS if sanitizers else "")
    code, out, err, hang = run([grizzly, "check", src], COMPILE_LIMIT)
    if hang:
        return ("crash", "the compiler did not end within 10 s"), False
    if code not in (0, 1) or "panicked" in err:
        return ("crash", f"exit {code}\n{err[-2000:]}"), False
    if code == 1:
        return None, False
    ends = []
    for exe, extra in ((dev, []), (rel, ["--release"])):
        code, out, err, hang = run([grizzly, "build", src, "-o", exe] + extra, COMPILE_LIMIT * 6, env={"GRIZZLY_CFLAGS": flags})
        if hang:
            return ("crash", "the build did not end"), True
        if code != 0:
            if "panicked" in err:
                return ("crash", err[-2000:]), True
            # A list of gigabytes in a function fits no stack, and Clang says
            # so of a frame over 4 GB: as the overflow below, no defect.
            if "-Wframe-larger-than" in err and err.count("error: ") == 2:
                ends.append(("hang", "", ""))
                continue
            return ("c", err[-2000:]), True
        code, out, err, hang = run([exe], RUN_LIMIT, env={"ASAN_OPTIONS": ASAN_OPTIONS})
        if hang:
            ends.append(("hang", "", ""))
            continue
        trap = re.search(r"trap: \w+", err)
        # A trap ends the program where it is, with what it holds: a leak
        # after it is no defect.
        leak = "LeakSanitizer" in err and not trap
        # A recursion with no end fills the stack in any language.
        if "AddressSanitizer: stack-overflow" in err:
            ends.append(("hang", "", ""))
            continue
        if "ERROR: AddressSanitizer" in err or "runtime error:" in err or leak:
            return ("sanitizer", err[-2000:]), True
        # The leak report after a trap would change the exit code.
        ends.append((101 if trap else code, out, trap.group(0) if trap else ""))
    # A build that runs out of time says nothing about the other: the
    # development build is many times slower.
    if ends[0] != ends[1] and all(e[0] != "hang" for e in ends):
        return ("release", f"development: {ends[0]}\nrelease: {ends[1]}"), True
    return None, True


def kind_of(oracle, detail):
    """What tells two findings of one oracle apart: the C compiler's warning,
    the sanitizer's kind of report, the first line of a panic. Findings of
    the same kind are one defect, reported once."""
    patterns = {
        "c": [r"\[-W[^\]]*\]", r"error: [^\n]*"],
        "sanitizer": [r"AddressSanitizer: [\w-]+", r"LeakSanitizer", r"runtime error: [^\n0-9]*"],
        "crash": [r"panicked at [^\n]*", r"did not end[^\n]*"],
    }
    for pattern in patterns.get(oracle, []):
        m = re.search(pattern, detail)
        if m:
            return m.group(0)
    return oracle


def reduce(text, oracle, kind, grizzly, work, deadline):
    """Deletes pieces of lines, halving their size, while the same oracle
    breaks the same way."""
    lines = text.split("\n")
    chunk = max(1, len(lines) // 4)
    while chunk >= 1 and time.time() < deadline:
        i = 0
        while i < len(lines) and time.time() < deadline:
            candidate = lines[:i] + lines[i + chunk:]
            found = judge("\n".join(candidate), grizzly, work)
            if found and found[0] == oracle and kind_of(*found) == kind:
                lines = candidate
            else:
                i += chunk
        chunk //= 2
    return "\n".join(lines)


def fuzz(seconds, seed, grizzly=None, reduce_seconds=60, log=None):
    grizzly = grizzly or grizzly_path()
    r = random.Random(seed)
    book = book_programs()
    work = tempfile.mkdtemp(prefix="grizzly-fuzz-")
    start = time.time()
    counts = {"generated": 0, "mutated": 0, "accepted": 0, "refused": 0}
    findings = []
    seen = set()
    try:
        while time.time() - start < seconds:
            program_seed = r.randrange(1 << 32)
            if book and r.random() < 0.3:
                text = mutate(r.choice(book), random.Random(program_seed))
                origin = "mutated"
            else:
                text = Gen(program_seed).program()
                origin = "generated"
            counts[origin] += 1
            found, accepted = judged(text, grizzly, work)
            counts["accepted" if accepted else "refused"] += 1
            if found is None:
                continue
            oracle, detail = found
            key = (oracle, kind_of(oracle, detail))
            if key in seen:
                continue
            seen.add(key)
            small = reduce(text, oracle, key[1], grizzly, work, time.time() + reduce_seconds)
            findings.append({"oracle": oracle, "origin": origin, "seed": program_seed, "program": small, "detail": detail})
            if log:
                log(f"finding: {oracle} (seed {program_seed})")
    finally:
        shutil.rmtree(work, ignore_errors=True)
    return {
        "seconds": seconds,
        "elapsed": round(time.time() - start),
        "seed": seed,
        **counts,
        "findings": findings,
    }


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--seconds", type=int, default=600)
    p.add_argument("--seed", type=int, default=None)
    p.add_argument("--grizzly", default=None, help="the compiler to attack (default: target/debug)")
    p.add_argument("--save-findings", metavar="DIR", help="write each finding's program to DIR")
    args = p.parse_args(argv)
    seed = args.seed if args.seed is not None else random.randrange(1 << 32)
    result = fuzz(args.seconds, seed, args.grizzly, log=lambda m: print(m, file=sys.stderr))
    if args.save_findings:
        os.makedirs(args.save_findings, exist_ok=True)
        for n, f in enumerate(result["findings"], 1):
            with open(os.path.join(args.save_findings, f"{n:03}-{f['oracle']}.grz"), "w", encoding="utf-8") as out:
                out.write(f"// {f['oracle']}, seed {f['seed']}\n" + f["program"])
    print(json.dumps(result, indent=2))
    return 1 if result["findings"] else 0


if __name__ == "__main__":
    sys.exit(main())
