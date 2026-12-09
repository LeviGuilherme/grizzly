"""Parses every Grizzly code block of the book with docs/grammar/grizzly.lark.

Usage: python docs/tools/check_grammar.py [-v]
Needs the `lark` package. Reports blocks that do not parse and blocks that
parse in more than one way.
"""
import pathlib
import re
import sys

from lark import Lark
from lark.exceptions import LarkError

ROOT = pathlib.Path(__file__).resolve().parents[1]
GRAMMAR = (ROOT / "grammar" / "grizzly.lark").read_text(encoding="utf-8")


C_MARKS = ("#include", "#line", "typedef", "uint", "int32_t", "volatile", "static ", "->")


def blocks():
    """Yields (page, line, code, may_fail) for each Grizzly block of the book."""
    for page in sorted((ROOT / "src").glob("*.md")):
        text = page.read_text(encoding="utf-8")
        for match in re.finditer(r"```c\n(.*?)```", text, re.S):
            code = match.group(1)
            if any(mark in code for mark in C_MARKS):
                continue  # generated C, shown for comparison
            line = text.count("\n", 0, match.start()) + 2
            may_fail = "**Não compila**" in text[max(0, match.start() - 60):match.start()]
            # The book shows pieces: `...` stands for omitted code, and a
            # piece may stop before its closing braces.
            code = code.replace("...", "")
            code += "\n}" * max(0, code.count("{") - code.count("}"))
            yield page.name, line, code, may_fail


def appendix_matches():
    """The grammar printed in Appendix E must be the one in the grammar file."""
    shown = GRAMMAR.split("// ---- only for the checker")[0].rstrip()
    shown = shown.split("\n", 3)[3].lstrip("\n")
    page = (ROOT / "src" / "ap-e-gramatica.md").read_text(encoding="utf-8")
    return shown in page.replace("\r\n", "\n")


def main():
    verbose = "-v" in sys.argv
    if not appendix_matches():
        print("Appendix E does not show the grammar of docs/grammar/grizzly.lark")
        return 1
    parser = Lark(GRAMMAR, parser="earley", start="fragment", ambiguity="explicit",
                  propagate_positions=True)
    total = failed = ambiguous = 0
    for page, line, code, may_fail in blocks():
        total += 1
        lines = code.split("\n")
        try:
            tree = parser.parse(code)
        except LarkError as error:
            if may_fail:
                continue
            failed += 1
            at = getattr(error, "line", 0) or 0
            where = lines[at - 1].strip() if 0 < at <= len(lines) else "end of block"
            print(f"FAIL {page}:{line + max(at, 1) - 1}: {where[:100]}")
            if verbose:
                print(code)
            continue
        nodes = [n for n in tree.iter_subtrees() if n.data == "_ambig"]
        if nodes:
            ambiguous += 1
            spans = []
            for n in nodes:
                for child in n.children:
                    meta = getattr(child, "meta", None)
                    if meta is not None and not meta.empty:
                        spans.append((meta.end_pos - meta.start_pos, meta, n))
                        break
            if spans:
                _, meta, node = min(spans, key=lambda item: item[0])
                text = code[meta.start_pos:meta.end_pos].splitlines()[0]
                kinds = " / ".join(sorted({str(getattr(c, "data", c)) for c in node.children}))
                print(f"AMBIGUOUS {page}:{line + meta.line - 1}: {text[:70]}  [{kinds}]")
            else:
                print(f"AMBIGUOUS {page}:{line}")
    print(f"{total} blocks, {failed} do not parse, {ambiguous} parse in more than one way")
    return 1 if failed or ambiguous else 0


if __name__ == "__main__":
    sys.exit(main())
