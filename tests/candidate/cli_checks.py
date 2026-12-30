"""Command-line checks of an installed Grizzly that the acceptance suite does
not make: the trap's exit code from a fresh file, `grizzly fmt` and `--check`,
the C that `grizzly emit-c` writes for the queue of Chapter 17, a package
made with `grizzly new` that depends on a library made the same way, and the
tools of Chapter 34 as installed: JSON, help, fix, doc and the debugger's
scripts next to the program; and a chip: `grizzly toolchain`, the driver of
Chapter 29 in the emulator, typed to as a reader does, and a program for the
Arduino Uno.

    python tests/candidate/cli_checks.py <trap|fmt|emit-c|package|tools|board> [--grizzly <path>]

Exits 0 when the check holds and 1 with what differed. The compiler is
$GRIZZLY_BIN, or `grizzly` on the PATH.
"""

import argparse
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
BOOK = os.path.join(ROOT, "tests", "book")
TRAP_EXIT = 101

TRAP_PROGRAM = """void main() {
    u8 a = 200;
    u8 b = 100;
    u8 c = a + b;
}
"""
TRAP_LINE = 4

BRACELESS = "    if (true) return;\n"


class CheckFailed(Exception):
    pass


def run(cmd, **kw):
    print("$ " + " ".join(cmd), flush=True)
    proc = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, encoding="utf-8", errors="replace", **kw)
    if proc.stdout:
        print(proc.stdout.rstrip())
    if proc.stderr:
        print(proc.stderr.rstrip())
    return proc


def expect(condition, message):
    if not condition:
        raise CheckFailed(message)


def without_header(text):
    """The program of an extracted case, without the comment lines above it."""
    lines = text.splitlines(keepends=True)
    i = 0
    while i < len(lines) and lines[i].startswith("//"):
        i += 1
    while i < len(lines) and lines[i].strip() == "":
        i += 1
    return "".join(lines[i:])


def check_trap(grizzly, work):
    src = os.path.join(work, "trap.grz")
    with open(src, "w", encoding="utf-8", newline="\n") as f:
        f.write(TRAP_PROGRAM)
    p = run([grizzly, "run", "trap.grz"], cwd=work)
    expect(p.returncode == TRAP_EXIT, f"exit code {p.returncode}, expected {TRAP_EXIT}")
    expect(f"trap: overflow at trap.grz:{TRAP_LINE}" in p.stderr, f"no `trap: overflow at trap.grz:{TRAP_LINE}` on standard error")


def check_fmt(grizzly, work):
    with open(os.path.join(BOOK, "build", "ch02-02.grz"), encoding="utf-8") as f:
        messy = without_header(f.read())
    with open(os.path.join(BOOK, "build", "ch02-01.grz"), encoding="utf-8") as f:
        tidy = without_header(f.read())
    src = os.path.join(work, "hello-world.grz")
    with open(src, "w", encoding="utf-8", newline="\n") as f:
        f.write(messy)
    p = run([grizzly, "fmt", "--check", src])
    expect(p.returncode == 1, f"fmt --check on the messy program exited with {p.returncode}, expected 1")
    expect("hello-world.grz" in p.stdout + p.stderr, "fmt --check did not name the file")
    with open(src, encoding="utf-8") as f:
        expect(f.read() == messy, "fmt --check changed the file")
    p = run([grizzly, "fmt", src])
    expect(p.returncode == 0, f"fmt exited with {p.returncode}")
    with open(src, encoding="utf-8") as f:
        got = f.read().replace("\r\n", "\n")
    expect(got == tidy, "fmt did not turn the messy program into the first program of Chapter 2:\n" + got)
    p = run([grizzly, "fmt", "--check", src])
    expect(p.returncode == 0 and p.stdout.strip() == "", f"fmt --check on the tidy program exited with {p.returncode}")
    broken = tidy.replace("void main() {\n", "void main() {\n" + BRACELESS, 1)
    expect(broken != tidy, "the tidy program has no `void main() {` line")
    with open(src, "w", encoding="utf-8", newline="\n") as f:
        f.write(broken)
    p = run([grizzly, "fmt", src])
    expect(p.returncode != 0 and "E0003" in p.stdout + p.stderr, "fmt of a body without braces did not report E0003")
    with open(src, encoding="utf-8") as f:
        expect(f.read().replace("\r\n", "\n") == broken, "fmt changed a file it refused")


def function_body(c, name):
    m = re.search(r"^GRZ_FN [^\n;]*\b" + re.escape(name) + r"\([^\n;]*\) \{\n(.*?)^\}", c, re.S | re.M)
    expect(m is not None, f"no body of `{name}` in the C")
    return m.group(1)


