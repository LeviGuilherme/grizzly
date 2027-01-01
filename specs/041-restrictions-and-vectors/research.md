# Research: Restrictions and vectors

Run on 2026-12-31 on Linux x86_64 (Intel Xeon at 2.30 GHz, 4 processors, shared), the best of 7 but where it is said. Clang is the pinned 23.1.5.

**R1. What a vector is in C.** The same loops with a struct that holds an array, worked by loops of `N` turns, and with the vector types of the compiler. 20,000 times over 4,096 numbers, in seconds:

| Calculation | Clang | Clang, `x86-64-v3` | GCC | GCC, `x86-64-v3` |
| --- | --- | --- | --- | --- |
| Product of `f32`, plain loop | 0.0435 | 0.0846 | 0.0425 | 0.0427 |
| The same, struct of 8 | 0.0097 | 0.0051 | 0.0090 | 0.0051 |
| The same, vector types | 0.0097 | 0.0095 | 0.0240 | 0.0051 |
| Sum of `i32`, no check | 0.0055 | 0.0041 | 0.0366 | 0.0036 |
| The same, `__builtin_add_overflow` in each lane | 0.0212 | 0.0083 | 0.0963 | 0.1389 |
| The same, the signs joined and one check | 0.0095 | 0.0123 | 0.0346 | 0.0401 |
| Product of `i8`, plain loop | 0.0146 | 0.0039 | 0.0220 | 0.0219 |
| The same, blocks of 16 with one check | 0.0111 | 0.0058 | 0.0114 | 0.0114 |

The struct needs nothing that C11 does not have, and serves the two chips. So `Vector` is a type of the library, written in Grizzly, and the checked operations join the lanes in one check. The machine is shared, and differences under some 20% say nothing.

The same type written in Grizzly today, with `a = a + b` in the place of `a += b` and a function in the place of `Vector<f32, 8>.load`, took 0.031 s for 100,000 times, no slower than the struct in C (0.0097 s for 20,000). The product of `i8` with a check at each turn took 0.220 s, about 3 times the plain loop of C (0.0146 s for 20,000).

**R2. The processor.** A program for any x86_64 uses instructions of 2003. With `x86-64-v3`, of 2013, the product of `f32` takes half the time, and the one of `i8` about a quarter. Rust has `-C target-cpu`, and C has `-march`. That is the reason for `--cpu`.

**R3. The same digits.** With `-std=c11`, Clang gives one instruction (`vfmadd`, `fmadd`, `madd.s`) to `a * b + c` for `x86-64-v3`, arm64 and the ESP32-S3, and GCC with `-std=c11` does not. A Mac and a Linux of x86_64 may then differ in the last digit today. `-ffp-contract=off` ends it. What it costs on arm64 was not measured yet, and SC-007 asks for it.

**R4. The ESP32-S3.** The Clang of Espressif (22.1.4) accepts the vector instructions in assembly, and does not choose them by itself: a sum of 16 bytes is written lane by lane. The emulator of Espressif (9.2.2) runs them. The product of 1,024 `i8` with `ee.vmulas.s8.accx`, called from a Grizzly program by `import c`, gave 2,990,614, as the plain loop did. By the code, the loop in C has 10 instructions for each number, and the one with vectors 6 for each 16. The counter of cycles of the emulator is not the one of the chip, so the report counts instructions and gives no time.

The start of the chip turns on only the unit of `f32`, so it has to turn on the one of vectors. Tasks change only at a wait, but an interrupt may stop a `dot`: inside a handler, the function keeps and gives back the registers that it uses.

**R5. The network.** One layer of 24 between 64 inputs and 10 answers, trained on 1,400 of the 1,797 digits, is right in 91.2% of the other 397 with `f32`, and in the same 91.2% with weights of 8 bits. It has 1,912 bytes. With 16 it is 90.9% and 1,288 bytes, and with 32, 90.9% and 2,536 bytes.

**R6. `check --traps` today.** It reads the places from the C that the program becomes, so the list is the truth about it. It names a place of a function where the function is written, and does not say who calls it. Rules 7 and 9 need the calls, which `depth` already knows. In `dot` of Chapter 30, `i + 8` and `i += 8` stay on the list, though neither can fail: `i` never passes the length of a slice, and no slice has more bytes than half of the addresses. `bounds` learns that for SC-006.

**R7. `text_parts`.** The measures are in IMP-104 and in the note of the speed work: cuts made over the bytes by the library (12.8% fewer instructions, 4% less time on a hosted AMD), and a shorter path in `trim_end` (about 4%).
