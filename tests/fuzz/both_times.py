#!/usr/bin/env python3
"""Runs the same functions in the compiler and in the program, and compares
(SC-002 of specs/038-at-compile-time): what one gives, or the trap it ends in,
the other does.

    python3 tests/fuzz/both_times.py [--functions 10000] [--seed N]
    python3 tests/fuzz/both_times.py --suite

The functions have no parameters, and mix the numbers of every type, the three
kinds of arithmetic, conversions, bits, floats, arrays, slices, structs, enums,
optionals, errors, texts, lists, maps and closures into one number. --suite
takes instead every function of the cases that has no parameters and gives a
value that prints."""

import argparse
import concurrent.futures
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
sys.path.insert(0, os.path.join(ROOT, "tests", "fuzz"))
from fuzz import grizzly_path, run  # noqa: E402

# Functions in each program: one build runs them all.
BATCH = 100
INTS = ["u8", "u16", "u32", "u64", "i8", "i16", "i32", "i64", "usize"]
SMALL = [0, 1, 2, 3, 5, 7, 10, 31, 63, 100, 127]
BIG = {"u8": 255, "u16": 65535, "u32": 2**32 - 1, "u64": 2**64 - 1, "usize": 2**64 - 1,
       "i8": 127, "i16": 32767, "i32": 2**31 - 1, "i64": 2**63 - 1}

PRELUDE = """import std.io;
import std.list: List;
import std.map: Map;
import std.text: Text;

struct Point {
    i32 x;
    i32 y;

    i32 far(const ref Self p) {
        return p.x * p.x + p.y * p.y;
    }

    void move(ref Self p, i32 step) {
        p.x += step;
        p.y -= step;
    }
}

enum Shape {
    Empty,
    Circle(u32 radius),
    Box(u32 width, u32 height),
}

enum NumberError { Odd, Large(u32 extra) }

u32!NumberError half(u32 n) {
    if (n % 2 == 1) {
        return NumberError.Odd;
    }
    if (n > 1000) {
        return NumberError.Large(n - 1000);
    }
    return n / 2;
}

u32 twice_half(u32 n) {
    u32 got = try half(n) else 7;
    return got * 2;
}

u32? positive(i32 n) {
    if (n > 0) {
        return u32(n);
    }
    return none;
}

u32 area(Shape s) {
    switch (s) {
        case Shape.Empty: return 0;
        case Shape.Circle(r): return r * r * 3;
        case Shape.Box(w, h): return w * h;
    }
}

u64 mix(u64 h, u64 v) {
    return wrap((h ^ v) * 1099511628211);
}

u64 mix_text(u64 h, str s) {
    u64 out = h;
    for (b in s) {
        out = mix(out, u64(b));
    }
    return out;
}

u32 total(const u32[] values) {
    u32 sum = 0;
    for (v in values) {
        sum += v;
    }
    return sum;
}

u32 apply(u32 n, u32 fn(u32) f) {
    return f(f(n));
}
"""


