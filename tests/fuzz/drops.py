"""Random programs of moves, `take` and early exits, against a model of when
each value ends (rules 16 to 21 of specs/027-pools-and-drop, SC-006).

    python3 tests/fuzz/drops.py [--programs 10000] [--seed N] [--jobs 4]

Each program is a function made of values with `Drop`: variables, fields,
elements, optionals, lists and a pool, that are moved, replaced, taken and
left on every kind of early exit. The same tree of statements is written as
Grizzly and run by the model below, for eight inputs that the compiler does
not know. The model says which values end and in what order; the program has
to print exactly that, in the development build with the address and
undefined-behaviour sanitizers and in the release build.

The programs of one seed are always the same. Exits 1 when one differs, and
prints it.
"""

import argparse
import concurrent.futures
import os
import random
import shutil
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fuzz import SANITIZERS, WARNINGS, grizzly_path, run  # noqa: E402

INPUTS = 8
IN_A_FILE = 50
ROOM = 3  # the capacity of the lists and of the pool

HEAD = f"""import std.io;
import std.list;
import std.mem;

struct Guard : Drop {{
    u32 id;

    void drop(ref Self guard) {{
        io.print(" {{guard.id}}");
    }}
}}

struct Pair : Drop {{
    Guard left;
    Guard right;

    void drop(ref Self pair) {{
        io.print(" pair");
    }}
}}

struct Both {{
    Guard one;
    Guard two;
}}

pool Held : Guard[{ROOM}];

enum Bad {{
    No,
}}

enum Error {{
    Bad(Bad error),
    List(list.Error error),
    Memory(mem.Error error),
    Held(Held.Error error),
}}

Guard make(u32 id) {{
    return {{ .id = id }};
}}

Guard!Bad try_make(u32 id, bool good) {{
    Guard made = make(id);
    if (!good) {{
        return Bad.No;
    }}
    return made;
}}

void!Bad check(bool good) {{
    if (!good) {{
        return Bad.No;
    }}
}}

Guard pass(Guard guard) {{
    io.print(" p{{guard.id}}");
    return guard;
}}

/// Keeps the first, and the second ends here.
Guard pick(Guard one, Guard two) {{
    io.print(" k{{one.id}},{{two.id}}");
    return one;
}}

void eat(Guard guard) {{
    io.print(" e{{guard.id}}");
}}

void eat_both(Guard one, Guard two) {{
    io.print(" b{{one.id}},{{two.id}}");
}}

void look(const ref Guard guard) {{
    io.print(" l{{guard.id}}");
}}
"""


# ---------------------------------------------------------------- the model


class Leave(Exception):
    """A way out of a block: `return`, `break`, `continue` or an error."""

    def __init__(self, how):
        self.how = how


class Guard:
    def __init__(self, id):
        self.id = id


class Many:
    """A value made of others: `kind` is pair, both, array, option or list."""

    def __init__(self, kind, parts):
        self.kind = kind
        self.parts = parts


class World:
    """What a run of a program prints, its variables and its pool."""

    def __init__(self, k):
        self.k = k
        self.out = []
        self.vars = {}
        self.frames = []
        self.slots = [None] * ROOM
        self.free = []
        self.used = 0

    def say(self, text):
        self.out.append(text)

    def end(self, value):
        if value is None or not isinstance(value, (Guard, Many)):
            return
        if isinstance(value, Guard):
            self.say(str(value.id))
            return
        parts = value.parts
        if value.kind == "pair":
            self.say("pair")
        if value.kind in ("pair", "both"):
            parts = parts[::-1]
        for part in parts:
            self.end(part)

    def block(self, body):
        """Runs a block and ends what it holds, by any way out: the variables
        and the `defer`s from the last to the first, then the values with no
        name."""
        frame = ([], [])
        self.frames.append(frame)
        try:
            for statement in body:
                statement.run(self)
        finally:
            self.frames.pop()
            for kind, what in reversed(frame[0]):
                if kind == "defer":
                    self.say(what)
                else:
                    self.end(self.vars.pop(what))
            for value in reversed(frame[1]):
                self.end(value)

    def declare(self, name, value):
        self.vars[name] = value
        self.frames[-1][0].append(("var", name))

    def add(self, value):
        if self.free:
            at = self.free.pop()
        elif self.used < ROOM:
            at = self.used
            self.used += 1
        else:
            self.end(value)
            raise Leave("error")
        self.slots[at] = value
        return at


