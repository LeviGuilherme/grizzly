#!/usr/bin/env python3
"""The stack each task uses against the one calculated for it (SC-002 of
specs/030-calculated-stacks).

    python3 tests/tasks/stacks.py [--grizzly target/release/grizzly] [--cc clang]

Each program of tasks of the acceptance suite is built with its groups made by
`task.group_in(mem.heap)`, so every stack has the size the compiler calculated.
The same C is then compiled again with more room below each stack, filled with
one byte: what a task touched must not pass its size. It exits with 1 when it
does.
"""

import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from repeat import expected

ROOT = Path(__file__).resolve().parents[2]

# Tasks that call themselves, or a closure of the type of their own: no size is
# calculated for them.
NO_SIZE = ("p09_", "p37_")

MORE = 16 * 1024

SEEN = """
typedef struct { void (*run)(void *); size_t asked; _Atomic(size_t) used; } grz_most_t;
static grz_most_t grz_most[64];
static void grz_see(const grz_sched_t *t, size_t used) {
    for (int i = 0; i < 64; i++) {
        if (grz_most[i].run != t->run) continue;
        size_t most = atomic_load(&grz_most[i].used);
        while (used > most && !atomic_compare_exchange_weak(&grz_most[i].used, &most, used)) continue;
    }
}
static void grz_tell(void) {
    FILE *f = fopen("used.txt", "w");
    for (int i = 0; i < 64 && grz_most[i].run; i++)
        fprintf(f, "%d %zu %zu\\n", i, grz_most[i].asked, atomic_load(&grz_most[i].used));
    fclose(f);
}
static void grz_ask(void (*run)(void *), size_t asked) {
    static grz_lock_t lock;
    grz_lock(&lock);
    for (int i = 0; i < 64; i++) {
        if (grz_most[i].run == run) break;
        if (grz_most[i].run) continue;
        if (i == 0) atexit(grz_tell);
        grz_most[i].asked = asked;
        grz_most[i].run = run;
        break;
    }
    grz_unlock(&lock);
}

/* What a task is, with a copy"""


def once(text, old, new):
    assert text.count(old) == 1, f"{text.count(old)} times: {old}"
    return text.replace(old, new)


def package(program, folder):
    """The program as a package, with its groups in `mem.heap`. Whether it has
    one: the stacks of a supervised group always grow."""
    found = False
    if program.name == "main.grz":
        shutil.copytree(program.parents[1], folder, dirs_exist_ok=True)
    else:
        (folder / "src").mkdir(parents=True)
        shutil.copy(program, folder / "src/main.grz")
        project = '[package]\nname = "measured"\nversion = "0.1.0"\n'
        (folder / "grizzly.toml").write_text(project, encoding="utf-8")
    for path in folder.rglob("*.grz"):
        text = path.read_bytes().decode("utf-8").replace("\r\n", "\n")
        if "task.group" not in text:
            continue
        found = True
        text = re.sub(r"task\.group(\(\)|_in\([\w.]+\))", "task.group_in(mem.heap)", text)
        if "import std.mem;" not in text:
            text = text.replace("import std.task;", "import std.mem;\nimport std.task;", 1)
        path.write_bytes(text.encode("utf-8"))
    return found


