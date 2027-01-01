"""Trains the network of tests/boards/digits and writes its files.

    python3 tests/boards/digits/train.py

It needs scikit-learn, which brings the 1,797 images of 8 by 8 of the UCI set
(NOTICE). The first 1,400 train one layer of 24 between the 64 points and the
10 answers, and the other 397 are kept in src/images.grz. The weights become
integers of 8 bits: src/model.grz and c/model.h, with the same numbers.
"""

import os

import numpy as np
from sklearn.datasets import load_digits
from sklearn.neural_network import MLPClassifier

HERE = os.path.dirname(os.path.abspath(__file__))
TRAINED, HIDDEN, SHIFT = 1400, 24, 20


def rows(values, of="{}"):
    text = ", ".join(str(int(v)) for v in values)
    return "{ " + text + " }"


def grizzly(name, kind, field, table):
    text = ",\n".join("        " + rows(r) for r in table)
    return f"pub const {kind} {name} = {{\n    .{field} = {{\n{text},\n    }},\n}};\n"


def c_table(name, table):
    text = ",\n".join("    " + rows(r) for r in table)
    return f"static const int8_t {name}[{len(table)}][{len(table[0])}] = {{\n{text},\n}};\n"


def main():
    x, y = load_digits(return_X_y=True)
    net = MLPClassifier((HIDDEN,), max_iter=600, random_state=1, alpha=1e-3)
    net.fit(x[:TRAINED] / 16, y[:TRAINED])
    first, second = (w.T for w in net.coefs_)
    k1, k2 = (127 / abs(w).max() for w in (first, second))
    q1 = np.round(first * k1).astype(int)
    b1 = np.round(net.intercepts_[0] * k1 * 16).astype(int)
    sums = x[:TRAINED].astype(int) @ q1.T + b1
    multiplier = int(127 / sums.max() * (1 << SHIFT))
    q2 = np.round(second * k2).astype(int)
    b2 = np.round(net.intercepts_[1] * k2 * k1 * 16 * multiplier / (1 << SHIFT)).astype(int)

    def answers(images):
        hidden = (images.astype(int) @ q1.T + b1) * multiplier + (1 << SHIFT - 1) >> SHIFT
        return (np.clip(hidden, 0, 127) @ q2.T + b2).argmax(1)

    left, want = x[TRAINED:], y[TRAINED:]
    print("right with f64:", (net.predict(left / 16) == want).sum(), "of", len(want))
    print("right with i8: ", (answers(left) == want).sum(), "of", len(want))
    # Rows of 32 fill two registers of the chip.
    wide = np.pad(q2, ((0, 0), (0, 32 - HIDDEN)))
    out = "//! Written by train.py.\n\n"
    out += "/// The weights of a layer, at an address that the instructions of the chip like.\n"
    out += f"@align(16)\npub struct First {{\n    pub i8[64][{HIDDEN}] rows;\n}}\n\n"
    out += "/// The rows end in zeros, to have 32.\n"
    out += "@align(16)\npub struct Second {\n    pub i8[32][10] rows;\n}\n\n"
    out += f"pub const i32 MULTIPLIER = {multiplier};\npub const u32 SHIFT = {SHIFT};\n"
    out += f"pub const i32[{HIDDEN}] FIRST_MORE = {rows(b1)};\n"
    out += f"pub const i32[10] SECOND_MORE = {rows(b2)};\n\n"
    out += grizzly("FIRST", "First", "rows", q1) + "\n" + grizzly("SECOND", "Second", "rows", wide)
    with open(os.path.join(HERE, "src", "model.grz"), "w") as f:
        f.write(out)
    head = "/* Written by train.py. */\n#include <stdint.h>\n"
    head += f"#define MULTIPLIER {multiplier}\n#define SHIFT {SHIFT}\n"
    head += f"static const int32_t FIRST_MORE[{HIDDEN}] = {rows(b1)};\n"
    head += f"static const int32_t SECOND_MORE[10] = {rows(b2)};\n"
    with open(os.path.join(HERE, "c", "model.h"), "w") as f:
        f.write(head + c_table("FIRST", q1) + c_table("SECOND", q2))
    # One letter for each point, from `a` to `q`, and the answer at the end.
    lines = ["".join(chr(97 + int(p)) for p in i) + str(w) for i, w in zip(left, want)]
    with open(os.path.join(HERE, "src", "images.grz"), "w") as f:
        f.write("//! Written by train.py, from the digits of UCI (NOTICE): the 64 points of an\n")
        f.write("//! image, from `a` to `q`, and the number that a person wrote.\n\n")
        f.write(f"pub const str[{len(lines)}] IMAGES = {{\n")
        f.write("".join(f'    "{line}",\n' for line in lines) + "};\n")


main()