# ---------------------------------------------------------------- the tree


class Place:
    """A variable, a field or an element that holds a `Guard`. `at` is None
    for the variable itself."""

    def __init__(self, name, text, at=None, turning=None):
        self.name = name
        self.text = text
        self.at = at
        self.turning = turning

    def index(self, w):
        return w.k % self.turning if self.turning else self.at

    def get(self, w):
        v = w.vars[self.name]
        return v if self.at is None and not self.turning else v.parts[self.index(w)]

    def put(self, w, value):
        if self.at is None and not self.turning:
            w.vars[self.name] = value
        else:
            w.vars[self.name].parts[self.index(w)] = value


class Node:
    """A statement or an expression: its text and what it does."""

    def __init__(self, text, run):
        self.text = text
        self.run = run


def several(w, parts):
    """The values of `parts` in order. When one leaves by an error, the ones
    already made end, from the last to the first."""
    made = []
    try:
        for part in parts:
            made.append(part.run(w))
    except Leave:
        for value in reversed(made):
            w.end(value)
        raise
    return made


class Var:
    def __init__(self, name, kind):
        self.name = name
        self.kind = kind
        self.gone = False  # moved, on some path
        self.empty = set()  # places that `take` may have left empty
        self.loop = 0  # how many loops were open where it was declared


