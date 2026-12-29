"""A trap at each check of a program, one at a time, inside a supervised group.

The `main` of each program becomes the work of a task of a supervised group
(Chapter 26). A first run lists the checks the task passes through; then the
program runs once for each place, with a trap at the first time, at the second
and at the last time it gets there. The task has to end alone and leave
nothing behind: the sanitizers of addresses, of leaks and of undefined
behaviour watch each run (SC-002 of specs/031-failures-and-orders).

    python3 tests/tasks/fail_everywhere.py [--grizzly <path>] [--jobs n] <program.grz>...
"""

import argparse
import os
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CLANG = [
    "clang", "-std=c11", "-g", "-O2", "-w", "-pthread", "-fno-omit-frame-pointer",
    "-fsanitize=address,undefined", "-fno-sanitize-recover=all",
]
MAIN = """
struct GrzAll : grz_all.Job {
    void run(Self all) {
        _ = all;
        %s
    }
}

void main() {
    grz_all.Supervised workers = grz_all.supervised();
    GrzAll all = {};
    workers.start(all);
    workers.join();
    grz_io.println("the end of main");
}
"""
# What the runtime asks at each check: whether this is the one that fails.
DECLARES = """
#if defined(GRZ_SUPERVISED)
_Bool grz_inject(const char *kind, const char *file, int line);
extern _Thread_local int grz_calm;
#else
#define grz_inject(kind, file, line) 0
#endif
"""
INJECTS = """
#include <stdarg.h>
_Thread_local int grz_calm;
bool grz_inject(const char *kind, const char *file, int line) {
    static atomic_long count;
    static atomic_int ready;
    static long at;
    static FILE *list;
    static grz_lock_t once;
    grz_worker_t *w = grz_me();
    grz_sched_t *t = w ? w->task : NULL;
    if (!t || !t->group || !t->group->supervised || t->failing || grz_calm) return false;
    if (!atomic_load(&ready)) {
        grz_lock(&once);
        if (!atomic_load(&ready)) {
            const char *n = getenv("GRZ_FAIL_AT"), *to = getenv("GRZ_FAIL_LIST");
            at = n ? atol(n) : -1;
            list = to ? fopen(to, "w") : NULL;
            atomic_store(&ready, 1);
        }
        grz_unlock(&once);
    }
    long i = atomic_fetch_add(&count, 1);
    if (list && i < 2000000) fprintf(list, "%ld %s:%d:%s\\n", i, file, line, kind);
    return i == at;
}
"""


def wrapped(text):
    """The program with its `main` as the work of a task."""
    found = re.search(r"^(?:void|void!\S+) main\(\) \{", text, re.M)
    if not found:
        return None
    call = "was_main();" if found[0].startswith("void ") else "try was_main() else {}"
    text = text.replace(found[0], found[0].replace("main", "was_main"), 1)
    names = "import std.task as grz_all;\nimport std.io as grz_io;\n"
    return names + text + MAIN % call


def with_checks(files):
    """Each check of the C asks `grz_inject` too."""
    rt = files["grz_rt.h"]
    rt = rt.replace('#include "grz_sched.h"\n#endif\n', '#include "grz_sched.h"\n#endif\n' + DECLARES, 1)
    ask = lambda args: "grz_inject(%s)" % args
    # `if (test) grz_trap("kind", f, l);`, on one line or on two of a macro.
    one = re.compile(r"if \((.*)\)( \{\s*\\\n\s*| )grz_trap\(([^;]*)\);")
    rt, n = one.subn(lambda m: f"if ({ask(m[3])} || ({m[1]})){m[2]}grz_trap({m[3]});", rt)
    assert n > 20, "the checks of the runtime are not where this looks for them"
    files["grz_rt.h"] = rt
    files["grz_sched.c"] += INJECTS
    asserts = re.compile(r"if \((.*)\) \{\n((?:#line .*\n)?\s*)grz_assert_begin\((\"(?:[^\"\\]|\\.)*\"), (.*)\);")
    # The checks of the library where it gives memory back, or changes one
    # block for another, never fail: only what a `drop` of the program runs
    # there does.
    head = files["grz_program.h"]
    head = re.sub(r"\b((?:grz_(?:list|map|text)_\w+_release|\w+__qend)\(x\);)", r"{ int c = grz_calm; grz_calm = 1; \1 grz_calm = c; }", head)
    head = re.sub(r"(x->grz_live = 2; )(\w+\(x\);)", r"\1{ int c = grz_calm; grz_calm = 0; \2 grz_calm = c; }", head)
    files["grz_program.h"] = head
    # With the sanitizers every stack grows, so nobody reads the sizes.
    sizes = {w for body in files.values() for w in re.findall(r"\bgrz_(?:room|need)_\w+", body)}
    files["grz_sched.c"] += "".join(f"const size_t {w} = {1024 if 'room' in w[:8] else 0};\n" for w in sorted(sizes))
    grows = re.compile(r"= (\w+_(?:resize|hid_more|_qmore|grow|List_\w+_insert)(?:_at)?\(.*\));")
    # The wrapper has names that the cases do not use for their variables.
    calm = r"= ({ int grz_was = grz_calm; grz_calm = 1; __auto_type grz_got = \1; grz_calm = grz_was; grz_got; });"
    for name in files:
        if name.endswith(".c") and name != "grz_sched.c":
            files[name] = grows.sub(calm, files[name])
            files[name] = asserts.sub(
                lambda m: f'if ({ask(chr(34) + "assert" + chr(34) + ", " + m[4])} || ({m[1]})) {{\n{m[2]}grz_assert_begin({m[3]}, {m[4]});',
                files[name])
    return files


