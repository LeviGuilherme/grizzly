"""Checks that the highlighters know the same words as the language.

Usage: python docs/tools/check_highlighting.py

The words of the language come from docs/grammar/grizzly.lark (the names a
program cannot use) and from Appendix A (the basic types and the functions
that are part of the language). Both highlighters must list exactly those:
editors/grizzly.tmLanguage.json, for the editors,
editors/tree-sitter/queries/highlights.scm, for the editors that use
Tree-sitter, and docs/theme/grizzly-highlight.js, for the book.
"""
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
LARK = ROOT / "docs" / "grammar" / "grizzly.lark"
APPENDIX = ROOT / "docs" / "src" / "ap-a-palavras.md"
TEXTMATE = ROOT / "editors" / "grizzly.tmLanguage.json"
HLJS = ROOT / "docs" / "theme" / "grizzly-highlight.js"
TREE_SITTER = ROOT / "editors" / "tree-sitter" / "queries" / "highlights.scm"


def language_words():
    """Keywords from the grammar; basic types and functions from Appendix A."""
    lark = LARK.read_text(encoding="utf-8")
    match = re.search(r"^NAME: /\(\?!\(([^)]*)\)", lark, re.M)
    keywords = set(match.group(1).split("|")) - {"_"}
    appendix = APPENDIX.read_text(encoding="utf-8")

    def first_column(section):
        # The heading may end with a fixed id, as in `## Tipos básicos {#tipos}`.
        heading = re.search(rf"^## {re.escape(section)}(?: \{{#[\w-]+\}})?$", appendix, re.M)
        if heading is None:
            sys.exit(f'error: {APPENDIX.name} has no section "{section}"')
        part = appendix[heading.end():].split("\n## ", 1)[0]
        words = set()
        for row in re.findall(r"^\| ([^|]+) \|", part, re.M):
            words.update(re.findall(r"`([a-z_][a-z0-9_]*)", row))
        return words

    types = first_column("Tipos básicos") | {"void"}
    functions = first_column("Funções que fazem parte da linguagem")
    return keywords - {"void"}, types, functions


def alternatives(pattern):
    words = set()
    for group in re.findall(r"\\b\(\?:([^)]*)\)\\b", pattern):
        words.update(group.split("|"))
    return words


def textmate_words():
    repository = json.loads(TEXTMATE.read_text(encoding="utf-8"))["repository"]

    def collect(rule, name_prefix=""):
        found = set()
        for item in repository[rule]["patterns"]:
            if item.get("name", "").startswith(name_prefix) and "match" in item:
                found |= alternatives(item["match"])
        return found

    return (collect("keywords"), collect("types", "storage.type.built-in.primitive"),
            collect("functions", "support.function.builtin"))


def hljs_words():
    text = HLJS.read_text(encoding="utf-8")
    block = re.search(r"var KEYWORDS = \{(.*?)\};", text, re.S).group(1)
    lists = {}
    for key, value in re.findall(r"(\w+):\s*((?:\"[^\"]*\"\s*\+?\s*)+)", block):
        lists[key] = set(" ".join(re.findall(r"\"([^\"]*)\"", value)).split())
    keywords = lists.get("keyword", set()) | lists.get("control", set()) | lists.get("literal", set())
    return keywords, lists.get("type", set()), lists.get("built_in", set())


def tree_sitter_words():
    """Keywords are the words the query names as tokens; `pub`, `true` and
    `false` are nodes of their own (visibility, boolean). Basic types and
    built-in functions are the lists of their #any-of? predicates."""
    text = TREE_SITTER.read_text(encoding="utf-8")
    lists = {}
    for capture, words in re.findall(r"(?<!not-)#any-of\? @([\w.]+)((?:\s+\"[^\"]*\")+)\)", text):
        lists[capture] = set(re.findall(r"\"([^\"]*)\"", words))
    tokens = re.sub(r"#(?:not-)?any-of\?[^)]*\)", "", text)
    words = set(re.findall(r"\"([A-Za-z_]+)\"", tokens))
    keywords = (words - {"void"}) | {"pub", "true", "false"}
    types = lists.get("type.builtin", set()) | (words & {"void"})
    return keywords, types, lists.get("function.builtin", set())


def compare(what, where, expected, actual):
    problems = []
    if expected - actual:
        problems.append(f"{where}: {what} missing: {' '.join(sorted(expected - actual))}")
    if actual - expected:
        problems.append(f"{where}: {what} not in the language: {' '.join(sorted(actual - expected))}")
    return problems


def main():
    expected = language_words()
    problems = []
    for where, found in (("editors/grizzly.tmLanguage.json", textmate_words()),
                         ("editors/tree-sitter/queries/highlights.scm", tree_sitter_words()),
                         ("docs/theme/grizzly-highlight.js", hljs_words())):
        for what, want, have in zip(("keywords", "basic types", "built-in functions"), expected, found):
            problems += compare(what, where, want, have)
    for problem in problems:
        print(problem)
    if not problems:
        keywords, types, functions = expected
        print(f"highlighters match the language: {len(keywords)} keywords, "
              f"{len(types)} basic types, {len(functions)} built-in functions")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
