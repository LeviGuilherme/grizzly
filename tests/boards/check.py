"""Builds and runs small C programs with the toolchains of the boards, in the
emulators: what the compiler of Grizzly stands on, tried on its own.

    python tests/boards/check.py --boards <folder> [--clang <clang>] [--qemu <qemu-system-xtensa>]

<folder> has esp32s3/ and atmega328p/, each one an archive of
installer/toolchain/boards/build.sh opened. --clang is the Clang for the
atmega328p when its folder has none.
"""

import argparse
import os
import pathlib
import shutil
import socket
import subprocess
import sys
import tempfile
import time

HERE = pathlib.Path(__file__).resolve().parent
EXE = ".exe" if os.name == "nt" else ""


def run(*cmd, cwd=None):
    r = subprocess.run([str(c) for c in cmd], cwd=cwd, capture_output=True, text=True)
    if r.returncode != 0:
        sys.exit(f"failed: {' '.join(map(str, cmd))}\n{r.stdout}{r.stderr}")
    return r.stdout


def talk(cmd, says, answers, limit=40):
    """Runs an emulator, writes each text once the one before it was read. The
    serial port is a connection: the console of the emulator on Windows loses
    what comes before the program reads it."""
    listener = socket.create_server(("127.0.0.1", 0))
    listener.settimeout(limit)
    serial = f"tcp:127.0.0.1:{listener.getsockname()[1]}"
    p = subprocess.Popen([str(c) for c in cmd] + ["-serial", serial], stdin=subprocess.DEVNULL)
    port, _ = listener.accept()
    got = bytearray()
    port.settimeout(0.05)
    ok = True
    for wait_for, write in answers:
        end = time.time() + limit
        while wait_for not in got and time.time() < end and p.poll() is None:
            try:
                got.extend(port.recv(256))
            except TimeoutError:
                pass
        if wait_for not in got:
            ok = False
            break
        port.sendall(write)
    p.kill()
    p.wait()
    port.close()
    listener.close()
    text = got.decode("utf-8", "replace")
    print(f"--- {says}: {'ok' if ok else 'FAILED'}\n{text.strip()}")
    return ok


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--boards", type=pathlib.Path, required=True)
    a.add_argument("--clang")
    a.add_argument("--qemu", default="qemu-system-xtensa")
    a.add_argument("--qemu-avr", default="qemu-system-avr")
    a = a.parse_args()
    boards = a.boards.resolve()
    out = pathlib.Path(tempfile.mkdtemp())
    ok = True

    esp = boards / "esp32s3"
    clang, lld = esp / "bin" / f"clang{EXE}", esp / "bin" / f"ld.lld{EXE}"
    probe = HERE / "probe"
    print(run(clang, "--version").splitlines()[0])
    run(clang, "--target=xtensa-esp-elf", "-mcpu=esp32s3", "-Os", "-std=c11", "-ffreestanding", "-c", probe / "esp32s3.c", "-o", out / "e.o")
    run(lld, "-T", probe / "esp32s3.ld", out / "e.o", esp / "lib" / "libbuiltins.a", "-o", out / "e.elf")
    run(sys.executable, probe / "image.py", out / "e.elf", out / "e.bin")
    qemu = shutil.which(a.qemu) or a.qemu
    rom = pathlib.Path(qemu).resolve().parent.parent / "share" / "qemu"
    ok &= talk(
        [qemu, "-L", rom, "-M", "esp32s3", "-nographic", "-drive", f"file={(out / 'e.bin').as_posix()},if=mtd,format=raw", "-monitor", "none"],
        "esp32s3 echo and trap",
        [(b"Grizzly ready", b"ola\n!"), (b"trap: bounds at main.grz:22", b"")],
    )

    avr = boards / "atmega328p"
    clang = avr / "bin" / f"clang{EXE}"
    if not clang.exists():
        clang = pathlib.Path(shutil.which(a.clang or "clang"))
    lld = clang.parent / f"ld.lld{EXE}"
    if not lld.exists():
        lld = shutil.which("ld.lld")
    print(run(clang, "--version").splitlines()[0])
    flags = ["--target=avr", "-mmcu=atmega328p", "-mdouble=64", "-Os", "-std=c11", "-ffreestanding", "-fno-builtin"]
    lib = avr / "lib" / "libbuiltins.a"
    run(clang, *flags, "-c", probe / "atmega328p.c", "-o", out / "a.o")
    run(clang, *flags, "-c", probe / "atmega328p.S", "-o", out / "as.o")
    run(lld, "-T", probe / "atmega328p.ld", "--gc-sections", "-e", "__vectors", out / "as.o", out / "a.o", lib, "-o", out / "a.elf")
    uno = [a.qemu_avr, "-M", "uno", "-nographic", "-monitor", "none", "-bios"]
    ok &= talk([*uno, out / "a.elf"], "atmega328p echo", [(b"", b"ola\n"), (b"ola\n", b"")])

    arith = HERE / "arith"
    (out / "data.h").write_text(run(sys.executable, arith / "numbers.py"))
    run(clang, *flags, "-I", out, "-c", arith / "arith.c", "-o", out / "n.o")
    run(clang, *flags, "-c", arith / "start.S", "-o", out / "ns.o")
    run(lld, "-T", arith / "arith.ld", "--gc-sections", "-e", "__vectors", out / "ns.o", out / "n.o", lib, "-o", out / "n.elf")
    data = (out / "data.h").read_text()
    want = " ".join(f"{int(x[:-2]):08x} " * 2 for x in data.split("X[]={")[1].split("}")[0].split(",")).replace("  ", " ").strip()
    ok &= talk([*uno, out / "n.elf"], "atmega328p arithmetic", [(want.encode(), b"")])
    sys.exit(0 if ok else 1)


main()