def run(program, folder, env, seconds):
    env = {**os.environ, "ASAN_OPTIONS": "detect_leaks=1", **env}
    try:
        return subprocess.run([program], cwd=folder, env=env, capture_output=True, timeout=seconds, stdin=subprocess.DEVNULL)
    except subprocess.TimeoutExpired:
        return None


def places(listing):
    """The numbers of the checks to fail: of each place the first, the second
    and the last."""
    found = {}
    if not listing.exists():
        return found
    for line in listing.read_text(errors="replace").splitlines():
        n, _, place = line.partition(" ")
        if n.isdigit() and place.count(":") >= 2:
            found.setdefault(place, []).append(int(n))
    out = {}
    for place, all_of in found.items():
        for n in {all_of[0], all_of[1 % len(all_of)], all_of[-1]}:
            out[n] = place
    return out


def check(grizzly, path, pool, most):
    text = wrapped(path.read_text())
    if text is None:
        return path, 0, ["skipped: no `main` that a task can run"]
    with tempfile.TemporaryDirectory() as folder:
        folder = Path(folder)
        source = folder / path.name
        source.write_text(text)
        c = subprocess.run([grizzly, "emit-c", source], capture_output=True, text=True)
        if c.returncode:
            return path, 0, ["skipped: " + c.stderr.splitlines()[0]]
        parts = re.split(r"^/\* ==== (\S+) ==== \*/\n", c.stdout, flags=re.M)
        files = with_checks(dict(zip(parts[1::2], parts[2::2])))
        for name, body in files.items():
            (folder / name).write_text(body)
        program = folder / "program"
        sources = [n for n in files if n.endswith(".c")]
        built = subprocess.run([*CLANG, "-o", program, *sources, "-lm"], cwd=folder, capture_output=True, text=True)
        if built.returncode:
            return path, 0, ["the C does not build: " + built.stderr[:2000]]
        first = run(program, folder, {"GRZ_FAIL_LIST": "list"}, 60)
        if first is None or first.returncode:
            told = first.stderr.decode(errors="replace")[-2000:] if first else "no end"
            return path, 0, ["with no trap: " + told]
        chosen = sorted(places(folder / "list").items())
        if most and len(chosen) > most:
            chosen = chosen[:: len(chosen) // most + 1]

        def fails(item):
            n, place = item
            r = run(program, folder, {"GRZ_FAIL_AT": str(n)}, 30)
            if r is None:
                return f"{n} {place}: no end"
            told = (r.stdout[-200:] + r.stderr).decode(errors="replace")
            # A task of a common group that the first trap sent the wrong way
            # stops the program, and so does a trap while the task ends.
            if r.returncode == 101 and len(re.findall(r"^(?:trap:|assert failed)", told, re.M)) > 1:
                return None
            if r.returncode or "the end of main" not in told:
                return f"{n} {place}: exit {r.returncode}\n{told[-3000:]}"
            return None

        bad = [b for b in pool.map(fails, chosen) if b]
        return path, len(chosen), bad


def main():
    args = argparse.ArgumentParser()
    args.add_argument("--grizzly", default=str(ROOT / "target/release/grizzly"))
    args.add_argument("--jobs", type=int, default=os.cpu_count())
    args.add_argument("--most", type=int, default=0, help="the most places of one program")
    args.add_argument("programs", nargs="+", type=Path)
    args = args.parse_args()
    failed = total = skipped = 0
    with ThreadPoolExecutor(args.jobs) as pool, ThreadPoolExecutor(args.jobs) as outer:
        each = outer.map(lambda p: check(args.grizzly, p, pool, args.most), args.programs)
        for path, n, bad in each:
            total += n
            if bad and bad[0].startswith("skipped"):
                skipped += 1
                print(f"-     {path.name}: {bad[0]}", flush=True)
                continue
            failed += bool(bad)
            print(f"{'FAIL' if bad else 'ok':5} {path.name}: {n} traps, {len(bad)} wrong", flush=True)
            for b in bad[:3]:
                print("      " + b.replace("\n", "\n      "))
    print(f"\n{total} traps, {failed} programs wrong, {skipped} skipped")
    sys.exit(failed > 0)


if __name__ == "__main__":
    main()
