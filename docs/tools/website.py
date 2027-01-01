#!/usr/bin/env python3
"""Build the site of the language: the first page, the page of comparisons and
the blog, around the book and the specification.

    python docs/tools/website.py            build into docs/site/
    python docs/tools/website.py --out DIR  build somewhere else, the site alone
    python docs/tools/website.py --published  add the pages of docs/site/ to the
                                     addresses of site/, at each release

`book.py build` calls it after the book and the specification, which are in the
same folder. The sources are in `site/`:

    layout.html      what every page has: the head, the menu and the footer
    home.html        the first page
    compare.html     the top of the page of comparisons
    style.css        the only style
    blog/*.md        one file for each article, with its title, date and summary
    addresses.txt    the addresses that a release has published, and where the
                     ones that are gone send their reader: `old.html -> new.html`

`{{name}}` in a source is a value this file fills in. No number is written by
hand: the tables come from the newest evaluation of `bench/results/` and the
comparisons from `bench/pairs/outcomes.json`. The build fails when a link goes
nowhere, when a page asks anything of another server, when the first page is
heavy, and when an address of a release is gone.

Requirements: the packages in requirements.txt.
"""

from __future__ import annotations

import argparse
import datetime
import html
import json
import math
import re
import shutil
import sys
from pathlib import Path

import markdown

ROOT = Path(__file__).resolve().parents[2]
SITE = ROOT / "site"
OUT = ROOT / "docs" / "site"
RESULTS = ROOT / "bench" / "results"
HOME_PROGRAM = ROOT / "tests" / "etapa-8" / "pass" / "site-home.grz"
sys.path[:0] = [str(ROOT / "bench"), str(ROOT / "docs" / "tools")]

import pairs  # noqa: E402
import spec  # noqa: E402

ADDRESS = "https://grizzly-lang.org/"
REPOSITORY = "https://github.com/LeviGuilherme/grizzly"
FIRST_PAGE_LIMIT = 100 * 1024
BOOK = {"en": "English", "fr": "Français", "es": "Español", "pt": "Português"}
NAMES = {"c": "C", "grizzly": "Grizzly", "cpp": "C++", "rust": "Rust", "rust-checked": "Rust, overflow checked",
         "go": "Go", "blood": "Blood"}
BESIDE = ("c", "cpp", "rust", "go", "blood")
ASSETS = {"style.css": SITE / "style.css", "sky.svg": SITE / "sky.svg", "icon.svg": ROOT / "docs" / "brand" / "grizzly-icon.svg",
          "install.sh": ROOT / "install.sh"}
# Words that the site never says (ADR-0056).
NEVER = re.compile(r"\bopen[ -]source\b", re.I)


MOVED = ('<!DOCTYPE html><meta charset="utf-8"><title>Grizzly</title>'
         '<meta http-equiv="refresh" content="0; url={to}"><a href="{to}">{to}</a>\n')


class SiteError(Exception):
    """Something the site says that is not so, or a link that goes nowhere."""


# Code, colored when the site is built, so the pages need no script.

WORDS = {
    "grizzly": ("import as if else while for in by rev break continue return switch case default select try defer pub const "
                "struct enum type interface extend pool fn ref dyn where from unsafe some ok err is Self auto true "
                "false none",
                "void bool i8 i16 i32 i64 u8 u16 u32 u64 usize f32 f64 rune str"),
    "c": ("if else while for break continue return switch case default struct enum union static const typedef sizeof "
          "volatile goto do true false NULL",
          "void bool char int unsigned long double float size_t uint8_t uint16_t uint32_t uint64_t int32_t FILE "
          "pthread_t pthread_mutex_t"),
    "cpp": ("if else while for break continue return switch case default struct enum class static const constexpr "
            "using template typename auto try catch throw operator explicit delete true false requires",
            "void bool char int unsigned long double float std"),
    "rust": ("use fn let mut if else while for in loop match return struct enum impl trait pub unsafe extern move as "
             "true false self Self where break continue",
             "bool i8 i16 i32 i64 u8 u16 u32 u64 usize f32 f64 str String Vec Option Result"),
    "go": ("package import func var const type struct interface map chan go defer if else for range switch case "
           "return break continue select nil true false",
           "bool int uint8 uint32 uint64 float64 string error"),
    "blood": ("namespace pub fn let if else while for in loop match return struct enum linear const fail fails needs "
              "provide catch try fork scope defer move mut view extern service break continue is true false",
              "bool i32 i64 u8 u16 u32 u64 f64 str"),
}
TOKEN = re.compile(r"""(?P<c>//.*|/\*.*?\*/)|(?P<s>"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])')|(?P<n>\b\d[\w.]*\b(?!\.\.))"""
                   r"""|(?P<p>^\s*\#\w+.*)|(?P<w>[A-Za-z_]\w*)""")