class Maker:
    def __init__(self, seed):
        self.r = random.Random(seed)
        self.next_id = 0
        self.next_name = 0
        self.vars = []
        self.loops = 0
        self.turns = []  # the loops open: the name of the turn and how many
        self.budget = self.r.randint(6, 22)

    def id(self):
        self.next_id += 1
        return self.next_id

    def name(self, base):
        self.next_name += 1
        return f"{base}{self.next_name}"

    def cond(self):
        """A test the compiler cannot answer: of the input, or of the turn of
        the loop."""
        if self.turns and self.r.random() < 0.4:
            name, turns = self.turns[-1]
            at = self.r.randrange(turns)
            return f"{name} == {at}", lambda w: w.vars[name] == at
        bit = 1 << self.r.randrange(3)
        if self.r.random() < 0.5:
            return f"(k & {bit}) != 0", lambda w: (w.k & bit) != 0
        return f"(k & {bit}) == 0", lambda w: (w.k & bit) == 0

    # What a statement may use. A value declared outside a loop is not moved
    # nor taken inside it: the next turn would find it gone.

    def whole(self, kind, move=True):
        return [v for v in self.vars if v.kind == kind and not v.gone and not v.empty
                and (not move or v.loop == self.loops)]

    def places(self, take=False):
        """The places with a value for sure."""
        found = []
        for v in self.vars:
            if v.gone or (take and v.loop != self.loops):
                continue
            names = {"guard": [(None, "")], "pair": [(0, ".left"), (1, ".right")],
                     "both": [(0, ".one"), (1, ".two")], "array": [(0, "[0]"), (1, "[1]")]}.get(v.kind, [])
            for at, text in names:
                if at not in v.empty:
                    found.append((v, Place(v.name, v.name + text, at)))
            if v.kind == "array" and not v.empty:
                found.append((v, Place(v.name, v.name + "[usize(k % 2)]", None, 2)))
        return found

    # ------------------------------------------------ values

    def guard(self, deep=0):
        """An expression that gives a `Guard`."""
        r = self.r
        kind = r.choice(["literal", "make", "make", "move", "move", "take", "take", "pass", "try", "list"])
        if kind == "move":
            found = self.whole("guard")
            if found:
                v = r.choice(found)
                v.gone = True

                def moved(w, name=v.name):
                    value, w.vars[name] = w.vars[name], None
                    return value
                return Node(v.name, moved)
        if kind == "take":
            found = self.places(take=True)
            if found:
                v, place = r.choice(found)
                v.empty |= {0, 1} if place.turning else {place.at}

                def taken(w):
                    value = place.get(w)
                    place.put(w, None)
                    return value
                return Node(f"take({place.text})", taken)
        if kind == "pass" and deep < 2:
            inner = self.guard(deep + 1)

            def passed(w):
                value = inner.run(w)
                w.say(f"p{value.id}")
                return value
            return Node(f"pass({inner.text})", passed)
        id = self.id()
        if kind == "try":
            text, test = self.cond()

            def tried(w):
                if test(w):
                    return Guard(id)
                w.say(str(id))
                raise Leave("error")
            return Node(f"try try_make({id}, {text})", tried)
        if kind == "literal" and deep == 0:
            return Node(f"{{ .id = {id} }}", lambda w: Guard(id))
        return Node(f"make({id})", lambda w: Guard(id))

    def value(self, kind):
        """An expression that gives a value of `kind`."""
        r = self.r
        if kind == "guard":
            return self.guard()
        found = self.whole(kind)
        if found and r.random() < 0.3:
            v = r.choice(found)
            v.gone = True

            def moved(w, name=v.name):
                value, w.vars[name] = w.vars[name], None
                return value
            return Node(v.name, moved)
        if kind == "option":
            if r.random() < 0.2:
                return Node("none", lambda w: Many("option", []))
            inner = self.guard(1)
            return Node(inner.text, lambda w: Many("option", [inner.run(w)]))
        if kind == "list":
            return Node("{}", lambda w: Many("list", []))
        if kind == "heap":
            return Node("list.new(mem.heap)", lambda w: Many("list", []))
        a, b = self.guard(), self.guard()
        text = {"pair": "{{ .left = {}, .right = {} }}", "both": "{{ .one = {}, .two = {} }}",
                "array": "{{ {}, {} }}"}[kind].format(a.text, b.text)
        return Node(text, lambda w: Many(kind, several(w, [a, b])))

    # ------------------------------------------------ statements

    def declare(self):
        kind = self.r.choice(["guard"] * 4 + ["pair", "both", "array", "option", "list", "heap"])
        type = {"guard": "Guard", "pair": "Pair", "both": "Both", "array": "Guard[2]", "option": "Guard?",
                "list": f"list.List<Guard, {ROOM}>", "heap": "list.List<Guard>"}[kind]
        value = self.value(kind)
        v = Var(self.name("v"), kind)
        v.loop = self.loops
        self.vars.append(v)
        return Node(f"{type} {v.name} = {value.text};", lambda w: w.declare(v.name, value.run(w)))

    def handled(self):
        """A `try` over several values that may fail, with an `else`: what was
        made before the one that failed ends there."""
        r = self.r
        first = self.guard(1)
        a, b = self.id(), self.id()
        (text_a, test_a), (text_b, test_b) = self.cond(), self.cond()

        def made(id, test):
            def make(w):
                if test(w):
                    return Guard(id)
                w.say(str(id))
                raise Leave("handled")
            return Node("", make)
        parts = [first, made(a, test_a), made(b, test_b)]
        text = f"try pick({first.text}, pick(try_make({a}, {text_a}), try_make({b}, {text_b})))"
        v = Var(self.name("v"), "guard")
        v.loop = self.loops
        self.vars.append(v)
        other = self.id()
        leaves = r.random() < 0.5
        how = "break" if self.loops and r.random() < 0.5 else "return"

        def run(w):
            made = []
            try:
                for part in parts:
                    made.append(part.run(w))
            except Leave as out:
                for value in reversed(made):
                    w.end(value)
                if out.how != "handled":
                    raise
                if leaves:
                    w.say(f"d{other}")
                    raise Leave(how)
                w.declare(v.name, Guard(other))
                return
            one, two, three = made
            w.say(f"k{two.id},{three.id}")
            w.end(three)
            w.say(f"k{one.id},{two.id}")
            w.end(two)
            w.declare(v.name, one)
        els = f'{{\n    io.print(" d{other}");\n    {how};\n}}' if leaves else f"make({other});"
        return Node(f"Guard {v.name} = {text} else {els}", run)

    def assign(self):
        """`=` ends the old value, and fills again a place left empty."""
        choices = []
        for v in self.vars:
            if v.kind in ("list", "heap"):
                continue
            if v.kind != "option" and v.kind != "guard" and not v.gone:
                names = {"pair": (".left", ".right"), "both": (".one", ".two"), "array": ("[0]", "[1]")}[v.kind]
                choices += [(v, Place(v.name, v.name + names[at], at)) for at in (0, 1)]
            choices.append((v, None))
        if not choices:
            return self.declare()
        v, place = self.r.choice(choices)
        # The value may move or take from the variable it is put in.
        value = self.guard() if place else self.value(v.kind)
        if place and v.gone:
            return Node(f"_ = {value.text};", lambda w: w.end(value.run(w)))
        if place:
            v.empty.discard(place.at)

            def put(w):
                new = value.run(w)
                old = place.get(w)
                place.put(w, new)
                w.end(old)
            return Node(f"{place.text} = {value.text};", put)
        v.gone = False
        v.empty = set()

        def whole(w):
            new = value.run(w)
            old, w.vars[v.name] = w.vars[v.name], new
            w.end(old)
        return Node(f"{v.name} = {value.text};", whole)

    def call(self):
        r = self.r
        kind = r.choice(["eat", "eat", "both", "drop", "look", "look", "check"])
        if kind == "eat":
            value = self.guard()

            def eat(w):
                got = value.run(w)
                w.say(f"e{got.id}")
                w.end(got)
            return Node(f"eat({value.text});", eat)
        if kind == "both":
            a, b = self.guard(1), self.guard(1)

            def eat_both(w):
                one, two = several(w, [a, b])
                w.say(f"b{one.id},{two.id}")
                w.end(two)
                w.end(one)
            return Node(f"eat_both({a.text}, {b.text});", eat_both)
        if kind == "drop":
            value = self.guard(1)
            return Node(f"_ = {value.text};", lambda w: w.end(value.run(w)))
        if kind == "check":
            text, test = self.cond()

            def check(w):
                if not test(w):
                    raise Leave("error")
            return Node(f"try check({text});", check)
        found = self.places()
        if found and r.random() < 0.6:
            _, place = r.choice(found)
            return Node(f"look({place.text});", lambda w: w.say(f"l{place.get(w).id}"))
        id = self.id()

        def temporary(w):
            w.say(f"l{id}")
            w.frames[-1][1].append(Guard(id))
        return Node(f"look(make({id}));", temporary)

    def collect(self):
        """An operation of a list or of the pool."""
        r = self.r
        found = [v for v in self.vars if v.kind in ("list", "heap") and not v.gone]
        if not found or r.random() < 0.3:
            value = self.guard(1)
            if r.random() < 0.5:
                return Node(f"_ = try Held.add({value.text});", lambda w: w.add(value.run(w)))
            name = self.name("id")
            text, test = self.cond()

            def added(w):
                at = w.add(value.run(w))
                if test(w):
                    old, w.slots[at] = w.slots[at], None
                    w.free.append(at)
                    w.end(old)
            return Node(f"Held.Id {name} = try Held.add({value.text});\nif ({text}) {{\n    _ = Held.remove({name});\n}}", added)
        v = r.choice(found)
        kind = r.choice(["push", "push", "push", "pop", "remove", "clear"])
        if kind == "push":
            value = self.guard(1)
            if v.gone:
                return Node(f"_ = {value.text};", lambda w: w.end(value.run(w)))

            def push(w):
                new = value.run(w)
                parts = w.vars[v.name].parts
                if v.kind == "list" and len(parts) == ROOM:
                    w.end(new)
                    raise Leave("error")
                parts.append(new)
            return Node(f"try {v.name}.push({value.text});", push)
        if kind == "clear":
            def clear(w):
                parts, w.vars[v.name].parts = w.vars[v.name].parts, []
                for part in parts:
                    w.end(part)
            return Node(f"{v.name}.clear();", clear)
        if kind == "pop":
            def pop(w):
                parts = w.vars[v.name].parts
                if parts:
                    w.end(parts.pop())
            return Node(f"_ = {v.name}.pop();", pop)

        at = r.randrange(2)

        def remove(w):
            parts = w.vars[v.name].parts
            if len(parts) > at:
                got = parts.pop(at)
                w.say(f"e{got.id}")
                w.end(got)
        return Node(f"if ({v.name}.len() > {at}) {{\n    eat({v.name}.remove({at}));\n}}", remove)

    # What each path leaves is joined: gone or empty on one is so for all,
    # but a path that leaves the block has no say.

    def state(self):
        return [(v, v.gone, set(v.empty)) for v in self.vars]

    def restore(self, state):
        self.vars = [v for v, _, _ in state]
        for v, gone, empty in state:
            v.gone, v.empty = gone, set(empty)

    def body(self, deep, count=None):
        """A block: its statements, and whether it always leaves."""
        r = self.r
        nodes = []
        for _ in range(count or r.randint(1, 5)):
            if self.budget <= 0:
                break
            self.budget -= 1
            nodes.append(self.statement(deep))
        if deep > 0 and r.random() < 0.25:
            how = r.choice(["return", "return", "break", "continue"] if self.loops else ["return"])
            id = self.id() if how == "return" and r.random() < 0.3 else None

            def leave(w):
                raise Leave("error" if id else how)
            nodes.append(Node("return Error.Bad(Bad.No);" if id else f"{how};", leave))
            return nodes, True
        return nodes, False

    def inner(self, deep):
        before = [v for v in self.vars]
        nodes, left = self.body(deep)
        after = [(v, v.gone, set(v.empty)) for v in before]
        return nodes, left, after

    def join(self, before, ways):
        self.restore(before)
        stay = [after for left, after in ways if not left]
        if not stay:
            return
        for i, (v, _, _) in enumerate(before):
            v.gone = any(after[i][1] for after in stay)
            v.empty = set().union(*(after[i][2] for after in stay))

    def statement(self, deep):
        r = self.r
        kind = r.choice(["declare"] * 5 + ["handled"] + ["assign"] * 4 + ["call"] * 4 + ["collect"] * 3
                        + (["if"] * 4 + ["for", "block", "switch"] if deep < 3 else []) + ["defer"])
        if kind == "defer":
            id = self.id()
            return Node(f'defer io.print(" d{id}");', lambda w: w.frames[-1][0].append(("defer", f"d{id}")))
        if kind == "if":
            text, test = self.cond()
            before = self.state()
            yes, yes_left, after_yes = self.inner(deep + 1)
            self.restore(before)
            no, no_left, after_no = [], False, before
            if r.random() < 0.6:
                no, no_left, after_no = self.inner(deep + 1)
            if yes_left and no_left:
                # Nothing after it would run.
                last = no.pop()
                no_left = False
                del last
            self.join(before, [(yes_left, after_yes), (no_left, after_no)])
            shown = f"if ({text}) {{\n{shift(yes)}\n}}" + (f" else {{\n{shift(no)}\n}}" if no else "")
            return Node(shown, lambda w: w.block(yes if test(w) else no))
        if kind == "block":
            before = self.state()
            nodes, left, after = self.inner(deep + 1)
            if left:
                nodes.pop()
            self.join(before, [(False, after)])
            return Node(f"{{\n{shift(nodes)}\n}}", lambda w: w.block(nodes))
        if kind == "switch":
            id = self.id()
            text, test = self.cond()

            def switch(w):
                if test(w):
                    w.say(f"l{id}")
                    w.end(Guard(id))
                else:
                    w.say(str(id))
                    w.say("no")
            name = self.name("got")
            return Node(f"switch (try_make({id}, {text})) {{\n    case ok {name}:\n        look({name});\n"
                        f'    case err _:\n        io.print(" no");\n}}', switch)
        if kind == "for":
            turns = r.randint(1, 3)
            before = self.state()
            self.loops += 1
            name = self.name("t")
            self.turns.append((name, turns))
            nodes, left, after = self.inner(deep + 1)
            if left:
                nodes.pop()
            self.turns.pop()
            self.loops -= 1
            self.join(before, [(False, after)])
            # A turn may leave before it fills a place again.
            for v, gone, empty in before:
                v.gone = v.gone or gone
                v.empty |= empty

            def loop(w):
                for turn in range(turns):
                    w.vars[name] = turn
                    try:
                        w.block(nodes)
                    except Leave as out:
                        if out.how == "break":
                            break
                        if out.how != "continue":
                            raise
            return Node(f"for ({name} in 0..{turns}) {{\n    assert({name} < {turns});\n{shift(nodes)}\n}}", loop)
        return {"declare": self.declare, "handled": self.handled, "assign": self.assign, "call": self.call, "collect": self.collect}[kind]()