class Gen:
    """One function, with variables of known types."""

    def __init__(self, r):
        self.r = r
        self.vars = []  # (name, type)
        self.out = []
        self.n = 0
        self.depth = 1

    def line(self, text):
        self.out.append("    " * self.depth + text)

    def name(self):
        self.n += 1
        return f"v{self.n}"

    def literal(self, t):
        r = self.r
        if r.random() < 0.12:
            return str(BIG[t] - r.choice([0, 0, 1, 2]))
        return str(r.choice(SMALL))

    def atom(self, t):
        own = [n for n, k in self.vars if k == t]
        if own and self.r.random() < 0.8:
            return self.r.choice(own)
        return self.literal(t)

    def number(self, t, depth=0):
        r = self.r
        if depth > 2 or r.random() < 0.2:
            return self.atom(t)
        a, b = self.number(t, depth + 1), self.number(t, depth + 1)
        if "v" not in a + b:
            return a  # A calculation of literals is checked before anything runs.
        k = r.randrange(12)
        if k < 5:
            op = r.choice(["+", "-", "*", "/", "%", "&", "|", "^"])
            return f"({a} {op} {b})"
        if k < 7:
            # What is inside words as these has no other of them.
            return f"{r.choice(['wrap', 'sat'])}({self.atom(t)} {r.choice('+-*')} {self.atom(t)})"
        if k == 7:
            what = f"{self.atom(t)} {r.choice('+-*')} {self.atom(t)}"
            if r.random() < 0.5:
                # What comes after a part that does not fit still runs: a
                # division by it, or a position in an array.
                what = f"{self.atom(t)} {r.choice('/%+*')} ({what})"
                if t == "usize":
                    places = self.name()
                    self.line(f"usize[8] {places} = {{ 1, 2, 3, 4, 5, 6, 7, 8 }};")
                    what = f"{places}[{what}] + {self.atom(t)}"
            n = self.name()
            self.line(f"{t} {n} = checked({what}) else {self.atom(t)};")
            return n
        if k == 8:
            return f"({self.typed(t)} {r.choice(['<<', '>>'])} {r.choice(['1', '3', '7', '9'])})"
        other = [(n, u) for n, u in self.vars if u in INTS and u != t]
        if other:
            n, _ = r.choice(other)
            return f"{t}{r.choice(['', '', '.wrap', '.sat'])}({n})"
        return f"({a} + {b})"

    def typed(self, t):
        own = [n for n, k in self.vars if k == t]
        return self.r.choice(own) if own else self.literal(t)

    def test(self):
        r = self.r
        t = r.choice(INTS)
        own = [n for n, k in self.vars if k == t]
        if not own:
            return "true"
        c = f"{r.choice(own)} {r.choice(['<', '<=', '>', '>=', '==', '!='])} {self.atom(t)}"
        if r.random() < 0.25:
            return f"{c} {r.choice(['&&', '||'])} {self.test()}" if "|" not in c else c
        return c

    def declare(self):
        t = self.r.choice(INTS)
        n = self.name()
        self.line(f"{t} {n} = {self.number(t)};")
        self.vars.append((n, t))
        self.mix(n, t)

    def mix(self, n, t):
        if t in ("u8", "u16", "u32", "usize", "u64"):
            self.line(f"h = mix(h, u64({n}));" if t != "u64" else f"h = mix(h, {n});")
        else:
            self.line(f"h = mix(h, u64.wrap({n}));")

    def assign(self):
        own = [(n, t) for n, t in self.vars if t in INTS]
        if not own:
            return self.declare()
        n, t = self.r.choice(own)
        if self.r.random() < 0.5:
            self.line(f"{n} {self.r.choice(['+=', '-=', '*=', '/=', '^='])} {self.atom(t)};")
        else:
            self.line(f"{n} = {self.number(t)};")
        self.mix(n, t)

    def bits(self):
        r = self.r
        own = [(n, t) for n, t in self.vars if t.startswith("u")]
        if not own:
            return self.declare()
        n, t = r.choice(own)
        k = r.randrange(6)
        if k == 0:
            self.line(f"h = mix(h, u64({n}.count_ones()));")
        elif k == 1:
            self.line(f"h = mix(h, u64({n}.leading_zeros()) + u64({n}.trailing_zeros()));")
        elif k == 2:
            self.line(f"{n} = {n}.{r.choice(['rotl', 'rotr'])}({r.choice([1, 3, 7])});")
        elif k == 3:
            self.line(f"{n} = {n}.with_bit({r.randrange(8)}, {r.choice(['true', 'false'])});")
        elif k == 4:
            self.line(f"if ({n}.bit({r.randrange(8)})) {{ h = mix(h, 5); }}")
        else:
            self.line(f"{n} = ~{n};")
        self.mix(n, t)

    def branch(self, budget):
        self.line(f"if ({self.test()}) {{")
        self.inside(budget)
        if self.r.random() < 0.5:
            self.line("} else {")
            self.inside(budget)
        self.line("}")

    def inside(self, budget):
        kept = list(self.vars)
        self.depth += 1
        for _ in range(self.r.randint(1, 2)):
            self.stmt(budget - 1)
        self.depth -= 1
        self.vars = kept

    def loop(self, budget):
        i = self.name()
        self.line(f"for ({i} in 0..{self.r.choice([0, 1, 3, 8])}) {{")
        self.depth += 1
        if self.r.random() < 0.3:
            self.line(f"if ({i} == {self.r.randrange(4)}) {{ {self.r.choice(['break', 'continue'])}; }}")
        self.line(f"h = mix(h, u64({i}));")
        self.depth -= 1
        self.inside(budget)
        self.line("}")

    def floats(self):
        r = self.r
        t = r.choice(["f64", "f32"])
        a, b = self.name(), self.name()

        def num(*among):
            v = r.choice(among or ["0.1", "2.5", "98765432.5", "3.0", "0.0", "123456.789", "0.00725"])
            return v if t == "f64" else f"f32({v})"

        self.line(f"{t} {a} = {num()};")
        self.line(f"{t} {b} = {a} {r.choice('+-*/')} {num()};")
        self.line(f"{b} *= {num()};")
        text = self.name()
        self.line(f"Text<96> {text} = {{}};")
        self.line(f'_ = {text}.format("{{{a}}} {{{b}}}");')
        self.line(f"h = mix_text(h, {text});")
        self.line(f"if ({a} {r.choice(['<', '>', '==', '!='])} {b}) {{ h = mix(h, 9); }}")
        if r.random() < 0.4:
            self.line(f"h = mix(h, u64.wrap(i64{r.choice(['', '.sat'])}({b})));")
        if r.random() < 0.3:
            own = [n for n, k in self.vars if k in INTS]
            if own:
                self.line(f"{a} = {t}({r.choice(own)}) / {num("3.0")};")
                self.line(f"if ({a} > {num("10.0")}) {{ h = mix(h, 11); }}")

    def array(self):
        r = self.r
        a, i = self.name(), self.name()
        size = r.randint(1, 6)
        items = ", ".join(str(r.choice(SMALL)) for _ in range(size))
        self.line(f"u32[{size}] {a} = {{ {items} }};")
        self.line(f"for ({i} in 0..{size}) {{ {a}[{i}] += u32({i}); }}")
        self.vars.append((f"{a}[{r.randrange(size)}]", "u32"))
        self.line(f"h = mix(h, u64(total({a})));")
        own = [n for n, t in self.vars if t == "usize"]
        if own:
            self.line(f"h = mix(h, u64({a}[{r.choice(own)}{r.choice([f' % {size}', f' % {size}', ''])}]));")
        lo, hi = r.randint(0, size), r.randint(0, size)
        if lo < hi:
            self.line(f"h = mix(h, u64(total({a}[{lo}..{hi}])));")

    def structs(self):
        r = self.r
        p = self.name()
        self.line(f"Point {p} = {{ .x = {self.number('i32', 2)}, .y = {r.choice(SMALL)} }};")
        self.line(f"{p}.move({r.choice(SMALL)});")
        self.line(f"h = mix(h, u64.wrap({p}.far()));")
        if r.random() < 0.5:
            q = self.name()
            self.line(f"Point {q} = {p};")
            self.line(f"{q}.x = {r.choice(SMALL)};")
            self.line(f"if ({p}.x > {q}.x) {{ h = mix(h, 13); }}")

    def enums(self):
        r = self.r
        s, w = self.name(), self.number("u32", 2)
        shape = r.choice(["Shape.Empty", f"Shape.Circle({w})", f"Shape.Box({w}, {r.choice(SMALL)})"])
        self.line(f"Shape {s} = {shape};")
        self.line(f"h = mix(h, u64(area({s})));")
        n = self.name()
        self.line(f"if ({s} is Shape.Circle({n})) {{ h = mix(h, u64({n})); }}")

    def maybe(self):
        r = self.r
        n = self.name()
        k = r.randrange(5)
        if k == 0:
            self.line(f"if (positive({self.number('i32', 1)}) is some {n}) {{ h = mix(h, u64({n})); }}")
        elif k == 1:
            self.line(f"u32 {n} = positive({self.number('i32', 1)}) else {r.choice(SMALL)};")
            self.vars.append((n, "u32"))
        elif k == 2:
            self.line(f"u32 {n} = twice_half({self.number('u32', 1)});")
            self.vars.append((n, "u32"))
        elif k == 3:
            self.line(f"switch (half({self.number('u32', 1)})) {{")
            self.line(f"    case ok {n}: h = mix(h, u64({n}));")
            self.line("    case err NumberError.Odd: h = mix(h, 3);")
            self.line(f"    case err NumberError.Large({n}): h = mix(h, u64({n}));")
            self.line("}")
        else:
            self.line(f"u32 {n} = try half({self.atom('u32')}) else {{ return h; }};".replace("};", "}"))
            self.vars.append((n, "u32"))

    def texts(self):
        r = self.r
        t = self.name()
        words = ["", "a", "olá", "sensor", "ação ok", "x,y,z", "çé€😀", "12"]
        self.line(f"Text<48> {t} = {{}};")
        own = [n for n, k in self.vars if k in INTS and "[" not in n]
        if own:
            n = r.choice(own)
            self.line(f'_ = {t}.format("{r.choice(["{}", "<{}>", "[{}]"])} {r.choice(words)}", {n});')
        self.line(f'_ = {t}.append("{r.choice(words)}");')
        self.line(f"h = mix_text(h, {t});")
        w = self.name()
        self.line(f"str {w} = {t};")
        k = r.randrange(5)
        if k == 0:
            self.line(f'if ({w}.starts_with("{r.choice(words)}")) {{ h = mix(h, 17); }}')
        elif k == 1:
            i = self.name()
            self.line(f'if ({w}.find("{r.choice(words[1:])}") is some {i}) {{ h = mix(h, u64({i})); }}')
        elif k == 2:
            i = self.name()
            self.line(f"for ({i} in {w}.runes()) {{ h = mix(h, u64(u32({i}))); }}")
        elif k == 3:
            i = self.name()
            self.line(f'for ({i} in {w}) {{ h = mix(h, u64({i})); }}')
        else:
            i = self.name()
            self.line(f"if (u32.parse({w}.trim()) is ok {i}) {{ h = mix(h, u64({i})); }}")

    def lists(self):
        r = self.r
        n, i = self.name(), self.name()
        self.line(f"List<u32, 6> {n} = {{}};")
        for _ in range(r.randint(1, 7)):
            self.line(f"_ = {n}.push({self.number('u32', 2)});")
        k = r.randrange(5)
        if k == 0:
            self.line(f"{n}.sort();")
        elif k == 1:
            self.line(f"_ = {n}.remove({r.randrange(4)});")
        elif k == 2:
            self.line(f"{n}[{r.randrange(4)}] += 1;")
        elif k == 3:
            self.line(f"if ({n}.pop() is some {i}) {{ h = mix(h, u64({i})); }}")
        i = self.name()
        self.line(f"for ({i} in {n}) {{ h = mix(h, u64({i})); }}")

    def maps(self):
        r = self.r
        m, k = self.name(), self.name()
        self.line(f"Map<u32, u32, 5> {m} = {{}};")
        for _ in range(r.randint(1, 6)):
            self.line(f"_ = {m}.put({r.randrange(5)}, {self.atom('u32')});")
        if r.random() < 0.5:
            self.line(f"_ = {m}.remove({r.randrange(5)});")
        got = self.name()
        self.line(f"u32 {got} = {m}.get({r.randrange(5)}) else 99;")
        self.line(f"h = mix(h, u64({got}));")
        self.line(f"for ({k} in {m}) {{ h = mix(h, u64({k}.key) ^ u64({k}.value)); }}")

    def closures(self):
        r = self.r
        n, a = self.name(), self.name()
        own = [v for v, t in self.vars if t == "u32" and "[" not in v]
        body = f"{a} * {r.choice(SMALL)} + {r.choice(own) if own else 3}"
        self.line(f"u32 {n} = apply({r.choice(SMALL)}, {a} => {body});")
        self.vars.append((n, "u32"))
        self.mix(n, "u32")

    def asserts(self):
        own = [n for n, t in self.vars if t == "u32"]
        if own and self.r.random() < 0.5:
            self.line(f"assert({self.r.choice(own)} < {self.r.choice([100, 1000, 4000000000])});")
        else:
            self.declare()

    def stmt(self, budget):
        simple = [self.declare, self.assign, self.bits, self.floats, self.array, self.structs, self.enums,
                  self.maybe, self.texts, self.lists, self.maps, self.closures, self.asserts]
        weights = [5, 5, 2, 1, 2, 1, 1, 2, 1, 1, 1, 1, 1]
        if budget > 0 and self.r.random() < 0.25:
            return self.r.choice([self.branch, self.loop])(budget)
        self.r.choices(simple, weights)[0]()

    def function(self, name):
        self.line("u64 h = 14695981039346656037;")
        for _ in range(self.r.randint(3, 8)):
            self.stmt(2)
        self.line("return h;")
        return f"u64 {name}() {{\n" + "\n".join(self.out) + "\n}\n"


