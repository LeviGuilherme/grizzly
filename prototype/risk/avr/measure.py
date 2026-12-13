"""Size of a program on the Arduino Uno (ATmega328P): blink and serial echo in
plain C and in the form the Grizzly compiler would emit, with the small-target
choices of Chapter 30 added one at a time.

    python3 prototype/risk/avr/measure.py [--out FILE]

Needs avr-gcc, avr-libc and avr-size (Ubuntu: gcc-avr avr-libc binutils-avr).
"""
from __future__ import annotations

import argparse
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
FLAGS = ["-mmcu=atmega328p", "-DF_CPU=16000000UL", "-Os", "-std=c11", "-Wall", "-Werror"]
PROGRAM_MEMORY_BYTES = 32 * 1024
WORKING_MEMORY_BYTES = 2 * 1024
PROGRAMS = ["blink", "echo"]

# Each step adds one choice of Chapter 30 to the previous one.
STEPS = [
    ("as emitted today: trap text in RAM, 64-bit index checks", []),
    ("+ constants in program memory", ["-DGRZ_PROGMEM"]),
    ("+ traps keep only number and line", ["-DGRZ_PROGMEM", "-DGRZ_SMALL_TRAPS"]),
    ("+ 16-bit usize", ["-DGRZ_PROGMEM", "-DGRZ_SMALL_TRAPS", "-DGRZ_USIZE16"]),
]


def sections(elf: Path) -> dict[str, int]:
    out = subprocess.run(["avr-size", "-A", str(elf)], check=True, capture_output=True, text=True).stdout
    sizes = {}
    for line in out.splitlines():
        parts = line.split()
        if len(parts) >= 2 and parts[0].startswith(".") and parts[1].isdigit():
            sizes[parts[0]] = int(parts[1])
    return sizes


def memory(elf: Path) -> tuple[int, int]:
    """Program memory (.text + .data, whose initial values live in flash) and
    working memory (.data + .bss + .noinit)."""
    s = sections(elf)
    program = s.get(".text", 0) + s.get(".data", 0)
    working = s.get(".data", 0) + s.get(".bss", 0) + s.get(".noinit", 0)
    return program, working


def build(source: Path, defines: list[str], elf: Path) -> tuple[int, int]:
    subprocess.run(["avr-gcc", *FLAGS, *defines, "-o", str(elf), str(source)], check=True)
    return memory(elf)


def cell(value: int, limit: int) -> str:
    return f"{value} ({100 * value / limit:.1f}%)"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", type=Path, default=ROOT / "prototype" / "risk" / "results" / "avr.md")
    args = parser.parse_args()
    version = subprocess.run(["avr-gcc", "--version"], check=True, capture_output=True, text=True).stdout.splitlines()[0]
    rows = []
    with tempfile.TemporaryDirectory() as tmp:
        for name in PROGRAMS:
            c_program, c_working = build(HERE / "c" / f"{name}.c", [], Path(tmp) / f"{name}-c.elf")
            rows.append(f"| {name} | plain C | {cell(c_program, PROGRAM_MEMORY_BYTES)} | {cell(c_working, WORKING_MEMORY_BYTES)} | 1.00 |")
            for label, defines in STEPS:
                program, working = build(HERE / "grizzly-form" / f"{name}.c", defines, Path(tmp) / f"{name}.elf")
                rows.append(
                    f"| {name} | Grizzly, {label} | {cell(program, PROGRAM_MEMORY_BYTES)} "
                    f"| {cell(working, WORKING_MEMORY_BYTES)} | {program / c_program:.2f} |"
                )
    lines = [
        "# Size on the Arduino Uno",
        "",
        f"- Compiler: {version}, flags `{' '.join(FLAGS)}`",
        f"- Limits of the ATmega328P: {PROGRAM_MEMORY_BYTES} bytes of program memory, {WORKING_MEMORY_BYTES} bytes of working memory",
        "- Program memory is `.text` + `.data`; working memory is `.data` + `.bss` + `.noinit`, without the stack",
        "",
        "| Program | Version | Program memory, bytes (% of chip) | Working memory, bytes (% of chip) | Program memory ratio to C |",
        "| --- | --- | --- | --- | --- |",
        *rows,
        "",
    ]
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text("\n".join(lines))
    print("\n".join(lines))
    return 0


if __name__ == "__main__":
    sys.exit(main())