MARK = re.compile(r"\s*// (here|defect)\s*$")


def colored(line: str, lang: str) -> str:
    """A line of code as HTML, its words, texts, numbers and comments in spans."""
    words, types = (set(w.split()) for w in WORDS[lang])
    out, at = [], 0
    for m in TOKEN.finditer(line):
        out.append(html.escape(line[at:m.start()], quote=False))
        at, kind, text = m.end(), m.lastgroup, html.escape(m.group(), quote=False)
        if kind == "w":
            kind = "k" if m.group() in words else "t" if m.group() in types else None
        out.append(f'<b class="{kind}">{text}</b>' if kind else text)
    return "".join(out) + html.escape(line[at:], quote=False)


def below_comment(text: str) -> tuple[int, str]:
    """A program without the comment on its top, and the number of its first line."""
    found = re.match(r"(?:/\*.*?\*/\n|//.*\n|\n)*", text, re.S if text.startswith("/*") else 0)
    top = found[0] if found else ""
    return 1 + top.count("\n"), text[len(top):]


def code(text: str, lang: str, numbers: bool = False, before: int = 0) -> str:
    """A block of code, below its first comment. A line that ends with a mark of the
    pieces is shown marked, without the mark. The numbers are the ones of the file,
    which has `before` lines more above."""
    first, text = below_comment(text)
    lines = []
    for n, line in enumerate(text.rstrip("\n").split("\n"), before + first):
        found = MARK.search(line)
        mark = {"here": " here", "defect": " defect"}[found[1]] if found else ""
        body = colored(line[:found.start()] if found else line.rstrip(), lang) if lang in WORDS else html.escape(line)
        number = f' data-n="{n}"' if numbers else ""
        lines.append(f'<span class="l{mark}"{number}>{body}\n</span>')
    return f'<pre class="code" tabindex="0"><code>{"".join(lines)}</code></pre>'


# The numbers of the latest evaluation.

def version_key(name: str) -> tuple[int, ...]:
    return tuple(int(n) for n in re.findall(r"\d+", name.split("-evaluation")[0]))


def latest_evaluation(folder: Path = RESULTS) -> dict:
    """The evaluation of the newest release; the ones of a candidate or of CI do not count."""
    found = [p for p in folder.glob("v*-evaluation.json") if re.fullmatch(r"v\d+\.\d+\.\d+-evaluation", p.stem)]
    if not found:
        raise SiteError(f"{folder} has no evaluation of a release")
    return json.loads(max(found, key=lambda p: version_key(p.stem)).read_text(encoding="utf-8"))


def table(head: list[str], rows: list[list[str]], caption: str) -> str:
    """A table whose cells are HTML. The column of Grizzly stands out."""
    own = head.index("Grizzly") if "Grizzly" in head else -1

    def cells(row: list[str]) -> str:
        return "".join(
            f'<th scope="row">{c}</th>' if i == 0 else f'<td class="own">{c}</td>' if i == own else f"<td>{c}</td>"
            for i, c in enumerate(row))

    top = "".join(f'<th scope="col"{" class=own" if i == own else ""}>{h}</th>' for i, h in enumerate(head))
    body = "".join(f"<tr>{cells(r)}</tr>" for r in rows)
    return (f'<div class="wide" tabindex="0"><table><caption>{caption}</caption><thead><tr>{top}</tr></thead>'
            f"<tbody>{body}</tbody></table></div>")


def program_link(name: str, folder: str, version: str) -> str:
    """The program in each language, as it was in the version measured."""
    return f'<a href="{REPOSITORY}/tree/{version}/bench/{folder}/{name}"><code>{name}</code></a>'