def errors(text, exe, path):
    """What `grizzly check` says of a program: (code, line, note)."""
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)
    code, out, err, hang = run([exe, "check", path, "--format", "json"], 60)
    if hang or "panicked" in err or code not in (0, 1):
        raise Failure(f"the compiler stopped: exit {code}\n{err[-1500:]}")
    found = []
    for line in out.splitlines() + err.splitlines():
        if line.startswith("{"):
            d = json.loads(line)
            if d.get("code"):
                found.append(d)
    return found


class Failure(Exception):
    pass


def batch(seed, exe, count=BATCH):
    """Compares `count` functions. Gives how many ran, how many of them end
    in a trap, how many the compiler refused for something else, and the
    differences."""
    r = random.Random(seed)
    work = tempfile.mkdtemp(prefix="both")
    path = os.path.join(work, "case.grz")
    try:
        fns = {f"run{i}": Gen(r).function(f"run{i}") for i in range(count)}
        # A literal out of its type, and the like: errors of any program.
        while True:
            text = PRELUDE + "".join(fns.values()) + "void main() {\n}\n"
            wrong = [d for d in errors(text, exe, path)]
            if not wrong:
                break
            lines = text.splitlines()
            before = len(fns)
            for d in wrong:
                at = d["line"]
                while not re.match(r"u64 run\d+\(\)", lines[at - 1]):
                    at -= 1
                    if at == 0:
                        raise Failure(f"not of a function: {d}")
                fns.pop(re.match(r"u64 (run\d+)", lines[at - 1]).group(1), None)
            if len(fns) == before:
                raise Failure(f"the errors stay: {wrong[:2]}")
        left = count - len(fns)
        names = list(fns)
        body = PRELUDE + "".join(fns.values())
        base = body.count("\n")
        text = body + "".join(f"const u64 C{n} = {n}();\n" for n in names) + "void main() {\n}\n"
        traps = {}
        for d in errors(text, exe, path):
            n = names[d["line"] - base - 1]
            note = " ".join(d.get("notes", []) + [json.dumps(d)])
            m = re.search(r"(\w+) at [^\"]*?case\.grz:(\d+)", note)
            if d["code"] != "E0902" or not m:
                return len(names), 0, left, [f"seed {seed}, {n}: {d['code']} {d['message']} {note}\n{fns[n]}"]
            traps[n] = (m.group(1), int(m.group(2)))
        good = [n for n in names if n not in traps]
        text = body + "".join(f"const u64 C{n} = {n}();\n" for n in good)
        text += "void main(const str[] args) {\n    if (args.len() == 1) {\n        switch (args[0]) {\n"
        text += "".join(f'            case "{n}": io.println("{{}}", {n}());\n' for n in traps)
        text += "            default: return;\n        }\n    }\n"
        text += "".join(f'    io.println("{n} {{}} {{}}", C{n}, {n}());\n' for n in good) + "}\n"
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)
        prog = os.path.join(work, "prog")
        code, _, err, _ = run([exe, "build", path, "-o", prog], 300)
        if code != 0:
            raise Failure(f"seed {seed}: the program does not build\n{err[-1500:]}")
        found = []
        code, out, err, _ = run([prog], 60)
        if code != 0 or len(out.splitlines()) != len(good):
            found.append(f"seed {seed}: the compiler gave a value, and the program ends in a trap: {err[-300:]}")
        for line in out.splitlines():
            n, a, b = line.split()
            if a != b:
                found.append(f"seed {seed}, {n}: {a} in the compiler and {b} in the program\n{fns[n]}")
        for n, (kind, at) in traps.items():
            code, out, err, _ = run([prog, n], 60)
            m = re.search(r"(?:trap: (\w+)|(assert) failed)[^\n]* at [^\n]*?case\.grz:(\d+)", err)
            got = (m.group(1) or m.group(2), int(m.group(3))) if m else None
            if got != (kind, at):
                found.append(f"seed {seed}, {n}: {kind} at line {at} in the compiler, and {got or out.strip()} "
                             f"in the program {err[-200:]}\n{fns[n]}")
        return len(names), len(traps), left, found
    finally:
        shutil.rmtree(work, ignore_errors=True)