def measure(args, program, release, folder):
    name = f"{program.stem if program.name != 'main.grz' else program.parents[2].name}"[:28]
    how = "release" if release else "development"
    if not package(program, folder / "package"):
        print(f"none {name} {how}: no group", flush=True)
        return True
    built = subprocess.run([args.grizzly, "build", *(["--release"] if release else [])], cwd=folder / "package",
                           capture_output=True, text=True, encoding="utf-8")
    if built.returncode != 0:
        print(f"FAIL {name} {how}: it does not build\n{built.stderr}", flush=True)
        return False
    sizes = next((folder / "package/build").rglob("grz_stacks.c"), None)
    if not sizes:
        print(f"none {name} {how}: no group", flush=True)
        return True
    c = sizes.parent
    s = (c / "grz_sched.c").read_text(encoding="utf-8")
    s = once(s, "\n/* What a task is, with a copy", SEEN)
    s = once(s, "    room = (room + 15) / 16 * 16;\n",
             f"    grz_ask(run, room);\n    room = (room + 15) / 16 * 16 + {MORE};\n")
    s = once(s, "    grz_make_packed(&t->context, block, room);\n",
             "    memset(block, 0xA5, room);\n    grz_make_packed(&t->context, block, room);\n")
    s = once(s, "    grz_group_t *g = t->group;\n#if defined(GRZ_PACKED)\n    if (!t->room)\n",
             "    grz_group_t *g = t->group;\n    if (t->room) {\n        size_t left = 0;\n"
             "        while (left < t->room && t->block[left] == 0xA5) left++;\n"
             "        grz_see(t, t->room - left);\n    }\n#if defined(GRZ_PACKED)\n    if (!t->room)\n")
    s = once(s, "static void grz_sched_free(grz_sched_t *t) {",
             "static void grz_see(const grz_sched_t *t, size_t used);\nstatic void grz_sched_free(grz_sched_t *t) {")
    (c / "grz_sched.c").write_text(s, encoding="utf-8", newline="\n")
    units = [p.name for p in c.glob("*.c")]
    if release:
        # One unit holds every module of the program.
        units = [u for u in units if u in ("grz_unit.c", "grz_sched.c", "grz_stacks.c", "grz_exe.c")]
    flags = ["-std=c11", "-w", "-I."] + (["-O2"] if release else ["-g", "-O0", "-DGRZ_ERROR_PATH", "-DGRZ_DEBUG"])
    if sys.platform.startswith("linux"):
        flags += ["-pthread", "-fstack-clash-protection", "-Wl,-z,now"]
    elif sys.platform == "darwin":
        flags += ["-Wl,-bind_at_load"]
    subprocess.run([args.cc, *flags, *units, "-o", "x.exe"], cwd=c, check=True)
    typed = expected(program.read_text(encoding="utf-8"))["stdin"].encode()
    p = subprocess.run([str(c / "x.exe")], cwd=c, input=typed, capture_output=True, timeout=60)
    if p.returncode not in (0, 101) or not (c / "used.txt").exists():
        print(f"FAIL {name} {how}: exit code {p.returncode}\n{p.stderr.decode(errors='replace')[:2000]}", flush=True)
        return False
    ok, rows = True, 0
    for line in (c / "used.txt").read_text().splitlines():
        task, asked, used = map(int, line.split())
        if not used:
            continue
        rows += 1
        good = used <= asked
        ok = ok and good
        print(f"{'ok  ' if good else 'FAIL'} {name} {how} {task}: {used} of {asked}", flush=True)
    if not rows:
        print(f"none {name} {how}: no task ended", flush=True)
    return ok


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--grizzly", default=str(ROOT / "target/release/grizzly"))
    parser.add_argument("--cc", default=os.environ.get("CC", "clang"))
    parser.add_argument("--only", default="", help="programs with this in the path")
    args = parser.parse_args()
    args.grizzly = str(Path(args.grizzly).resolve())
    programs = []
    for path in sorted((ROOT / "tests/etapa-7/pass").iterdir()):
        if path.is_dir():
            path = next(path.rglob("main.grz"))
        text = path.read_text(encoding="utf-8")
        if args.only not in path.as_posix() or path.name.startswith(NO_SIZE) or "import std.task" not in text:
            continue
        programs += [(path, release) for release in (False, True)]

    def one(what):
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
            return measure(args, *what, Path(tmp))

    with ThreadPoolExecutor(os.cpu_count()) as pool:
        ok = all(list(pool.map(one, programs)))
    sys.exit(not ok)


if __name__ == "__main__":
    main()