def measured(results: list[dict], cell, caption: str, version: str, folder: str = "programs") -> str:
    """One row for each program and one column for each language, as the report has them."""
    langs = list(dict.fromkeys(r["lang"] for p in results for r in p["rows"] if r["lang"] in NAMES))
    rows = []
    for p in results:
        by = {r["lang"]: r for r in p["rows"]}
        rows.append([program_link(p["name"], folder, version)] + [cell(by[lang]) if lang in by else "-" for lang in langs])
    return table(["Program"] + [NAMES[lang] for lang in langs], rows, caption)


def timed(report: dict) -> list[dict]:
    """The programs whose time says something: not the one that only starts."""
    return [p for p in report["programs"] if p["name"] != "startup"]


def kilobytes(value: float | None) -> str:
    return "-" if value is None else f"{value:,.0f}"


def speed_table(report: dict) -> str:
    return measured(timed(report), lambda r: f"{r['ratio_c']:.2f}", "Time as a ratio to C: lower is faster",
                    report["version"])


def tasks_table(report: dict) -> str:
    return measured(report["tasks"], lambda r: f"{r['ratio_go']:.2f}", "Programs of tasks, time as a ratio to Go",
                    report["version"], "tasks")


def memory_table(report: dict) -> str:
    return measured(timed(report), lambda r: kilobytes(r.get("peak_kb")), "Peak memory, in KB", report["version"])


def size_table(report: dict) -> str:
    return measured(report["programs"], lambda r: kilobytes(r["size_bytes"] / 1024), "Size of the executable, in KB",
                    report["version"])


def middle(results: list[dict], lang: str, key: str) -> float | None:
    """The geometric mean, over the programs, of a measure as a ratio to C. None when a
    program has no such measure in the language."""
    logs = []
    for p in results:
        by = {r["lang"]: r.get(key) for r in p["rows"]}
        if not by.get(lang) or not by.get("c"):
            return None
        logs.append(math.log(by[lang] / by["c"]))
    return math.exp(sum(logs) / len(logs)) if logs else None


def bars(title: str, results: list[dict], key: str) -> str:
    """A bar for each language, from zero, in the order of the tables. Grizzly has the
    color, and each bar has its number beside it."""
    found = [(lang, middle(results, lang, key)) for lang in NAMES]
    known = [(lang, value) for lang, value in found if value is not None]
    longest = max(value for _, value in known)
    rows = []
    for lang, value in known:
        said = f"{value:.2f}" if value < 10 else f"{value:.0f}"
        own = ' class="own-bar"' if lang == "grizzly" else ""
        rows.append(f'<tr{own}><th scope="row">{NAMES[lang]}</th><td class="bar"><svg width="100%" height="12" '
                    f'aria-hidden="true"><rect width="{100 * value / longest:.1f}%" height="12" rx="3"/></svg></td>'
                    f"<td>{said}</td></tr>")
    return f'<table class="bars"><caption>{title}</caption><tbody>{"".join(rows)}</tbody></table>'


def charts(report: dict) -> str:
    return "".join((bars("Time", timed(report), "ratio_c"), bars("Peak memory", timed(report), "peak_kb"),
                    bars("Size of the executable", report["programs"], "size_bytes")))


SAFETY_WORDS = {"compile": ("refused", "refused"), "run, line": ("stops", "stops at the line"),
                "run": ("crash", "crashes"), "silent": ("silent", "goes on")}


def safety_table(report: dict) -> str:
    defects = report["safety"]["defects"]
    langs = list(next(iter(defects.values())))
    titles = {p["name"]: p["title"] for p in pairs.pieces()}
    rows = []
    for name, by in defects.items():
        row = [f'<a href="{{{{root}}}}compare.html#{name}">{html.escape(titles[name])}</a>']
        for lang in langs:
            kind, words = SAFETY_WORDS[by[lang]["kind"]]
            row.append(f'<span class="o {kind}">{words}</span>')
        rows.append(row)
    return table(["Defect"] + [NAMES[lang] for lang in langs], rows, "What happens to a program with a classic defect")


def standing(report: dict) -> str:
    """Where Grizzly is against C in time, said in a sentence, the ones behind by name."""
    ratios = {p["name"]: r["ratio_c"] for p in timed(report) for r in p["rows"] if r["lang"] == "grizzly"}
    behind = [f"<code>{n}</code>" for n, r in sorted(ratios.items(), key=lambda x: -x[1]) if round(r, 2) > 1]
    first = f"Grizzly takes the time of C or less in {len(ratios) - len(behind)} of the {len(ratios)} programs"
    if not behind:
        return first + "."
    names = behind[0] if len(behind) == 1 else ", ".join(behind[:-1]) + " and " + behind[-1]
    return f"{first}, and more in {names}."


