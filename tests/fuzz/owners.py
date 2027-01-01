"""Random programs that mix owners and references (rules 11 to 13 of
specs/035-measures, IMP-067).

    python3 tests/fuzz/owners.py [--seconds 60] [--seed N] [--jobs 4]
                                 [--save-findings DIR]

Each program has functions made of lists, texts, structs that hold them, a
pool, slices, closures, iterators and values with no name, written at random:
one line uses, moves and changes the same values. No model says which lines
are right. The compiler says it: a statement it refuses is taken out until it
accepts the program, and then what is left has to be safe. Three oracles hold
it to that:

  sanitizer  the development build runs under the address and
             undefined-behaviour sanitizers without a report;
  release    the release build, with no sanitizer and so with other bytes in
             the memory that nobody wrote, prints the same;
  order      a line whose parts change what the next ones read gives the same
             as its parts computed one by one, from left to right.

A crash of the compiler and a warning of the C compiler are findings too, as
in fuzz.py. A finding is reduced by taking statements out while it holds. The program of a seed is always the same for
one compiler: what it refuses is part of the answer. Prints what it found;
exits 1 when it found something.
"""

import argparse
import concurrent.futures
import json
import os
import random
import re
import shutil
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fuzz import ASAN_OPTIONS, COMPILE_LIMIT, RUN_LIMIT, SANITIZERS, WARNINGS, grizzly_path, kind_of, run  # noqa: E402

FUNCTIONS = 6
ROUNDS = 40  # how many times a program is given to the compiler to be refused

HEAD = """import std.io;
import std.list: List;
import std.mem;
import std.text: Text;

struct Bag {
    u32 mark;
    List<u32> xs;
    Text name;
}

struct Work {
    u32 fn(u32) go;
    const u32[] on;
}

struct View : Show {
    const u32[] xs;
    u32 n;

    void show(const ref Self view, ref io.Writer out) {
        out.print("[{view.n} {}]", sum(view.xs, 0));
    }
}

struct Both {
    const u32[] view;
    str part;
    List<u32> xs;
    Text name;
}

struct Three {
    u32 a;
    u32 b;
    u32 c;
}

struct Count {
    u32 n;
    u32[2] seen;
}

pool Kept : Bag[4];

List<u32> numbers(u32 n) {
    List<u32> xs = list.new(mem.heap);
    for (i in 0..n % 6 + 1) {
        try xs.push(wrap(n + i)) else { return xs; }
    }
    return xs;
}

Text word(u32 n) {
    Text t = text.new(mem.heap);
    for (i in 0..n % 5 + 1) {
        str part = "ab";
        if (i % 2 == 1) {
            part = "é ";
        }
        try t.append(part) else { return t; }
    }
    return t;
}

Text<24> small(u32 n) {
    Text<24> t = "";
    for (_ in 0..n % 4 + 1) {
        try t.append("xyz ") else { return t; }
    }
    return t;
}

Bag bag(u32 n) {
    return { .mark = n, .xs = numbers(n), .name = word(n) };
}

u32 grow(ref List<u32> xs) {
    for (i in 0..u32(40)) {
        try xs.push(i) else { return 0; }
    }
    return 1;
}

u32 renew(ref List<u32> xs) {
    xs = numbers(3);
    return 2;
}

u32 put(ref Text t) {
    for (_ in 0..30) {
        try t.append("long") else { return 0; }
    }
    return 3;
}

u32 rename(ref Text t) {
    t = word(2);
    return 4;
}

u32 change(ref Bag b) {
    b = bag(b.mark % 7);
    return grow(&b.xs);
}

u32 end(List<u32> xs) {
    return u32(xs.len());
}

u32 end_text(Text t) {
    return u32(t.len());
}

u32 end_bag(Bag b) {
    return u32(b.xs.len());
}

u32 sum(const u32[] xs, u32 n) {
    u32 all = n;
    for (x in xs) {
        all = wrap(all * 3 + x);
    }
    return all;
}

u32 bytes(str s, u32 n) {
    u32 all = n;
    for (b in s) {
        all = wrap(all * 3 + u32(b));
    }
    return all;
}

u32 lent(const ref List<u32> xs, u32 n) {
    return sum(xs, n);
}

u32 lent_text(const ref Text t, u32 n) {
    return bytes(t, n);
}

u32 lent_bag(const ref Bag b, u32 n) {
    return sum(b.xs, bytes(b.name, n));
}

str? head(str s) {
    if (s.len() == 0) {
        return none;
    }
    return s[0..s.len()];
}

str longer(str a, str b) {
    if (a.len() > b.len()) {
        return a;
    }
    return b;
}

const u32[] tail(const u32[] xs) {
    return xs[xs.len() / 2..xs.len()];
}

u32 bump(ref u32 n) {
    n = wrap(n + 1);
    return n;
}

u32 bump_count(ref Count c) {
    c.n = wrap(c.n + 1);
    c.seen[0] = wrap(c.seen[0] + 2);
    return c.n;
}

u32 three(u32 a, u32 b, u32 c) {
    return wrap(a * 100 + b * 10 + c);
}

u32 counted(Count a, u32 b, Count c) {
    return wrap(a.n * 1000 + a.seen[0] * 100 + b * 10 + c.n + c.seen[0]);
}

u32 of_three(Three t) {
    return three(t.a, t.b, t.c);
}

u32 of_array(u32[3] t) {
    return three(t[0], t[1], t[2]);
}

u32 twice(u32 fn(u32) f, u32 x) {
    return wrap(f(x) + f(1));
}

void same(u32 one, u32 other) {
    if (one != other) {
        io.println("ORDER {one} {other}");
    }
}
"""


