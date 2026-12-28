"""The specification of the language: checks docs/spec/ and builds its site.

Usage: python docs/tools/spec.py check | ids | build [--ref BRANCH]

A rule of the specification is written as

    r[task.group.join]
    A group shall reach `join` on every path (`E0503`).
    @ 26: etapa-7/fail/f01 etapa-7/pass/p02

The first line gives its identifier and the last one the chapters of the book
it comes from (numbers, or the letter of an appendix) and the cases of the
suite that prove it, by the beginning of their names. A rule that no program
can show ends with `@ 26: none, <reason>`.

`{{grammar select_stmt select_case}}`, on a line of its own, shows rules of
docs/grammar/grizzly.lark.

`check` holds the document to the rules of specs/036-language-specification;
`ids` writes the new identifiers in docs/spec/ids.txt; `build` writes the site
in docs/site/spec/.
"""
from __future__ import annotations

import argparse
import html
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
REPOSITORY = "https://github.com/LeviGuilherme/grizzly"

MARK = re.compile(r"^r\[(.*)\]\s*$")
ID = re.compile(r"[a-z][a-z0-9-]*(\.[a-z0-9][a-z0-9-]*)+")
PROOF = re.compile(r"^@ *([0-9A-Z, ]+): *(.+?)\s*$")
GRAMMAR = re.compile(r"^\{\{grammar ([a-z_ ]+)\}\}\s*$", re.M)
CODE = re.compile(r"`(E\d{4})`")
TRAP = re.compile(r"\btraps? (?:with )?`([a-z0-9]+)`|`([a-z0-9]+)` traps?\b")
CASE = re.compile(r"[a-z0-9-]+/[a-z]+/[a-z]\d+")
UNSPECIFIED = "is not specified"


@dataclass
class Rule:
    id: str
    page: str
    line: int
    text: str
    chapters: list[str] = field(default_factory=list)
    cases: list[str] = field(default_factory=list)
    reason: str = ""


@dataclass
class Page:
    name: str
    text: str
    rules: list[Rule]