def values_of(report: dict) -> dict[str, str]:
    version = report["version"]
    return {
        "version": version,
        "report": f"{REPOSITORY}/blob/main/bench/results/{version}-evaluation.md",
        "date": written_date(datetime.date.fromisoformat(report["date"])),
        "standing": standing(report),
        "charts": charts(report),
        "programs": str(len(timed(report))),
        "speed": speed_table(report),
        "tasks": tasks_table(report),
        "memory": memory_table(report),
        "size": size_table(report),
        "safety": safety_table(report),
    }


# The pieces beside other languages.

def said(found: dict) -> str:
    """The words of a compiler or of a run, with its code."""
    text = ": ".join(x for x in (found.get("code"), found.get("says")) if x)
    return f" <samp>{html.escape(text, quote=False)}</samp>" if text else ""


def what_happened(found: dict, lang: str) -> str:
    """The outcome of one version of a piece, as the page says it."""
    kind, line = found["kind"], found.get("line")
    text = {
        "prints": ("prints", "Builds, and prints:" if lang == "grizzly" else "Builds, and prints the same."),
        "compile": ("refused", f"Does not compile. Line {line}:{said(found)}"),
        "run, line": ("stops", f"Stops at line {line}:{said(found)}"),
        "run": ("crash", "Crashes, with no line."),
        "silent": ("silent", "Builds, and goes on in silence."),
        "varies": ("silent", "Builds. One run goes on in silence, and another crashes."),
    }[kind]
    out = f'<p class="o {text[0]}">{text[1]}</p>'
    if "warning" in found:
        out += f'<p class="o warns">The compiler warns, line {found["warning"]["line"]}:{said(found["warning"])}</p>'
    if "checked" in found:
        out += (f'<p class="o stops">Built with overflow checks, it stops at line {found["checked"]["line"]}:'
                f'{said(found["checked"])}</p>')
    if "stdout" in found:
        out += f'<pre class="printed" tabindex="0"><samp>{html.escape(found["stdout"].rstrip())}</samp></pre>'
    return out


def ticks(text: str) -> str:
    """A line of a list with its `code` in HTML."""
    return re.sub(r"`([^`]+)`", r"<code>\1</code>", html.escape(text, quote=False))


def version_block(piece: dict, lang: str, outcomes: dict) -> str:
    name = piece["name"]
    head = f"<h4>{NAMES[lang]}</h4>"
    if lang in piece["missing"]:
        return f'<div class="v {lang}">{head}<p class="o">{ticks(piece["missing"][lang])}</p></div>'
    path = pairs.source(name, lang)
    text = path.read_text(encoding="utf-8")
    where = f"{REPOSITORY}/blob/{spec.branch()}/{path.relative_to(ROOT).as_posix()}"
    head = f'<h4>{NAMES[lang]} <a href="{where}">{path.name}</a></h4>'
    note = f'<p class="note">{ticks(piece["notes"][lang])}</p>' if lang in piece["notes"] else ""
    return (f'<div class="v {lang}">{head}{code(text, lang, numbers=True)}'
            f'{what_happened(outcomes[name][lang], lang)}{note}</div>')


def comparisons(kept: dict) -> dict[str, str]:
    """The pieces, the list of them, and the compilers that built them."""
    groups: dict[str, list[dict]] = {}
    for piece in pairs.pieces():
        groups.setdefault(piece["group"], []).append(piece)
    index, body = [], []
    for group, found in groups.items():
        links = "".join(f'<li><a href="#{p["name"]}">{html.escape(p["title"])}</a></li>' for p in found)
        index.append(f"<div><h2>{group}</h2><ul>{links}</ul></div>")
        body.append(f'<h2 class="group">{group}</h2>')
        for p in found:
            others = "".join(version_block(p, lang, kept["pieces"]) for lang in BESIDE)
            body.append(
                f'<section class="piece" id="{p["name"]}"><h3><a href="#{p["name"]}">{html.escape(p["title"])}</a></h3>'
                f'<p>{ticks(p["text"])}</p><div class="pair">{version_block(p, "grizzly", kept["pieces"])}{others}</div>'
                "</section>")
    versions = ", ".join(f"{NAMES[k]}: {html.escape(re.sub(r' .https?:.*', '', v))}" for k, v in kept["versions"].items() if v)
    return {"index": "".join(index), "pieces": "\n".join(body), "compilers": versions}