# ---------------------------------------------------------------- generator


class Block:
    """A statement with statements inside: `if (…) {`, its lines, `}`."""

    def __init__(self, head, body, tail="}"):
        self.head, self.body, self.tail = head, body, tail


class Maker:
    """The statements of one function. It follows the names that are in scope
    and their types, and no more: whether a name still has a value, and what
    refers to it, is for the compiler to say."""

    KINDS = ("list", "text", "small", "bag", "both", "view", "str", "number", "ref_list", "ref_text", "words", "look",
             "work")

    def __init__(self, seed):
        self.r = random.Random(seed)
        self.names = {k: [] for k in self.KINDS}
        self.n = 0

    def name(self, kind):
        self.n += 1
        return f"{kind[0]}{self.n}"

    def add(self, kind, name):
        self.names[kind].append(name)

    def has(self, *kinds):
        return [n for k in kinds for n in self.names[k]]

    def seed(self):
        return str(self.r.randrange(12))

    # Places: where a list or a text is, to be read, lent, moved or changed.

    def list_place(self):
        places = self.has("list", "ref_list") * 3 + [f"{b}.xs" for b in self.has("bag", "both")]
        return self.r.choice(places) if places else None

    def text_place(self):
        places = self.has("text", "ref_text") * 3 + [f"{b}.name" for b in self.has("bag", "both")]
        return self.r.choice(places) if places else None

    # Values.

    def view(self):
        r, at = self.r, self.list_place()
        ways = [f"numbers({self.seed()})[0..1]", f"numbers({self.seed()})", f"tail(numbers({self.seed()}))",
                f"bag({self.seed()}).xs[0..1]"]
        if at:
            ways += [f"{at}[0..{at}.len()]", f"{at}[{at}.len() / 2..{at}.len()]", at, f"tail({at})"] * 3
        ways += self.has("view") * 3 + [f"{b}.view" for b in self.has("both")] + [f"{v}.xs" for v in self.has("look")]
        ways += [f"{w}.on" for w in self.has("work")]
        return r.choice(ways)

    def string(self):
        r, at = self.r, self.text_place()
        ways = ['"lit"', f"word({self.seed()})", f"small({self.seed()})", f"small({self.seed()})[0..3]",
                f"word({self.seed()}).trim()", f"bag({self.seed()}).name"]
        if at:
            ways += [f"{at}[0..{at}.len()]", at, f"{at}.trim()", f"longer({at}, \"q\")",
                     f"{at}[{at}.len()..{at}.len()]"] * 3
        for s in self.has("small"):
            ways += [s, f"{s}[0..{s}.len()]", f"{s}.trim()"]
        ways += self.has("str") * 3 + [f"{b}.part" for b in self.has("both")]
        if len(self.has("str")) > 1:
            ways.append(f"longer({', '.join(r.sample(self.has('str'), 2))})")
        return r.choice(ways)

    def changed(self):
        """A call that changes, or ends, one of the values in scope."""
        r, xs, t = self.r, self.list_place(), self.text_place()
        ways = [f"end(numbers({self.seed()}))", f"end_text(word({self.seed()}))"]
        if xs:
            ways += [f"grow(&{xs})", f"grow(&{xs})", f"renew(&{xs})"] * 3
        if t:
            ways += [f"put(&{t})", f"put(&{t})", f"rename(&{t})"] * 3
        ways += [f"end({x})" for x in self.has("list")] + [f"end_text({x})" for x in self.has("text")]
        for b in self.has("bag"):
            ways += [f"change(&{b})", f"end_bag({b})"]
        return r.choice(ways)

    def number(self, deep=0):
        r = self.r
        ways = [self.seed, self.changed, self.changed, lambda: f"sum({self.view()}, {self.more(deep)})",
                lambda: f"bytes({self.string()}, {self.more(deep)})", lambda: f"u32({self.view_name()}.len())",
                self.element, self.walk]
        if self.has("number"):
            ways += [lambda: r.choice(self.has("number"))] * 2
        for call, at in (("lent", self.list_place()), ("lent_text", self.text_place())):
            if at:
                ways.append(lambda call=call, at=at: f"{call}({at}, {self.more(deep)})")
        if self.has("work"):
            ways += [lambda: f"{r.choice(self.has('work'))}.go({self.more(deep)})"] * 2
        if self.has("bag"):
            ways.append(lambda: f"lent_bag({r.choice(self.has('bag'))}, {self.more(deep)})")
        if self.has("words"):
            ways += [lambda: f"{r.choice(self.has('words'))}({self.seed()})"] * 2
            ways.append(lambda: f"twice({r.choice(self.has('words'))}, {self.more(deep)})")
        if deep < 2:
            ways.append(lambda: f"three({self.number(deep + 1)}, {self.number(deep + 1)}, {self.number(deep + 1)})")
            ways.append(lambda: f"wrap({self.number(deep + 1)} + {self.number(deep + 1)})")
        return r.choice(ways)()

    def more(self, deep):
        return self.number(deep + 1) if deep < 2 else self.seed()

    def view_name(self):
        return self.r.choice(self.has("view", "list", "ref_list") or [f"numbers({self.seed()})"])

    def element(self):
        """An element whose position is computed after the list is reached."""
        at = self.list_place() or f"numbers({self.seed()})"
        return f"{at}[usize({self.r.choice(['0', self.number(2)])}) % {self.r.choice(['1', f'({at}.len() + 1)'])}]"

    def walk(self):
        r = self.r
        if r.random() < 0.5:
            chain = r.choice([f"{self.view_name()}.iter()", f"numbers({self.seed()}).iter()"])
            for _ in range(r.randrange(3)):
                chain += r.choice([f".map<u32>(x => wrap(x + {self.more(1)}))", f".filter(x => x != {self.more(1)})",
                                   ".skip(1)", ".limit(3)"])
            return f"u32({chain}.count())"
        return f"u32({self.string()}.{r.choice(['words()', 'runes()', 'lines()', 'split(\"b\")'])}.count())"

    def list(self):
        return self.r.choice([f"numbers({self.seed()})"] * 2 + self.has("list")[-2:])

    def text(self):
        return self.r.choice([f"word({self.seed()})"] * 2 + self.has("text")[-2:])

    def bag(self):
        r = self.r
        ways = [f"bag({self.seed()})", f"{{ .mark = {self.number(1)}, .xs = {self.list()}, .name = {self.text()} }}"]
        return r.choice(ways + self.has("bag"))

    def both(self):
        return (f"{{ .view = {self.view()}, .part = {self.string()}, .xs = {self.list()}, "
                f".name = {self.text()} }}")

    def look(self):
        return f"{{ .xs = {self.view()}, .n = {self.number(1)} }}"

    def work(self):
        """A function kept beside a view of what it may change."""
        return f"{{ .go = x => wrap(x + {self.number(1)}), .on = {self.view()} }}"

    # Statements.

    TYPES = {"list": "List<u32>", "text": "Text", "small": "Text<24>", "bag": "Bag", "both": "Both", "view": "const u32[]",
             "str": "str", "number": "u32", "look": "View", "work": "Work"}

    def value(self, kind):
        return {"list": self.list, "text": self.text, "small": lambda: f"small({self.seed()})", "bag": self.bag,
                "both": self.both, "view": self.view, "str": self.string, "number": self.number,
                "look": self.look, "work": self.work}[kind]()

    def declare(self, kind=None):
        r = self.r
        kind = kind or r.choice(list(self.TYPES) + ["view", "str"])
        value = self.value(kind)
        if kind == "str" and r.random() < 0.2:
            value = f"head({value}) else {self.string()}"
        name = self.name(kind)
        self.add(kind, name)
        return f"{self.TYPES[kind]} {name} = {value};"

    def reference(self):
        r = self.r
        kind = r.choice(["ref_list", "ref_text"])
        at = self.list_place() if kind == "ref_list" else self.text_place()
        if not at:
            return self.declare()
        name = self.name(kind)
        self.add(kind, name)
        return f"ref {'List<u32>' if kind == 'ref_list' else 'Text'} {name} = &{at};"

    def closure(self):
        """A closure that reads or changes what is around it."""
        body = self.number(1)
        name = self.name("words")
        self.add("words", name)
        return f"u32 fn(u32) {name} = x => wrap(x + {body});"

    def assign(self):
        r = self.r
        # A view is a constant: only the fields of a struct change what they see.
        kind = r.choice([k for k in self.TYPES if self.names[k] and k != "view"] or [None])
        if kind is None:
            return self.declare()
        name = r.choice(self.names[kind])
        if kind == "both" and r.random() < 0.6:
            field, value = r.choice([("view", self.view), ("part", self.string), ("xs", self.list), ("name", self.text)])
            return f"{name}.{field} = {value()};"
        if kind == "bag" and r.random() < 0.6:
            field, value = r.choice([("xs", self.list), ("name", self.text)])
            return f"{name}.{field} = {value()};"
        if kind == "both":
            # What it held ends here, and the new parts may refer to it.
            return (f"{name} = {{ .view = {r.choice([f'{name}.xs[0..{name}.xs.len()]', self.view()])}, "
                    f".part = {r.choice([f'{name}.name[0..{name}.name.len()]', self.string()])}, "
                    f".xs = {self.list()}, .name = {self.text()} }};\n"
                    f'io.println("{{}}", sum({name}.view, bytes({name}.part, 1)));')
        return f"{name} = {self.value(kind)};"

    def shown(self):
        r = self.r
        look = [lambda: r.choice(self.has("look"))] if self.has("look") else []
        return [r.choice([self.string, self.string, self.number] + look)() for _ in range(r.randint(1, 4))]

    def show(self):
        values = self.shown()
        return f'io.println("{" ".join("{}" for _ in values)}", {", ".join(values)});'

    def format(self):
        at = self.r.choice(self.has("small") + [self.text_place()] * 3)
        if not at:
            return self.show()
        values = self.shown()
        if self.r.random() < 0.4:
            values[self.r.randrange(len(values))] = f"{at}[0..{at}.len()]"
        # Longer than the text was, so that it has to find another block.
        shape = " ".join("{}" for _ in values) + self.r.choice(["", "", " and more than what it had before"])
        return f'try {at}.format("{shape}", {", ".join(values)}) else {{ io.println("full"); }}'

    def act(self):
        r, xs, t = self.r, self.list_place(), self.text_place()
        ways = [f"_ = {self.changed()};"] * 2 + [
            f"if (Kept.add({self.bag()}) is err _) {{ return; }}",
            "Kept.clear();",
        ]
        if xs:
            ways += [f"try {xs}.push({self.number()}) else {{ return; }}", f"{xs}.clear();",
                     f"try {xs}.add_all({self.view_name()}.iter()) else {{ return; }}", f"_ = {xs}.pop();"]
        if t:
            ways += [f"try {t}.append({self.string()}) else {{ return; }}", f"{t}.clear();",
                     f"try {t}.replace(\"a\", {self.string()}) else {{ return; }}",
                     f"try {t}.set({self.string()}) else {{ return; }}"]
        return r.choice(ways)

    def order(self):
        """A line whose parts change what the next ones read, and the same
        parts computed one by one."""
        r = self.r
        if r.random() < 0.3:
            form = r.choice(["counted(c, bump_count(&c), c)", "counted(c, wrap(c.n + bump_count(&c)), c)"])
            middle = form[len("counted(c, "):-len(", c)")]
            return Block("{", [
                f"Count c = {{ .n = {self.seed()}, .seen = {{ 1, 2 }} }};",
                "Count d = c;",
                f"u32 one = {form};",
                f"Count first = d;\nu32 second = {middle.replace('c.n', 'd.n').replace('&c', '&d')};",
                "same(one, counted(first, second, d));",
            ])
        parts = [r.choice(["K", "K", "bump(&K)", "wrap(K + bump(&K))", "three(K, bump(&K), K)"]) for _ in range(3)]
        a, b, c = (p.replace("K", "k") for p in parts)
        form = r.choice([f"three({a}, {b}, {c})", f"wrap({a} * 100 + {b} * 10 + {c})",
                         f"of_three({{ .a = {a}, .b = {b}, .c = {c} }})", f"of_array({{ {a}, {b}, {c} }})"])
        a, b, c = (p.replace("K", "j") for p in parts)
        return Block("{", [f"u32 k = {self.seed()};", "u32 j = k;", f"u32 one = {form};",
                           f"u32 a = {a};\nu32 b = {b};\nu32 c = {c};", "same(one, three(a, b, c));"])

    def body(self, deep, count, before=()):
        """The statements of a block: what they declare ends with it."""
        scope = {k: list(v) for k, v in self.names.items()}
        for kind, name in before:
            self.add(kind, name)
        made = [self.statement(deep) for _ in range(count)]
        self.names = scope
        return made

    def named(self, inner, deep, few):
        """A condition that names a part of a text, and what it does after."""
        r = self.r
        parts = [f"head({self.string()}) is some {inner}"]
        if r.random() < 0.3:
            parts.insert(0, f"{self.number(1)} != {self.seed()}")
        # The rest of the condition may use the name.
        self.add("str", inner)
        parts += [f"{self.number(1)} != {self.seed()}" for _ in range(r.choice([0, 1, 1, 2]))]
        self.names["str"].pop()
        body = self.body(deep, few, [("str", inner)])
        if r.random() < 0.3:
            return Block(f"while ({' && '.join(parts)}) {{", body + ["break;"])
        return Block(f"if ({' && '.join(parts)}) {{", body)

    def block(self, deep):
        r, few = self.r, self.r.randint(1, 4)
        kind = r.choice(["if", "for", "each", "some", "switch", "plain", "letters", "ids"])
        inner = self.name("inner")
        if kind == "if":
            return Block(f"if ({self.number()} > {self.seed()}) {{", self.body(deep, few))
        if kind == "for":
            return Block(f"for (_ in 0..{r.randint(1, 3)}) {{", self.body(deep, few))
        if kind == "each":
            what = r.choice([self.view_name(), self.view(), f"{self.view_name()}.iter().map<u32>(x => wrap(x + {self.more(1)}))"])
            return Block(f"for ({inner} in {what}.iter().limit(3)) {{" if "iter" not in what else f"for ({inner} in {what}) {{",
                         self.body(deep, few, [("number", inner)]))
        if kind == "letters":
            return Block(f"for ({inner} in {self.string()}.{r.choice(['words()', 'lines()', 'split(\"b\")'])}.limit(4)) {{",
                         self.body(deep, few, [("str", inner)]))
        if kind == "some":
            return self.named(inner, deep, few)
        if kind == "switch":
            inside = Block(f"case some {inner}: {{", self.body(deep, few, [("str", inner)]))
            return Block(f"switch (head({self.string()})) {{", [inside, Block("case none: {", [f"_ = {self.changed()};"])])
        if kind == "ids":
            return Block(f"for ({inner} in Kept.ids()) {{", self.body(deep, few, [("bag", f"Kept[{inner}]")]))
        return Block("{", self.body(deep, few))

    def statement(self, deep):
        r = self.r
        ways = [self.declare] * 6 + [self.reference, self.closure] + [self.assign] * 4 + [self.show] * 4
        ways += [self.format] * 2 + [self.act] * 3 + [self.order]
        if deep < 2:
            ways += [lambda: self.block(deep + 1)] * 3
        return r.choice(ways)()

    def function(self, number):
        first = [self.declare("list"), self.declare("text"), self.declare(self.r.choice(["bag", "both", "small"]))]
        return Block(f"void p{number}() {{", first + self.body(0, self.r.randint(8, 20)))


