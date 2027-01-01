"""Counts the instructions that a program for the ESP32-S3 runs between two
calls of a function, in the emulator.

    python3 tests/boards/count.py <program.elf> <program.bin> <qemu> <function> <in a round> <rounds>

The time of the emulator says nothing of the one of a board: it does not know
how long an instruction takes, or a read of the flash. What it does know is
which instructions run, and it lists them one by one. Each line of the answer
is a round of <in a round> calls: the instructions from each call to the next
one. The program of `digits` calls `mark` three times for each thing that it
measures: before Grizzly, between it and C, and after C.
"""

import os
import struct
import subprocess
import sys
import tempfile
import threading


def symbols(path):
    """The functions of an ELF file of 32 bits: name -> (address, size)."""
    data = open(path, "rb").read()
    offset, size, count = struct.unpack_from("<I", data, 32)[0], *struct.unpack_from("<HH", data, 46)
    sections = [struct.unpack_from("<10I", data, offset + i * size) for i in range(count)]
    out = {}
    for s in sections:
        if s[1] != 2:
            continue
        names = sections[s[6]][4]
        for at in range(s[4], s[4] + s[5], 16):
            name, value, long, kind = struct.unpack_from("<IIIB", data, at)
            if kind & 15 == 2:
                end = data.index(b"\0", names + name)
                out[data[names + name : end].decode()] = (value, long)
    return out


def main():
    elf, image, qemu, name, each, rounds = sys.argv[1:]
    each, rounds = int(each), int(rounds)
    table = symbols(elf)
    if name not in table:
        sys.exit(f"the program has no function `{name}`")
    start, size = table[name]
    found = []
    with tempfile.TemporaryDirectory() as folder:
        flash, pipe = os.path.join(folder, "flash"), os.path.join(folder, "log")
        data = open(image, "rb").read()
        with open(flash, "wb") as f:
            f.write(data + b"\xff" * ((4 << 20) - len(data)))
        os.mkfifo(pipe)
        child = subprocess.Popen(
            [qemu, "-nographic", "-monitor", "none", "-serial", "null", "-M", "esp32s3"]
            + ["-drive", f"file={flash},if=mtd,format=raw"]
            + ["-accel", "tcg,thread=single,one-insn-per-tb=on"]
            + ["-d", "exec,nochain", "-D", pipe],
            stdin=subprocess.DEVNULL,
        )
        watch = threading.Timer(300, child.kill)
        watch.start()
        ran = 0
        with open(pipe) as log:
            for line in log:
                # The other processor of the chip has nothing to do.
                if not line.startswith("Trace 0:"):
                    continue
                at = int(line.split("[", 1)[1].split("/")[1], 16)
                if at == start:
                    found.append(ran)
                    if len(found) > each * rounds:
                        break
                # The marks are not a part of what is measured.
                ran += not start <= at < start + size
        watch.cancel()
        child.kill()
        child.wait()
    parts = [b - a for a, b in zip(found, found[1:])]
    for at in range(0, len(parts) - each + 1, each):
        print(*parts[at : at + each])


main()