def excerpt(name: str, start: str, lines: int, kept: dict) -> str:
    """Some lines of a piece in Grizzly, from the one that begins with `start`, and what
    happened to the whole."""
    text = pairs.source(name, "grizzly").read_text(encoding="utf-8").splitlines()
    first = next((i for i, line in enumerate(text) if line.startswith(start)), None)
    if first is None:
        raise SiteError(f"{name} has no line that begins with {start}")
    found = kept["pieces"][name]["grizzly"]
    shown = code("\n".join(text[first:first + lines]), "grizzly", numbers="line" in found, before=first)
    return shown + what_happened(found, "grizzly")


# The blog.

def article(path: Path) -> dict:
    """An article: the lines `name: value` on its top, a blank line, and the text."""
    top, _, text = path.read_text(encoding="utf-8").partition("\n\n")
    data = dict(line.split(": ", 1) for line in top.splitlines())
    if set(data) != {"title", "date", "summary"}:
        raise SiteError(f"{path.name}: the top has title, date and summary, one in each line")
    try:
        data["day"] = datetime.date.fromisoformat(data["date"])
    except ValueError as e:
        raise SiteError(f"{path.name}: {e}") from None
    return {**data, "name": path.stem, "text": text}


def articles(folder: Path) -> list[dict]:
    """The articles, the newest first."""
    return sorted((article(p) for p in folder.glob("*.md")), key=lambda a: (a["date"], a["name"]), reverse=True)


def written_date(day: datetime.date) -> str:
    return f"{day.day} {day:%B %Y}"


def tested_code(found: re.Match) -> str:
    """A Grizzly program of an article: a file of the repository that the suite or the
    pieces run, without the comments on its top, as `<!-- code: path -->` names it."""
    path = ROOT / found[1]
    if not path.is_file() or path.suffix != ".grz":
        raise SiteError(f"{found[1]} is not a program of the repository")
    return "\n" + code(path.read_text(encoding="utf-8"), "grizzly") + "\n"


def article_html(text: str) -> str:
    """The Markdown of an article, its blocks of code colored. Grizzly is never written
    in the article itself, where nothing would compile it."""
    if re.search(r"^```\s*grizzly", text, re.M):
        raise SiteError("a program in Grizzly comes from a file: <!-- code: path -->")
    made = markdown.markdown(text, extensions=["fenced_code", "tables"], output_format="html")
    made = re.sub(r"<!-- code: (\S+) -->", tested_code, made)
    made = re.sub(r'<pre><code class="language-(\w+)">(.*?)</code></pre>',
                  lambda m: code(html.unescape(m[2]), m[1]), made, flags=re.S)
    return made.replace("<table>", '<div class="wide" tabindex="0"><table>').replace("</table>", "</table></div>")


def feed(listed: list[dict]) -> str:
    """The Atom feed of the articles."""
    def entry(a: dict) -> str:
        link = f"{ADDRESS}blog/{a['name']}.html"
        return (f"<entry><title>{html.escape(a['title'])}</title><link href=\"{link}\"/><id>{link}</id>"
                f"<updated>{a['date']}T12:00:00Z</updated><summary>{html.escape(a['summary'])}</summary></entry>")

    updated = listed[0]["date"] if listed else "2027-01-01"
    return ('<?xml version="1.0" encoding="utf-8"?>\n<feed xmlns="http://www.w3.org/2005/Atom">'
            f"<title>Grizzly</title><link href=\"{ADDRESS}\"/><link rel=\"self\" href=\"{ADDRESS}blog/feed.xml\"/>"
            f"<id>{ADDRESS}</id><updated>{updated}T12:00:00Z</updated><author><name>Levix Digital</name></author>"
            + "".join(entry(a) for a in listed) + "</feed>\n")


# The pages.

def fill(text: str, values: dict[str, str]) -> str:
    """The text with each `{{name}}` in place; a name without a value is an error.
    A value may have names too."""
    for _ in range(3):
        text = re.sub(r"\{\{(\w+)\}\}", lambda m: values[m[1]] if m[1] in values else unknown(m[1]), text)
    return text