def check_emit_c(grizzly, work):
    wire = os.path.join(work, "wire")
    shutil.copytree(os.path.join(BOOK, "pass", "ch17-14"), wire)
    p = run([grizzly, "run", wire])
    expect(p.returncode == 0, f"grizzly run wire exited with {p.returncode}")
    expect(p.stdout.splitlines()[:1] == ["fila cheia, 5 ficou de fora"], "the queue program did not print the book's first line")
    p = run([grizzly, "emit-c", wire])
    expect(p.returncode == 0, f"emit-c exited with {p.returncode}")
    c = p.stdout
    for name in ("queue_Queue_u8_4_push", "queue_Queue_main_Reading_8_push"):
        expect(re.search(r"^GRZ_FN [^\n]*\b" + name + r"\(", c, re.M), f"no function `{name}` in the C")
    for name in ("queue_Queue_u8_4_push", "queue_Queue_u8_4_pop"):
        body = function_body(c, name)
        expect("grz_index_" not in body, f"`{name}` still checks an index")
        expect("grz_add_usize" not in body, f"`{name}` still checks an addition")


def check_package(grizzly, work):
    p = run([grizzly, "new", "hello"], cwd=work)
    expect(p.returncode == 0, f"grizzly new exited with {p.returncode}")
    hello = os.path.join(work, "hello")
    for name in ("grizzly.toml", "grizzly.lock", ".gitignore", os.path.join("src", "main.grz")):
        expect(os.path.isfile(os.path.join(hello, name)), f"grizzly new wrote no {name}")
    p = run([grizzly, "run"], cwd=hello)
    expect(p.returncode == 0, f"grizzly run exited with {p.returncode}")
    expect(p.stdout.strip() == "Hello from hello!", "the new program did not print `Hello from hello!`")
    p = run([grizzly, "test"], cwd=hello)
    expect(p.returncode == 0, f"grizzly test exited with {p.returncode}")
    p = run([grizzly, "build"], cwd=hello)
    expect(p.returncode == 0, f"grizzly build exited with {p.returncode}")
    exe = os.path.join(hello, "build", "hello" + (".exe" if os.name == "nt" else ""))
    expect(os.path.isfile(exe), "grizzly build wrote no build/hello")
    before = os.stat(exe).st_mtime_ns
    p = run([grizzly, "build"], cwd=hello)
    expect(p.returncode == 0 and os.stat(exe).st_mtime_ns == before, "a build with nothing changed wrote the program again")
    p = run([grizzly, "new", "tools", "--lib"], cwd=work)
    expect(p.returncode == 0, f"grizzly new --lib exited with {p.returncode}")
    p = run([grizzly, "add", "tools", "--path", "../tools"], cwd=hello)
    expect(p.returncode == 0, f"grizzly add exited with {p.returncode}")
    with open(os.path.join(hello, "src", "main.grz"), "w", encoding="utf-8", newline="\n") as f:
        f.write('import std.io;\nimport tools;\n\nvoid main() {\n    u32 n = tools.add(2, 3);\n    io.println("{n}");\n}\n')
    p = run([grizzly, "run"], cwd=hello)
    expect(p.returncode == 0 and p.stdout.strip() == "5", "the program that uses tools did not print 5")
    with open(os.path.join(hello, "grizzly.lock"), encoding="utf-8") as f:
        expect("[lock.tools]" in f.read(), "grizzly.lock has no entry for tools")


MISSING_SEMICOLON = """import std.io;

/// Greets.
pub void main() {
    io.println("ok")
}
"""