class Spec:
    """docs/spec/ and what it is checked against, all below `root`."""

    def __init__(self, root: Path = ROOT):
        self.root = root
        self.dir = root / "docs" / "spec"
        self.problems: list[str] = []
        self.pages = [self.read(p) for p in sorted((self.dir / "src").glob("*.md")) if p.name != "SUMMARY.md"]
        self.rules = [r for p in self.pages for r in p.rules]
        self.pending = tomllib.loads((self.dir / "pending.toml").read_text(encoding="utf-8"))
        self.other = tomllib.loads((self.dir / "cases.toml").read_text(encoding="utf-8"))
        errors = (root / "docs" / "src" / "ap-c-erros.md").read_text(encoding="utf-8")
        self.errors = set(re.findall(r"^\| `(E\d{4})` \|", errors, re.M))
        self.traps = set(re.findall(r"^\| `([a-z0-9]+)` \|", errors, re.M))
        lark = (root / "docs" / "grammar" / "grizzly.lark").read_text(encoding="utf-8")
        self.grammar = productions(lark.split("// ---- only for the checker")[0])
        self.suite = {p.relative_to(root / "tests").as_posix().removesuffix(".grz"): p
                      for p in sorted((root / "tests").glob("*/*/*"))}

    def say(self, where: Rule | str, what: str) -> None:
        at = f"{where.page}:{where.line}: {where.id}" if isinstance(where, Rule) else where
        self.problems.append(f"{at}: {what}")

    def read(self, path: Path) -> Page:
        """The rules of a page: each goes from its mark to its proof."""
        text = path.read_text(encoding="utf-8")
        rules: list[Rule] = []
        open_rule: Rule | None = None
        body: list[str] = []
        for number, line in enumerate(text.splitlines(), 1):
            if mark := MARK.match(line):
                if open_rule:
                    self.say(open_rule, "has no line of proof (`@ chapter: cases`)")
                open_rule, body = Rule(mark[1], path.name, number, ""), []
                rules.append(open_rule)
            elif open_rule and line.startswith("@"):
                open_rule.text = "\n".join(body).strip()
                self.proof(open_rule, line)
                open_rule = None
            elif open_rule:
                body.append(line)
            elif line.startswith("@"):
                self.say(f"{path.name}:{number}", "a line of proof outside a rule")
        if open_rule:
            self.say(open_rule, "has no line of proof (`@ chapter: cases`)")
        return Page(path.name, text, rules)

    def proof(self, rule: Rule, line: str) -> None:
        found = PROOF.match(line)
        if not found:
            self.say(rule, f"the line of proof is not `@ chapter: cases`: {line}")
            return
        rule.chapters = [c.strip() for c in found[1].split(",") if c.strip()]
        if found[2].startswith("none"):
            rule.reason = found[2].removeprefix("none").strip(" ,")
            if not rule.reason:
                self.say(rule, "has no case and does not say why")
        else:
            rule.cases = found[2].split()

    def case(self, name: str) -> str | None:
        """The whole name of a case, from the beginning of it."""
        found = [c for c in self.suite if c == name or c.startswith(name + "_")]
        return found[0] if len(found) == 1 else None

    def page_of_chapter(self, chapter: str) -> Path | None:
        name = f"ch{int(chapter):02}-*.md" if chapter.isdigit() else f"ap-{chapter.lower()}-*.md"
        return next((self.root / "docs" / "src").glob(name), None)

    def check(self) -> list[str]:
        self.check_ids()
        for rule in self.rules:
            self.check_rule(rule)
        self.check_coverage()
        self.check_cases()
        self.check_summary()
        return self.problems

    def check_ids(self) -> None:
        kept = (self.dir / "ids.txt").read_text(encoding="utf-8").split()
        retired = set(self.pending.get("retired", []))
        seen: set[str] = set()
        for rule in self.rules:
            if not ID.fullmatch(rule.id):
                self.say(rule, "an identifier is lower-case words separated by dots")
            if rule.id in seen:
                self.say(rule, "the identifier is already of another rule")
            if rule.id in retired:
                self.say(rule, "the identifier was retired, and is never given again")
            if rule.id not in kept:
                self.say(rule, "is not in ids.txt: run `spec.py ids`")
            seen.add(rule.id)
        for gone in sorted(set(kept) - seen - retired):
            self.say("ids.txt", f"{gone} has no rule any more: put it in `retired`, in pending.toml")

    def check_rule(self, rule: Rule) -> None:
        if not rule.text:
            self.say(rule, "says nothing")
        for chapter in rule.chapters:
            if not self.page_of_chapter(chapter):
                self.say(rule, f"the book has no chapter {chapter}")
        for case in rule.cases:
            if not CASE.fullmatch(case) or not self.case(case):
                self.say(rule, f"the suite has no case {case}")
        for code in CODE.findall(rule.text):
            if code not in self.errors:
                self.say(rule, f"Appendix C has no error {code}")
        for trap in traps_in(rule.text):
            if trap not in self.traps:
                self.say(rule, f"Appendix C has no trap `{trap}`")

    def check_coverage(self) -> None:
        """Each item is written, or in the list of what is missing."""
        said = "\n".join(r.text for r in self.rules)
        shown = {name for p in self.pages for m in GRAMMAR.finditer(p.text) for name in m[1].split()}
        for name in sorted(shown - set(self.grammar)):
            self.say("grammar", f"there is no rule {name}")
        for kind, every, written in (
            ("errors", self.errors, set(CODE.findall(said))),
            ("traps", self.traps, traps_in(said)),
            ("grammar", set(self.grammar), shown),
        ):
            missing = set(self.pending[kind]["missing"])
            partial = set(self.pending[kind].get("partial", []))
            for name in sorted((missing | partial) - every):
                self.say("pending.toml", f"{kind}: there is no {name}")
            for name in sorted(every - written - missing):
                self.say(kind, f"{name} is in no rule: write its rule, or list it in pending.toml")
            for name in sorted(every & written & missing):
                self.say(kind, f"{name} is in a rule: take it out of `missing`, in pending.toml")

    def check_cases(self) -> None:
        """A stage that is written has every case in a rule or in the list."""
        named = {self.case(c) for r in self.rules for c in r.cases}
        other = {self.case(c): c for c in self.other["other"]}
        for name in self.other["other"]:
            if not self.case(name):
                self.say("cases.toml", f"the suite has no case {name}")
        for case in self.suite:
            if case.split("/")[0] not in self.other["stages"]:
                continue
            if case in named and case in other:
                self.say("cases.toml", f"{other[case]} is named by a rule: take it out")
            if case not in named and case not in other:
                self.say(case, "no rule names this case: name it, or list it in cases.toml with the reason")

    def check_summary(self) -> None:
        listed = set(re.findall(r"\]\((?:\./)?([\w-]+\.md)\)", (self.dir / "src" / "SUMMARY.md").read_text("utf-8")))
        there = {p.name for p in self.pages} | set(GENERATED)
        for name in sorted(there - listed):
            self.say("SUMMARY.md", f"{name} is not listed")
        for name in sorted(listed - there):
            self.say("SUMMARY.md", f"there is no {name}")

    # The pages mdBook builds.

    def render(self, page: Page, ref: str) -> str:
        out: list[str] = []
        rules = iter(page.rules)
        rule: Rule | None = None
        for line in page.text.splitlines():
            if MARK.match(line):
                rule = next(rules)
                out += [f'<div class="rule"><a class="rule-id" id="{rule.id}" href="#{rule.id}">{rule.id}</a></div>', ""]
            elif rule and line.startswith("@"):
                out += ["", f'<p class="rule-proof">{self.proof_line(rule, ref)}</p>', ""]
                rule = None
            else:
                out.append(line)
        return GRAMMAR.sub(lambda m: self.shown(m[1].split()), "\n".join(out)) + "\n"

    def shown(self, names: list[str]) -> str:
        return "```text\n" + "\n".join(self.grammar[n] for n in names) + "\n```"

    def proof_line(self, rule: Rule, ref: str) -> str:
        parts = []
        for chapter in rule.chapters:
            page = self.page_of_chapter(chapter)
            what = "Chapter" if chapter.isdigit() else "Appendix"
            parts.append(f'<a href="../en/{page.stem}.html">{what} {chapter}</a>')
        if rule.reason:
            parts.append(f"no case: {html.escape(rule.reason)}")
        for case in rule.cases:
            whole = self.case(case)
            path = self.suite[whole].relative_to(self.root).as_posix()
            kind = "tree" if self.suite[whole].is_dir() else "blob"
            title = html.escape(whole.split("/")[-1].split("_", 1)[-1].replace("_", " "))
            parts.append(f'<a href="{REPOSITORY}/{kind}/{ref}/{path}" title="{title}">{case}</a>')
        return " · ".join(parts)

    def missing_page(self) -> str:
        out = ["# Not written yet", "",
               "The specification is written stage by stage. The items below have no paragraph yet, and "
               "[the book](../en/index.html) is the place to read them. An item marked with * has paragraphs, and not "
               "all of them.", ""]
        for title, kind in (("Error codes", "errors"), ("Traps", "traps"), ("Rules of the grammar", "grammar")):
            names = [(n, "") for n in self.pending[kind]["missing"]]
            names += [(n, "\\*") for n in self.pending[kind].get("partial", [])]
            if names:
                out += [f"## {title}", "", ", ".join(f"`{n}`{star}" for n, star in sorted(names)), ""]
        return "\n".join(out)

    def unspecified_page(self) -> str:
        out = ["# What is not specified", "",
               "No behaviour of a program is undefined. What may change from one run, system or version to another is "
               "said by these rules, and a program does not count on it.", ""]
        out += [f"- [{r.id}]({r.page}#{r.id})" for r in self.rules if UNSPECIFIED in " ".join(r.text.split())]
        return "\n".join(out) + "\n"

    def index_page(self) -> str:
        out = ["# Every rule", ""]
        out += [f"- [{r.id}]({r.page}#{r.id})" for r in sorted(self.rules, key=lambda r: r.id)]
        return "\n".join(out) + "\n"

    def build(self, dest: Path, ref: str) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            book = Path(tmp) / "spec"
            shutil.copytree(self.dir, book)
            shutil.copytree(self.root / "docs" / "theme", book / "theme", dirs_exist_ok=True)
            for page in self.pages:
                (book / "src" / page.name).write_text(self.render(page, ref), encoding="utf-8")
            for name, make in GENERATED.items():
                (book / "src" / name).write_text(make(self), encoding="utf-8")
            subprocess.run(["mdbook", "build", "-d", str(dest.resolve())], cwd=book, check=True)
        self.check_links(dest)

    def check_links(self, site: Path) -> None:
        """Each link between pages of the specification has its target."""
        text = {p.name: p.read_text(encoding="utf-8") for p in site.glob("*.html")}
        ids = {name: set(re.findall(r'\bid="([^"]+)"', body)) for name, body in text.items()}
        for name, body in text.items():
            for page, anchor in re.findall(r'href="(?!https?:|\.\./)([\w.-]*\.html)?#([^"]+)"', body):
                page = page or name
                if page not in ids or (name != "print.html" and html.unescape(anchor) not in ids[page]):
                    self.say(name, f"the link to {page}#{anchor} goes nowhere")
            # The book is built beside it, by book.py; alone, it is not there.
            for page in set(re.findall(r'href="\.\./(en/[\w.-]+\.html)', body)):
                if (site.parent / "en").is_dir() and not (site.parent / page).is_file():
                    self.say(name, f"the book has no page {page}")