def unknown(name: str) -> str:
    raise SiteError(f"{{{{{name}}}}} has no value")


def page(out: Path, name: str, title: str, about: str, body: str, values: dict[str, str]) -> None:
    layout = (SITE / "layout.html").read_text(encoding="utf-8")
    depth = name.count("/")
    own = {"title": html.escape(title), "about": html.escape(about), "address": ADDRESS + name.replace("index.html", ""),
           "root": "../" * depth, "body": body}
    made = fill(layout, {**values, **own})
    here = made.replace(f'<a data-page="{name}"', '<a aria-current="page"')
    (out / name).parent.mkdir(parents=True, exist_ok=True)
    (out / name).write_text(re.sub(r' data-page="[^"]*"', "", here), encoding="utf-8", newline="\n")


def home_program() -> tuple[str, str]:
    """The program of the first page and what it prints, from its case of the suite."""
    top, _, program = HOME_PROGRAM.read_text(encoding="utf-8").partition("\n\n")
    prints = top.split("// expect-stdout:\n")[1]
    return program, "\n".join(line.removeprefix("// ") for line in prints.splitlines())


def write_pages(out: Path) -> list[str]:
    """Writes the pages of the site, and gives their names."""
    report = latest_evaluation()
    kept = json.loads(pairs.OUTCOMES.read_text(encoding="utf-8"))
    program, prints = home_program()
    listed = articles(SITE / "blog")
    values = {
        **values_of(report), **comparisons(kept),
        "repository": REPOSITORY, "branch": spec.branch(),
        "books": " ".join(f'<a href="{{{{root}}}}{lang}/index.html" lang="{lang}">{name}</a>'
                          for lang, name in BOOK.items()),
        "program": code(program, "grizzly"),
        "prints": html.escape(prints),
        "like_c": excerpt("swap", "void swap", 11, kept),
        "a_line": excerpt("use_after_free", "void!fs.Error main", 6, kept),
        "a_cost": excerpt("count_names", "    Map<", 5, kept),
        "beside_c": excerpt("call_c", "import c", 7, kept),
        "articles": "".join(
            f'<li><time datetime="{a["date"]}">{written_date(a["day"])}</time> '
            f'<a href="{{{{root}}}}blog/{a["name"]}.html">{html.escape(a["title"])}</a>'
            f'<p>{html.escape(a["summary"])}</p></li>' for a in listed),
    }
    home = (SITE / "home.html").read_text(encoding="utf-8")
    compare = (SITE / "compare.html").read_text(encoding="utf-8")
    page(out, "index.html", "Grizzly, a C-like systems programming language",
         "As fast and light as C and as safe and robust as Rust.", home, values)
    page(out, "compare.html", "The same code in six languages · Grizzly",
         "24 pieces of code in Grizzly and in C, C++, Rust, Go and Blood, with what each compiler does.", compare, values)
    page(out, "blog/index.html", "Blog · Grizzly", "What is new in Grizzly.",
         '<h1>Blog</h1><p><a href="feed.xml">Atom feed</a></p><ul class="articles">{{articles}}</ul>', values)
    for a in listed:
        page(out, f"blog/{a['name']}.html", f"{a['title']} · Grizzly", a["summary"],
             f'<article><h1>{html.escape(a["title"])}</h1><p class="when"><time datetime="{a["date"]}">'
             f'{written_date(a["day"])}</time></p>{article_html(a["text"])}</article>', values)
    (out / "blog" / "feed.xml").write_text(feed(listed), encoding="utf-8", newline="\n")
    (out / "llms.txt").write_text(fill((SITE / "llms.txt").read_text(encoding="utf-8"), values), encoding="utf-8", newline="\n")
    for name, source in ASSETS.items():
        shutil.copyfile(source, out / name)
    return ["index.html", "compare.html", "blog/index.html"] + [f"blog/{a['name']}.html" for a in listed]


# The checks.