def shift(nodes):
    lines = "\n".join(n.text for n in nodes).split("\n")
    return "\n".join("    " + line if line else line for line in lines)


def program(seed, number):
    """The function of one program and what it prints for each input."""
    maker = Maker(f"{seed}/{number}")
    nodes, _ = maker.body(0, 40)
    text = f"void!Error p{number}(u32 k) {{\n    assert(k < {INPUTS});\n{shift(nodes)}\n}}\n"
    lines = []
    for k in range(INPUTS):
        w = World(k)
        end = "ok"
        try:
            w.block(nodes)
        except Leave as out:
            end = "err" if out.how == "error" else "ok"
        lines.append(f"{number}/{k}: " + " ".join(w.out + [end] + sorted(str(g.id) for g in w.slots if g)))
    return text, lines


def source(programs):
    calls = "".join(f"""        io.print("{n}/{{k}}:");
        if (p{n}(k) is err _) {{
            io.print(" err");
        }} else {{
            io.print(" ok");
        }}
        Held.clear();
        io.println("");
""" for n, _, _ in programs)
    return HEAD + "\n" + "\n".join(t for _, t, _ in programs) + f"\nvoid main() {{\n    for (k in 0..u32({INPUTS})) {{\n{calls}    }}\n}}\n"


def line_of(line):
    """The line of a program with what `clear` ended put in order: the places
    of the pool are those that the programs before it left free."""
    words = line.split(" ")
    at = max((i for i, word in enumerate(words) if word in ("ok", "err")), default=len(words)) + 1
    return " ".join(words[:at] + sorted(word for word in words[at:] if word))