def main_of(count):
    calls = [Block(f'if (args[0] == "{n}") {{', [f"p{n}();"]) for n in range(count)]
    return Block("void main(const str[] args) {", [Block("if (args.len() != 1) {", ["return;"]), *calls])


def program(seed):
    return [Maker(f"{seed}/{n}").function(n) for n in range(FUNCTIONS)] + [main_of(FUNCTIONS)]


def written(statements):
    """The text of a program, and for each of its lines the statement it is
    in: where it is kept and what it is."""
    lines = HEAD.split("\n")
    owner = [None] * len(lines)

    def write(kept, deep):
        for s in kept:
            shown = [s.head] if isinstance(s, Block) else s.split("\n")
            for line in shown:
                lines.append("    " * deep + line)
                owner.append((kept, s))
            if isinstance(s, Block):
                write(s.body, deep + 1)
                lines.append("    " * deep + s.tail)
                owner.append((kept, s))
            if deep == 0:
                lines.append("")
                owner.append(None)
    write(statements, 0)
    return "\n".join(lines), owner


# ---------------------------------------------------------------- oracles


def errors_of(err):
    """The lines a check of the compiler refuses, from its JSON."""
    found = []
    for line in err.splitlines():
        d = json.loads(line)
        if d.get("kind") == "diagnostic" and d["severity"] == "error":
            found.append((d["line"], d["code"], d["message"]))
    return found


