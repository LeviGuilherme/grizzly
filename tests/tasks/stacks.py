#!/usr/bin/env python3
"""The stack each task uses against the one calculated for it (feature 030).

    python3 tests/tasks/stacks.py [--grizzly target/release/grizzly] [--cc clang]

Each task program of the acceptance suite is built with every task on a stack
of the program's memory, filled with one byte, and the C library on the stack
of the thread. What a task touched must not pass the deepest path of its calls,
with the sizes that the C compiler reported for the same build. It exits with 1
when it does.
"""

import argparse
import os
import platform
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from repeat import expected

ROOT = Path(__file__).resolve().parents[2]

# Tasks that call themselves: no size is calculated for them.
NO_SIZE = ("p09_", "t01_")

CALL = re.compile(r"([A-Za-z_]\w*)\s*\(")

# The change of stacks and the call on another one are written in assembly:
# what they put on the stack, with the return.
SWITCH = 34 if os.name == "nt" else 20 if platform.machine() in ("arm64", "aarch64") else 8
ASSEMBLY = {"grz_switch": SWITCH * 8, "grz_on_thread": 6 * 8 if os.name == "nt" else 2 * 8}
# A function that calls nobody may write 128 bytes below its stack, and the C
# library copies and clears memory in less.
BELOW = 128

ROOM = 64 * 1024

PROOF = """
static bool grz_proof_make(grz_sched_t *t) {
    unsigned char *s = malloc(%(room)d);
    if (!s) return false;
    memset(s, 0xA5, %(room)d);
    t->stack = s;
    t->room = %(room)d;
    grz_make_packed(&t->context, s, %(room)d);
    return true;
}
static void grz_proof_end(grz_sched_t *t) {
    unsigned char *top = t->stack + %(room)d, *at = t->stack;
    while (at < top && *at == 0xA5) at++;
    for (int i = 0; grz_proof_tasks[i].name; i++) {
        if (grz_proof_tasks[i].run != t->run) continue;
        size_t used = (size_t)(top - at), most = atomic_load(&grz_proof_tasks[i].used);
        while (used > most && !atomic_compare_exchange_weak(&grz_proof_tasks[i].used, &most, used)) continue;
    }
    free(t->stack);
}
"""

TASK = "typedef struct { const char *name; void (*run)(void *); _Atomic(size_t) used; } grz_proof_t;\n"

END = """
#include <stdatomic.h>
%(task)s
%(names)s
grz_proof_t grz_proof_tasks[] = {%(rows)s {0, 0, 0}};
void grz_proof_say(void) {
    FILE *f = fopen("used.txt", "w");
    for (int i = 0; grz_proof_tasks[i].name; i++)
        fprintf(f, "%%s %%zu\\n", grz_proof_tasks[i].name, atomic_load(&grz_proof_tasks[i].used));
    fclose(f);
}
"""


def once(text, old, new):
    assert text.count(old) == 1, f"{text.count(old)} times: {old}"
    return text.replace(old, new)


def sources(grizzly, program, folder):
    """Writes the C of a program, ready to measure, and gives its tasks."""
    c = subprocess.run([grizzly, "emit-c", str(program)], capture_output=True, check=True)
    text = c.stdout.decode("utf-8").replace("\r\n", "\n")
    parts = re.split(r"^/\* ==== (\S+) ==== \*/\n", text, flags=re.M)
    files = dict(zip(parts[1::2], parts[2::2]))
    s = files["grz_sched.c"]
    s = once(s, "static _Noreturn void grz_schedule(void);\n",
             TASK + "extern grz_proof_t grz_proof_tasks[];\n" + PROOF % {"room": ROOM}
             + "static _Noreturn void grz_schedule(void);\n")
    s = once(s, "grz_unmake(&t->context, t->stack);", "grz_proof_end(t);")
    s = once(s, "!grz_make(&t->context, &t->stack)", "!grz_proof_make(t)")
    files["grz_sched.c"] = s
    files["grz_out.h"] = (ROOT / "src/rt/grz_out.h").read_text(encoding="utf-8")
    unit = "#define GRZ_SINGLE_UNIT 1\n"
    unit += "".join(f'#include "{n}"\n' for n in files if n.endswith(".c") and n != "grz_sched.c")
    names = sorted(set(re.findall(r"\bgrz_run_\w+", "".join(v for n, v in files.items() if n != "grz_sched.c"))))
    main = [n for n in files if re.search(r"^int main\(", files[n], re.M)][0]
    files[main] = re.sub(r"^(int main\([^)]*\) \{\n)", r"\1    void grz_proof_say(void); atexit(grz_proof_say);\n",
                         files[main], flags=re.M)
    unit += END % {"task": TASK, "names": "", "rows": "".join(f'{{"{n}", {n}, 0}}, ' for n in names)}
    files["grz_unit.c"] = unit
    for name, body in files.items():
        (folder / name).write_text(body, encoding="utf-8", newline="\n")
    return names