def check(grizzly, programs, work):
    """What is wrong with a file of programs, or None."""
    src = os.path.join(work, "drops.grz")
    with open(src, "w", encoding="utf-8") as f:
        f.write(source(programs))
    wanted = sorted(line for _, _, lines in programs for line in lines)
    for extra, flags in (([], f"{WARNINGS} {SANITIZERS}"), (["--release"], WARNINGS)):
        exe = os.path.join(work, "drops")
        code, _, err, hang = run([grizzly, "build", src, "-o", exe] + extra, 300, env={"GRIZZLY_CFLAGS": flags})
        if hang or code != 0:
            return "the build failed\n" + err[:3000]
        code, out, err, hang = run([exe], 60, env={"ASAN_OPTIONS": "detect_leaks=1"})
        if hang or code != 0 or err:
            return f"exit {code}\n" + err[:3000]
        got = sorted(line_of(line) for line in out.splitlines())
        if got != wanted:
            pairs = [(g, w) for g, w in zip(got, wanted) if g != w]
            return "\n".join(f"printed  {g}\nexpected {w}" for g, w in pairs[:3])
    return None


def attack(grizzly, seed, numbers):
    """The findings of the programs `numbers`: (number, text, what is wrong)."""
    programs = [(n, *program(seed, n)) for n in numbers]
    work = tempfile.mkdtemp(prefix="drops-")
    try:
        if check(grizzly, programs, work) is None:
            return []
        found = [(p, check(grizzly, [p], work)) for p in programs]
        found = [(p[0], p[1], wrong) for p, wrong in found if wrong]
        return found or [(numbers[0], "", "the programs differ only together")]
    finally:
        shutil.rmtree(work, ignore_errors=True)


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    p.add_argument("--programs", type=int, default=10000)
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--jobs", type=int, default=os.cpu_count() or 1)
    p.add_argument("--grizzly", default=None, help="the compiler to attack (default: target/debug)")
    args = p.parse_args(argv)
    grizzly = os.path.abspath(args.grizzly or grizzly_path())
    files = [range(i, min(i + IN_A_FILE, args.programs)) for i in range(0, args.programs, IN_A_FILE)]
    found = []
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as jobs:
        for some in jobs.map(lambda numbers: attack(grizzly, args.seed, numbers), files):
            found += some
    for number, text, wrong in found[:10]:
        print(f"--- program {number} of seed {args.seed}\n{text}\n{wrong}\n")
    print(f"{args.programs} programs of seed {args.seed}, {INPUTS} inputs each: {len(found)} wrong")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