def accepted(statements, grizzly, src, refused=None):
    """Takes out of the program what the compiler refuses. Its text, or a
    finding when the compiler does not answer as it should."""
    for _ in range(ROUNDS):
        text, owner = written(statements)
        with open(src, "w", encoding="utf-8") as f:
            f.write(text)
        code, out, err, hang = run([grizzly, "check", "--format", "json", src], COMPILE_LIMIT)
        if hang:
            return text, ("crash", "the compiler did not end within 10 s", None)
        if code not in (0, 1) or "panicked" in err:
            return text, ("crash", f"exit {code}\n{err[-2000:]}", None)
        if code == 0:
            return text, None
        gone = set()
        for line, why, message in errors_of(err):
            place = owner[line - 1] if line <= len(owner) else None
            if place is None:
                raise RuntimeError(f"an error outside what was generated: {why} at line {line}: {message}")
            kept, s = place
            if id(s) not in gone:
                gone.add(id(s))
                kept[:] = [x for x in kept if x is not s]
                if refused is not None:
                    refused.append((why, message, text.split("\n")[line - 1].strip()))
        if not gone:
            raise RuntimeError(f"exit 1 without an error: {err[:1000]}")
    return None, None


def judge(text, grizzly, work, functions=range(FUNCTIONS), only=None):
    """The first oracle a program breaks, as (oracle, detail, function), or
    None. `only` names one oracle, for a reduction."""
    src = os.path.join(work, "case.grz")
    with open(src, "w", encoding="utf-8") as f:
        f.write(text)
    builds = []
    for name, extra, flags in (("dev", [], f"{WARNINGS} {SANITIZERS}"), ("rel", ["--release"], WARNINGS)):
        if name == "rel" and only in ("sanitizer", "order"):
            continue
        exe = os.path.join(work, name)
        code, _, err, hang = run([grizzly, "build", src, "-o", exe] + extra, COMPILE_LIMIT * 6, env={"GRIZZLY_CFLAGS": flags})
        if hang:
            return "crash", "the build did not end", None
        if "panicked" in err:
            return "crash", err[-2000:], None
        if code != 0:
            # What a reduction left may be no program at all.
            wrong = re.search(r"\[-W|\.c:\d+:\d+: (?:error|warning)", err)
            return ("c", err[-2000:], None) if wrong else None
        builds.append(exe)
    for n in functions:
        ends = []
        for exe in builds:
            code, out, err, hang = run([exe, str(n)], RUN_LIMIT, env={"ASAN_OPTIONS": ASAN_OPTIONS})
            if hang or "AddressSanitizer: stack-overflow" in err:
                break
            trap = re.search(r"trap: \w+", err)
            leak = "LeakSanitizer" in err and not trap
            if "ERROR: AddressSanitizer" in err or "runtime error:" in err or leak:
                return "sanitizer", err[:3000], n
            if "ORDER" in out:
                return "order", next(line for line in out.splitlines() if "ORDER" in line), n
            ends.append((101 if trap else code, out, trap.group(0) if trap else ""))
        if len(ends) == 2 and ends[0] != ends[1]:
            return "release", f"development: {ends[0]}\nrelease: {ends[1]}", n
    return None