def check_links(out: Path, names: list[str], alone: bool) -> list[str]:
    """Each link of a page to another of the site has its page and its place. `alone`:
    the book and the specification are not there."""
    beside = tuple(f"{b}/" for b in (*BOOK, "spec"))
    ids: dict[Path, set[str]] = {}
    found = []
    for name in names:
        text = (out / name).read_text(encoding="utf-8")
        for link in re.findall(r'\b(?:href|src)="([^"]*)"', text):
            if link.startswith(ADDRESS):
                link = "/" + link.removeprefix(ADDRESS)
            elif re.match(r"https?:|mailto:", link):
                continue
            target, _, place = html.unescape(link).partition("#")
            path = out / target.lstrip("/") if target.startswith("/") else (out / name).parent / target if target else out / name
            path = (path / "index.html" if path.is_dir() else path).resolve()
            inside = path.relative_to(out.resolve()).as_posix() if path.is_relative_to(out.resolve()) else ""
            if alone and inside.startswith(beside):
                continue
            if not inside or not path.is_file():
                found.append(f"{name}: the link to {link} goes nowhere")
            elif place:
                ids.setdefault(path, set(re.findall(r'\bid="([^"]+)"', path.read_text(encoding="utf-8"))))
                if place not in ids[path]:
                    found.append(f"{name}: {target or 'this page'} has no place #{place}")
    return found


def check_words(out: Path, names: list[str]) -> list[str]:
    """Nothing comes from another server, nothing runs, and what ADR-0056 says holds."""
    found = []
    for name in names:
        text = (out / name).read_text(encoding="utf-8")
        for m in re.finditer(r'<(?:script|iframe|img|link|source)\b[^>]*>', text):
            tag = m.group()
            if tag.startswith("<script") or re.search(r'src="(?:https?:)?//', tag) or (
                    tag.startswith("<link") and "canonical" not in tag and re.search(r'href="(?:https?:)?//', tag)):
                found.append(f"{name}: {tag} asks for something that is not in the site")
        if said_it := NEVER.search(text):
            found.append(f"{name}: '{said_it[0]}' is not what the license is (ADR-0056)")
    return found


def check_weight(out: Path) -> list[str]:
    """What the first page needs, all together."""
    weight = sum((out / name).stat().st_size for name in ("index.html", "style.css", "icon.svg", "sky.svg"))
    return [f"the first page weighs {weight} bytes, over {FIRST_PAGE_LIMIT}"] if weight > FIRST_PAGE_LIMIT else []


def keep_addresses(out: Path, listed: Path) -> list[str]:
    """Every address that a release has published is still there. One whose page is gone
    sends its reader to the page that the list names."""
    found = []
    for line in listed.read_text(encoding="utf-8").splitlines():
        old, _, new = line.partition(" -> ")
        if (out / old).is_file():
            continue
        if not new:
            found.append(f"the address {old} was published, and is gone")
        elif not (out / new).is_file():
            found.append(f"the address {old} sends to {new}, which is not there")
        else:
            (out / old).write_text(MOVED.format(to="../" * old.count("/") + new), encoding="utf-8", newline="\n")
    return found


def add_addresses(out: Path, listed: Path) -> int:
    """Adds to the list the pages that are in `out` and not in it yet, and gives how many."""
    lines = listed.read_text(encoding="utf-8").splitlines()
    known = {line.partition(" -> ")[0] for line in lines}
    new = {p.relative_to(out).as_posix() for p in out.rglob("*.html")} - known
    listed.write_text("".join(f"{line}\n" for line in sorted([*lines, *new])), encoding="utf-8", newline="\n")
    return len(new)


def build(out: Path = OUT, alone: bool = False) -> int:
    """Writes the site into `out` and holds it to its rules."""
    try:
        out.mkdir(parents=True, exist_ok=True)
        names = write_pages(out)
    except SiteError as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    found = check_links(out, names, alone) + check_words(out, names) + check_weight(out)
    if not alone:
        found += keep_addresses(out, SITE / "addresses.txt")
    for line in found:
        print(f"error: {line}", file=sys.stderr)
    print(f"{len(names)} pages of the site in {out}, {len(found)} problems")
    return 1 if found else 0


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", type=Path, help="build the site alone into this folder")
    parser.add_argument("--published", action="store_true", help="add the pages of docs/site/ to site/addresses.txt")
    args = parser.parse_args(argv)
    if args.published:
        print(f"{add_addresses(OUT, SITE / 'addresses.txt')} new addresses in site/addresses.txt")
        return 0
    return build(args.out, alone=True) if args.out else build()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
