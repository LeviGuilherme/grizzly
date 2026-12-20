"""Writes the explanations of `grizzly help <code>` (FEAT-084, research.md R2
of specs/020-diagnostics-and-tools) from the book and the suite.

    python docs/tools/explain.py [--check]

Each code of Appendix C (docs/src/ap-c-erros.md) that has examples in
tests/explain/<code>/ gets src/explain/<code>.txt: the row of the appendix,
in English from docs/po/en.po, its chapter, the failing example and the same
program fixed. src/explain.rs lists them. --check writes nothing and exits
with 1 when a file is not what this script would write.
"""

import argparse
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
APPENDIX = os.path.join(ROOT, "docs", "src", "ap-c-erros.md")
CATALOG = os.path.join(ROOT, "docs", "po", "en.po")
EXAMPLES = os.path.join(ROOT, "tests", "explain")
OUT = os.path.join(ROOT, "src", "explain")
TABLE = os.path.join(ROOT, "src", "explain.rs")

ROW = re.compile(r"^\| `([EW]\d{4})` \| (.+?) \| (.+?) \|$")


def catalog():
    """msgid -> msgstr of the English catalog, for single-line entries."""
    out = {}
    msgid = msgstr = None
    target = None
    with open(CATALOG, encoding="utf-8") as f:
        for raw in f:
            line = raw.rstrip("\n")
            if line.startswith("msgid "):
                if msgid is not None and msgstr:
                    out[msgid] = msgstr
                msgid, msgstr, target = unquote(line[6:]), "", "id"
            elif line.startswith("msgstr "):
                msgstr, target = unquote(line[7:]), "str"
            elif line.startswith('"') and target == "id":
                msgid += unquote(line)
            elif line.startswith('"') and target == "str":
                msgstr += unquote(line)
    if msgid is not None and msgstr:
        out[msgid] = msgstr
    return out


def unquote(s):
    s = s.strip()[1:-1]
    return re.sub(r'\\(.)', lambda m: {"n": "\n", "t": "\t"}.get(m.group(1), m.group(1)), s)


def chapters(text, en):
    """`14 e 34` as `Chapters 14 and 34`."""
    nums = re.findall(r"\d+", text)
    if len(nums) == 1:
        return f"Chapter {nums[0]}"
    return "Chapters " + ", ".join(nums[:-1]) + " and " + nums[-1]


def files(folder):
    out = []
    for dirpath, _, names in os.walk(folder):
        for n in names:
            p = os.path.join(dirpath, n)
            out.append((os.path.relpath(p, folder).replace(os.sep, "/"), p))
    def order(name):
        base = name.rsplit("/", 1)[-1]
        return ({"grizzly.toml": 0, "grizzly.lock": 1, "main.grz": 2}.get(base, 3), name)
    out.sort(key=lambda x: order(x[0]))
    return out


def show(folder):
    parts = files(folder)
    lines = []
    for name, path in parts:
        with open(path, encoding="utf-8") as f:
            text = f.read().rstrip("\n")
        if len(parts) > 1:
            lines.append(f"  {name}:")
            lines.append("")
        lines.extend(("    " + l).rstrip() for l in text.split("\n"))
        lines.append("")
    return "\n".join(lines)


def explanation(code, what, chapter, en):
    folder = os.path.join(EXAMPLES, code)
    text = f"{code}: {what}\n\n"
    text += f"The Grizzly Language, {chapter}, and Appendix C.\n\n"
    kind = "warning" if code.startswith("W") else "error"
    text += f"An example of the {kind}:\n\n" + show(os.path.join(folder, "fail")) + "\n"
    text += "The same program, fixed:\n\n" + show(os.path.join(folder, "pass"))
    return text.rstrip("\n") + "\n"


def wanted():
    en = catalog()
    out = {}
    with open(APPENDIX, encoding="utf-8") as f:
        for line in f:
            m = ROW.match(line.strip())
            if not m or not os.path.isdir(os.path.join(EXAMPLES, m.group(1))):
                continue
            code, pt, chap = m.groups()
            what = en.get(pt, pt)
            out[code] = explanation(code, what, chapters(chap, en), en)
    table = "//! Written by docs/tools/explain.py from Appendix C and tests/explain.\n"
    table += "//! Do not edit: run the script.\n\n"
    table += "/// The explanation of each error code, for `grizzly help <code>`.\n"
    table += "pub const EXPLANATIONS: &[(&str, &str)] = &[\n"
    for code in sorted(out):
        table += f'    ("{code}", include_str!("explain/{code}.txt")),\n'
    table += "];\n\n"
    table += "/// The explanation of `code`, if it has one.\n"
    table += "pub fn explain(code: &str) -> Option<&'static str> {\n"
    table += "    EXPLANATIONS\n        .iter()\n        .find(|(c, _)| *c == code)\n        .map(|(_, t)| *t)\n}\n"
    files_out = {os.path.join(OUT, f"{c}.txt"): t for c, t in out.items()}
    files_out[TABLE] = table
    return files_out


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args(argv)
    files_out = wanted()
    stale = []
    for path, text in files_out.items():
        old = None
        if os.path.exists(path):
            with open(path, encoding="utf-8") as f:
                old = f.read()
        if old != text:
            stale.append(os.path.relpath(path, ROOT))
            if not args.check:
                os.makedirs(os.path.dirname(path), exist_ok=True)
                with open(path, "w", encoding="utf-8", newline="\n") as f:
                    f.write(text)
    extra = [n for n in os.listdir(OUT) if os.path.join(OUT, n) not in files_out] if os.path.isdir(OUT) else []
    for n in extra:
        stale.append(os.path.join("src", "explain", n))
        if not args.check:
            os.remove(os.path.join(OUT, n))
    if args.check and stale:
        print("out of date, run python docs/tools/explain.py: " + ", ".join(stale))
        return 1
    if not args.check:
        print(f"{len(files_out) - 1} explanations, {len(stale)} file(s) written")
    return 0


if __name__ == "__main__":
    sys.exit(main())