def functions(text):
    """name -> what its body calls, of C already preprocessed."""
    text = re.sub(r'"(\\.|[^"\\\n])*"|\'(\\.|[^\'\\\n])*\'', '""', text)
    text = re.sub(r"^\s*#.*$", "", text, flags=re.M)
    out, i, start = {}, 0, 0
    while i < len(text):
        c = text[i]
        if c == ";":
            start = i + 1
        elif c == "{":
            head, depth, j = text[start:i], 1, i + 1
            while depth:
                depth += {"{": 1, "}": -1}.get(text[j], 0)
                j += 1
            name = re.search(r"(\w+)\s*\((?:[^()]|\([^()]*\))*\)\s*$", head)
            if name and "=" not in head:
                body = text[i:j]
                calls = out.setdefault(name[1], set())
                calls.update(CALL.findall(body))
                calls.update("vt->" + m for m in re.findall(r"vt->(\w+)\s*\(", body))
                if re.search(r"(\.|->)call\s*\(", body):
                    calls.add("fn->")
            i = start = j
            continue
        i += 1
    return out


def deepest(graph, size):
    """The function that gives the bytes of the deepest path from a name."""
    for name, calls in graph.items():
        for call in list(calls):
            if call.startswith("vt->"):
                calls |= {t for t in graph if t.startswith("grz_th_") and t.endswith("_" + call[4:])}
            elif call == "fn->":
                calls |= {t for t in graph if re.match(r"grz_(fn|th)_", t)}
    memo, on = {}, []

    def deep(name):
        if name in ASSEMBLY:
            return ASSEMBLY[name], [f"{name}:{ASSEMBLY[name]}"]
        if name in memo:
            return memo[name]
        if name in on:
            return 0, []
        on.append(name)
        best = max((deep(m) for m in graph[name] if m in graph or m in ASSEMBLY), default=(0, []),
                   key=lambda x: x[0])
        on.pop()
        # Without a size it is inside whoever calls it.
        own = size[name] + 8 if name in size else 0
        memo[name] = (best[0] + own, ([f"{name}:{own}"] if own else []) + best[1])
        return memo[name]

    return deep


def measure(args, program, level, folder):
    names = sources(args.grizzly, program, folder)
    flags = ["-std=c11", level, "-w", "-DGRZ_PACKED", "-U_FORTIFY_SOURCE", "-I."]
    if level == "-O0":
        flags += ["-g", "-DGRZ_ERROR_PATH", "-DGRZ_DEBUG"]
    if sys.platform.startswith("linux"):
        flags += ["-pthread", "-fstack-clash-protection"]
    graph, size = {}, {}
    for unit in ("grz_unit", "grz_sched"):
        subprocess.run([args.cc, *flags, "-fstack-usage", "-c", unit + ".c", "-o", unit + ".o"], cwd=folder, check=True)
        c = subprocess.run([args.cc, *flags, "-E", "-P", unit + ".c"], cwd=folder, check=True, capture_output=True)
        for name, calls in functions(c.stdout.decode("utf-8", "replace")).items():
            graph.setdefault(name, set()).update(calls)
        for line in (folder / (unit + ".su")).read_text(encoding="utf-8").splitlines():
            where, n, kind = line.split("\t")
            name = where.split(":")[-1].split(".")[0]
            size[name] = max(size.get(name, 0), int(n))
            assert kind == "static", line
    link = {"linux": ["-pthread", "-lm", "-Wl,-z,now"], "darwin": ["-Wl,-bind_at_load"]}.get(sys.platform, [])
    subprocess.run([args.cc, "grz_unit.o", "grz_sched.o", *link, "-o", "x.exe"], cwd=folder, check=True)
    p = subprocess.run([str(folder / "x.exe")], cwd=folder, input=expected(program.read_text(encoding="utf-8"))["stdin"].encode(), capture_output=True, timeout=60)
    if p.returncode not in (0, 101) or not (folder / "used.txt").exists():
        print(f"FAIL {program.stem} {level}: exit code {p.returncode}\n{p.stderr.decode(errors='replace')[:2000]}")
        return False
    deep, ok, rows = deepest(graph, size), True, 0
    begin = size["grz_begin"] + 8
    leave = deep("grz_go")
    for line in (folder / "used.txt").read_text().splitlines():
        name, used = line.split()
        used = int(used)
        if not used:
            continue
        rows += 1
        total, path = max(deep(name), leave, key=lambda x: x[0])
        total += begin + BELOW
        good = used <= total
        ok = ok and good
        print(f"{'ok  ' if good else 'FAIL'} {program.parent.name}/{program.stem[:24]} {level} {name[8:]}: {used} of {total}", flush=True)
        if not good or args.paths:
            print("    ", " > ".join(path))
    if not rows:
        print(f"none {program.stem} {level}: no task ended", flush=True)
    return ok


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--grizzly", default=str(ROOT / "target/release/grizzly"))
    parser.add_argument("--cc", default=os.environ.get("CC", "clang"))
    parser.add_argument("--only", default="")
    parser.add_argument("--paths", action="store_true", help="show the deepest path of every task")
    args = parser.parse_args()
    programs = []
    for path in sorted((ROOT / "tests/etapa-7/pass").iterdir()):
        if path.is_dir():
            path = next(path.rglob("main.grz"))
        text = path.read_text(encoding="utf-8")
        if args.only not in path.as_posix() or path.name.startswith(NO_SIZE) or "import std.task" not in text:
            continue
        programs += [(path, level) for level in ("-O0", "-O2")]

    def one(what):
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
            return measure(args, *what, Path(tmp))

    with ThreadPoolExecutor(os.cpu_count()) as pool:
        ok = all(list(pool.map(one, programs)))
    sys.exit(not ok)


if __name__ == "__main__":
    main()