def shrink(statements, found, grizzly, work, deadline):
    """Takes statements out of the program, half of a block at first and then
    fewer, and blocks out of what they hold, while the same oracle breaks the
    same way."""
    oracle, kind, number = found[0], kind_of(*found[:2]), found[2]

    def holds():
        again = judge(written(statements)[0], grizzly, work, range(FUNCTIONS) if number is None else [number], oracle)
        return again is not None and again[0] == oracle and kind_of(*again[:2]) == kind

    def less(kept):
        size = len(kept)
        while size >= 1:
            i = 0
            while i < len(kept) and time.time() < deadline:
                was = list(kept)
                del kept[i:i + size]
                if not holds():
                    kept[:] = was
                    i += size
            size //= 2
        for s in [s for s in kept if isinstance(s, Block)]:
            if time.time() < deadline:
                was, at = list(kept), next(i for i, x in enumerate(kept) if x is s)
                kept[at:at + 1] = s.body
                if holds():
                    less(kept)
                    return
                kept[:] = was
            less(s.body)

    if number is not None:
        # The other functions, and what `main` asks before it calls this one.
        name = f"void p{number}() {{"
        was = list(statements)
        statements[:] = [s for s in statements if s.head == name] + [Block("void main(const str[] _args) {", [f"p{number}();"])]
        if not holds():
            statements[:] = was
    for s in list(statements):
        less(s.body)
    return written(statements)[0]