GENERATED = {"unspecified.md": Spec.unspecified_page, "missing.md": Spec.missing_page, "rules.md": Spec.index_page}


def traps_in(text: str) -> set[str]:
    return {a or b for a, b in TRAP.findall(text)}


def branch() -> str:
    """The branch whose files the site links to: `main` for the released book,
    `dev` for any other."""
    found = subprocess.run(["git", "rev-parse", "--abbrev-ref", "HEAD"], cwd=ROOT, capture_output=True, text=True)
    return "main" if found.stdout.strip() == "main" else "dev"


def productions(lark: str) -> dict[str, str]:
    """The rules of a grammar by name, as they are written."""
    out: dict[str, str] = {}
    name = ""
    for line in lark.splitlines():
        if found := re.match(r"[?!]?([a-z_]+)\s*:", line):
            name = found[1]
            out[name] = line
        elif name and line.startswith(" ") and line.strip():
            out[name] += "\n" + line
        else:
            name = ""
    return out


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    commands = ap.add_subparsers(dest="command", required=True)
    commands.add_parser("check", help="hold the specification to its rules")
    commands.add_parser("ids", help="write the new identifiers in ids.txt")
    builder = commands.add_parser("build", help="build the site into docs/site/spec/")
    builder.add_argument("--ref", help="the branch the links to the cases go to (`main` on main, else `dev`)")
    args = ap.parse_args(argv)
    spec = Spec()
    if args.command == "ids":
        path = spec.dir / "ids.txt"
        every = sorted(set(path.read_text(encoding="utf-8").split()) | {r.id for r in spec.rules})
        path.write_text("\n".join(every) + "\n", encoding="utf-8")
        print(f"{len(every)} identifiers in ids.txt")
        return 0
    problems = spec.check()
    if not problems and args.command == "build":
        spec.build(spec.root / "docs" / "site" / "spec", args.ref or branch())
    for problem in problems:
        print(problem)
    print(f"{len(spec.rules)} rules, {len(problems)} problems")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