def check_tools(grizzly, work):
    src = os.path.join(work, "fixme.grz")
    with open(src, "w", encoding="utf-8", newline="\n") as f:
        f.write(MISSING_SEMICOLON)
    p = run([grizzly, "check", "--format", "json", "fixme.grz"], cwd=work)
    rows = [json.loads(line) for line in p.stderr.splitlines() if line.startswith("{")]
    expect(rows and rows[0] == {"kind": "start", "version": 1}, "the JSON does not start with its version")
    found = [r for r in rows if r.get("kind") == "diagnostic"]
    expect(len(found) == 1 and found[0]["code"] == "E0002" and found[0]["line"] == 5, "no E0002 at line 5 in the JSON")
    expect(found[0]["fixes"], "the E0002 carries no fix")
    p = run([grizzly, "help", "E0002"], cwd=work)
    expect(p.returncode == 0 and "E0002" in p.stdout, "grizzly help E0002 explained nothing")
    p = run([grizzly, "fix", "fixme.grz"], cwd=work)
    expect(p.returncode == 0, f"grizzly fix exited with {p.returncode}")
    p = run([grizzly, "run", "fixme.grz"], cwd=work)
    expect(p.returncode == 0 and p.stdout.strip() == "ok", "the fixed program did not print ok")
    p = run([grizzly, "check", "--traps", "fixme.grz"], cwd=work)
    expect(p.returncode == 0, f"grizzly check --traps exited with {p.returncode}")
    p = run([grizzly, "new", "pages", "--lib"], cwd=work)
    expect(p.returncode == 0, f"grizzly new --lib exited with {p.returncode}")
    pages = os.path.join(work, "pages")
    p = run([grizzly, "doc"], cwd=pages)
    expect(p.returncode == 0, f"grizzly doc exited with {p.returncode}")
    expect(os.path.isfile(os.path.join(pages, "build", "doc", "index.html")), "grizzly doc wrote no build/doc/index.html")
    real = shutil.which(grizzly) or grizzly
    share = os.path.join(os.path.dirname(os.path.dirname(os.path.realpath(real))), "share", "grizzly", "debug")
    for name in ("grizzly_gdb.py", "grizzly_lldb.py"):
        expect(os.path.isfile(os.path.join(share, name)), f"the installation has no share/grizzly/debug/{name}")


def talk(cmd, says, limit=120):
    """Runs a program that never ends and types each text once the one before
    it was read. The emulator ends with the command."""
    print("$ " + " ".join(cmd), flush=True)
    own = {} if os.name == "nt" else {"start_new_session": True}
    p = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, **own)
    got = bytearray()

    def read():
        while b := p.stdout.read1(256):
            got.extend(b)

    reader = threading.Thread(target=read, daemon=True)
    reader.start()
    end = time.time() + limit
    missing = None
    for wait_for, write in says:
        while wait_for not in got and time.time() < end and reader.is_alive():
            time.sleep(0.05)
        if wait_for not in got:
            missing = wait_for
            break
        p.stdin.write(write)
        p.stdin.flush()
    if os.name == "nt":
        subprocess.run(["taskkill", "/T", "/F", "/PID", str(p.pid)], capture_output=True)
    else:
        os.killpg(p.pid, signal.SIGKILL)
    p.wait()
    print(got.decode("utf-8", "replace").rstrip())
    expect(missing is None, f"the serial port never sent {missing}")


def check_board(grizzly, work):
    for chip in ("esp32s3", "atmega328p"):
        for _ in range(2):  # the second time there is nothing to do
            p = run([grizzly, "toolchain", chip], cwd=work)
            expect(p.returncode == 0, f"grizzly toolchain {chip} exited with {p.returncode}")
    driver = os.path.join(work, "uart-driver")
    shutil.copytree(os.path.join(ROOT, "tests", "etapa-8", "build", "b01_uart_driver"), driver, ignore=shutil.ignore_patterns("build"))
    p = run([grizzly, "build", driver], cwd=work)
    expect(p.returncode == 0 and "program memory: " in p.stdout, f"grizzly build exited with {p.returncode}")
    for name in ("uart-driver.elf", "uart-driver.bin"):
        expect(os.path.isfile(os.path.join(driver, "build", "esp32s3", name)), f"the build wrote no {name}")
    hello = "olá\n".encode()
    talk([grizzly, "run", driver], [(b"Grizzly pronto", hello), (hello.rstrip(), b"")])
    p = run([grizzly, "check", "--unsafe", driver], cwd=work)
    expect("3 unsafe expressions in 1 package" in p.stdout, "check --unsafe did not list the three lines of Chapter 30")
    blink = os.path.join(ROOT, "tests", "boards", "uno", "blink.grz")
    p = run([grizzly, "build", "--release", "--target", "atmega328p", blink, "-o", os.path.join(work, "blink.elf")], cwd=work)
    expect(p.returncode == 0, f"grizzly build for the Uno exited with {p.returncode}")
    expect(os.path.isfile(os.path.join(work, "blink.hex")), "the build wrote no blink.hex")


CHECKS = {"trap": check_trap, "fmt": check_fmt, "emit-c": check_emit_c, "package": check_package, "tools": check_tools, "board": check_board}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("check", choices=sorted(CHECKS))
    parser.add_argument("--grizzly", default=os.environ.get("GRIZZLY_BIN") or shutil.which("grizzly") or "grizzly")
    args = parser.parse_args(argv)
    if os.sep in args.grizzly or "/" in args.grizzly:
        args.grizzly = os.path.abspath(args.grizzly)
    with tempfile.TemporaryDirectory() as work:
        try:
            CHECKS[args.check](args.grizzly, work)
        except CheckFailed as e:
            print(f"FAIL: {e}")
            return 1
    print("ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