def attack(grizzly, seed, reduce_seconds=30):
    """The finding of the program of a seed, or None; and its size."""
    work = tempfile.mkdtemp(prefix="grizzly-owners-")
    try:
        made = program(seed)
        text, found = accepted(made, grizzly, os.path.join(work, "case.grz"))
        if text is None:
            return None, 0
        found = found or judge(text, grizzly, work)
        size = text.count("\n") - HEAD.count("\n")
        if found is None:
            return None, size
        # A crash of `check` is the whole program: `judge` builds it again.
        small = shrink(made, found, grizzly, work, time.time() + reduce_seconds) if reduce_seconds else text
        return {"oracle": found[0], "kind": kind_of(*found[:2]), "seed": seed, "program": small, "detail": found[1]}, size
    finally:
        shutil.rmtree(work, ignore_errors=True)


def fuzz(seconds, seed, grizzly=None, jobs=None, reduce_seconds=30, first=False, told=lambda found: None):
    """Programs of seeds that follow `seed`, until the time ends or, with
    `first`, until one is a finding. One finding of each kind is kept, and
    `told` hears of it at once."""
    grizzly = os.path.abspath(grizzly or grizzly_path())
    jobs = jobs or os.cpu_count() or 1
    start, count, lines, findings = time.time(), 0, 0, {}
    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        running = set()
        while running or time.time() - start < seconds:
            while len(running) < jobs and time.time() - start < seconds and not (first and findings):
                running.add(pool.submit(attack, grizzly, f"{seed}-{count}", reduce_seconds))
                count += 1
            if not running:
                break
            done, running = concurrent.futures.wait(running, return_when=concurrent.futures.FIRST_COMPLETED)
            for d in done:
                found, size = d.result()
                lines += size
                if found and (found["oracle"], found["kind"]) not in findings:
                    findings[found["oracle"], found["kind"]] = found
                    told(found)
    return {"seconds": seconds, "elapsed": round(time.time() - start), "seed": seed, "programs": count, "lines": lines,
            "findings": list(findings.values())}


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    p.add_argument("--seconds", type=int, default=60)
    p.add_argument("--seed", type=int, default=None)
    p.add_argument("--jobs", type=int, default=os.cpu_count() or 1)
    p.add_argument("--grizzly", default=None, help="the compiler to attack (default: target/debug)")
    p.add_argument("--first", action="store_true", help="stop at the first finding")
    p.add_argument("--save-findings", metavar="DIR")
    args = p.parse_args(argv)
    seed = args.seed if args.seed is not None else random.randrange(1 << 32)

    def told(f):
        print(f"--- {f['oracle']}: {f['kind']} (seed {f['seed']})\n{f['program']}\n{f['detail']}\n", flush=True)
        if args.save_findings:
            os.makedirs(args.save_findings, exist_ok=True)
            with open(os.path.join(args.save_findings, f"{f['oracle']}-{f['seed']}.grz"), "w", encoding="utf-8") as out:
                out.write(f["program"])

    result = fuzz(args.seconds, seed, args.grizzly, args.jobs, first=args.first, told=told)
    print(f"{result['programs']} programs, {result['lines']} lines, in {result['elapsed']} s, seed {seed}: "
          f"{len(result['findings'])} findings")
    return 1 if result["findings"] else 0


if __name__ == "__main__":
    sys.exit(main())