def fuzz(functions, seed, exe=None, jobs=None):
    """The whole comparison, as a dictionary with what it found."""
    exe = exe or grizzly_path()
    start = time.time()
    total = {"functions": 0, "traps": 0, "refused": 0, "findings": []}
    seeds = iter(range(seed * 1_000_000, 2**62))
    with concurrent.futures.ThreadPoolExecutor(jobs or os.cpu_count()) as pool:
        while total["functions"] < functions and len(total["findings"]) < 5:
            missing = functions - total["functions"]
            size = min(BATCH, functions)
            rounds = max(1, min(4 * (os.cpu_count() or 1), missing // size))
            for ran, traps, left, found in pool.map(lambda s: safe(s, exe, size), [next(seeds) for _ in range(rounds)]):
                total["functions"] += ran
                total["traps"] += traps
                total["refused"] += left
                total["findings"] += found
    total["seconds"] = round(time.time() - start, 1)
    return total


def safe(seed, exe, size):
    try:
        return batch(seed, exe, size)
    except Failure as e:
        return 0, 0, 0, [f"seed {seed}: {e}"]


NO_PARAMETERS = re.compile(r"^(?!void|unsafe|test|const|import|extern|return)([A-Za-z][\w.<>, \[\]?]*?) (\w+)\(\) \{", re.M)


def suite_case(path, exe):
    """The functions of one case with no parameters: how many ran in both, and
    the differences."""
    with open(path, encoding="utf-8") as f:
        source = f.read()
    names = [(t, n) for t, n in NO_PARAMETERS.findall(source) if n != "main"]
    if not names or "// target" in source or "void main(" not in source:
        return 0, []
    source = re.sub(r"void(!\S+)? main\(", r"void\1 old_main(", source, count=1)
    if not re.search(r"^import std\.io;", source, re.M):
        source = "import std.io;\n" + source
    work = tempfile.mkdtemp(prefix="both")
    at = os.path.join(work, "case.grz")
    try:
        ran, found = 0, []
        for t, n in names:
            text = source + f"\nconst {t} BOTH = {n}();\nvoid main() {{\n    io.println(\"{{}}\", BOTH);\n    io.println(\"{{}}\", {n}());\n}}\n"
            if errors(text, exe, at):
                continue  # Rule 13 refuses it, or its value does not print.
            code, out, err, _ = run([exe, "run", at], 120)
            half = out[: len(out) // 2]
            ran += 1
            if code != 0 or out != half * 2:
                found.append(f"{os.path.relpath(path, ROOT)}, {n}: {out!r} {err[-300:]}")
        return ran, found
    finally:
        shutil.rmtree(work, ignore_errors=True)


def suite(exe=None):
    exe = exe or grizzly_path()
    paths = sorted(glob.glob(os.path.join(ROOT, "tests", "*", "pass", "*.grz")))
    with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
        all_ = list(pool.map(lambda p: suite_case(p, exe), paths))
    return {"functions": sum(n for n, _ in all_), "findings": [x for _, f in all_ for x in f]}


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--functions", type=int, default=10_000)
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--suite", action="store_true")
    a = p.parse_args(argv)
    result = suite() if a.suite else fuzz(a.functions, a.seed)
    findings = result.pop("findings")
    for f in findings:
        print(f, end="\n\n")
    print(", ".join(f"{v} {k}" for k, v in result.items()) + f", {len(findings)} differences")
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())
