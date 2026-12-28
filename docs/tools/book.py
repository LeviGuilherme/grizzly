#!/usr/bin/env python3
"""Build the Grizzly book in every language.

The book is written in Portuguese (docs/src). The other languages live in
docs/po/<lang>.po, one gettext catalog per language, and are filled in by
machine translation. Only entries that are new or whose Portuguese text has
changed are translated, so a translation corrected by hand is never overwritten.

Commands:
    python docs/tools/book.py sync      extract the text, update the catalogs,
                                        translate what is missing
    python docs/tools/book.py build     build every language into docs/site/,
                                        and the specification beside them
    python docs/tools/book.py all       sync, then build
    python docs/tools/book.py cases     write the book's programs of every
                                        language into tests/book-<lang>/
                                        (--check: only check they are current)

Requirements: mdbook, mdbook-i18n-helpers and the packages in requirements.txt.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

import polib

import code_i18n

DOCS = Path(__file__).resolve().parent.parent
PO_DIR = DOCS / "po"
# Not docs/book: that is where `mdbook serve` writes, and it empties the folder.
OUT_DIR = DOCS / "site"
GLOSSARY = PO_DIR / "glossary.txt"
# Published file name of each page, per language.
PAGES = DOCS / "pages.toml"
FIXES = PO_DIR / "fixes.toml"

SOURCE = "pt"
# Directory name -> book metadata. The first entry is the source language.
LANGUAGES = {
    "pt": {
        "code": "pt-BR",
        "title": "A Linguagem Grizzly",
        "description": "Especificação e guia da linguagem Grizzly: sintaxe de C, "
        "segurança verificada na compilação.",
    },
    "en": {
        "code": "en",
        "title": "The Grizzly Language",
        "description": "Specification and guide of the Grizzly language: C syntax, "
        "safety verified at compile time.",
    },
    "fr": {
        "code": "fr",
        "title": "Le Langage Grizzly",
        "description": "Spécification et guide du langage Grizzly : syntaxe du C, "
        "sûreté vérifiée à la compilation.",
    },
    "es": {
        "code": "es",
        "title": "El Lenguaje Grizzly",
        "description": "Especificación y guía del lenguaje Grizzly: sintaxis de C, "
        "seguridad verificada en la compilación.",
    },
}
TARGETS = [lang for lang in LANGUAGES if lang != SOURCE]
# Language the site opens in when the browser language is not one of ours.
FALLBACK = "en"

ENDPOINT = "https://translate.googleapis.com/translate_a/single"
PAUSE = 0.25  # seconds between requests
RETRIES = 4


# --------------------------------------------------------------------------
# Translation engine. To change the engine, replace this function.
# --------------------------------------------------------------------------


def translate_text(text: str, target: str) -> str:
    """Translate plain text from the source language to `target`."""
    query = urllib.parse.urlencode(
        {"client": "gtx", "sl": SOURCE, "tl": target, "dt": "t", "q": text}
    )
    request = urllib.request.Request(
        f"{ENDPOINT}?{query}", headers={"User-Agent": "Mozilla/5.0"}
    )
    delay = 1.0
    for attempt in range(RETRIES):
        try:
            with urllib.request.urlopen(request, timeout=30) as response:
                data = json.load(response)
            time.sleep(PAUSE)
            return "".join(part[0] for part in data[0] if part[0])
        except (urllib.error.URLError, TimeoutError, ValueError, IndexError, TypeError):
            if attempt == RETRIES - 1:
                raise
            time.sleep(delay)
            delay *= 2
    raise RuntimeError("unreachable")


# --------------------------------------------------------------------------
# Markdown protection: code, link targets and glossary terms are replaced by
# placeholders before translation and restored afterwards.
# --------------------------------------------------------------------------

PLACEHOLDER = re.compile(r"\[\[\s*(\d+)\s*\]\]")
INLINE_CODE = re.compile(r"(`+)(?:(?!\1).)+\1", re.DOTALL)
LINK_TARGET = re.compile(r"(?<=\])\([^)\s]+\)")
HEADING_ID = re.compile(r"\{#[^}]+\}")
HTML_TAG = re.compile(r"<[^>]+>")
# Messages taken from code samples: a comment or a string literal.
CODE_COMMENT = re.compile(r"^(?P<mark>(?://+|/\*+|#)\s*)(?P<text>.*?)(?P<end>\s*)$", re.DOTALL)
CODE_FENCE = re.compile(r"^\s*(`{3,}|~{3,})")
STRING_LITERAL = re.compile(r'^\s*"(?:[^"\\]|\\.)*"\s*$')


def load_glossary() -> re.Pattern[str] | None:
    if not GLOSSARY.exists():
        return None
    terms = [
        line.strip()
        for line in GLOSSARY.read_text(encoding="utf-8").splitlines()
        if line.strip() and not line.startswith("#")
    ]
    if not terms:
        return None
    terms.sort(key=len, reverse=True)
    return re.compile(
        r"(?<![\w`])(?:" + "|".join(map(re.escape, terms)) + r")(?![\w`])", re.IGNORECASE
    )


def load_fixes(lang: str) -> list[tuple[re.Pattern[str], str]]:
    """Corrections applied after machine translation (docs/po/fixes.toml)."""
    if not FIXES.exists():
        return []
    table = tomllib.loads(FIXES.read_text(encoding="utf-8")).get(lang, {})
    ordered = sorted(table.items(), key=lambda item: len(item[0]), reverse=True)
    return [(re.compile(rf"(?<!\w){re.escape(wrong)}(?!\w)"), right) for wrong, right in ordered]


def apply_fixes(source: str, text: str, fixes: list[tuple[re.Pattern[str], str]]) -> str:
    for pattern, right in fixes:
        text = pattern.sub(lambda _: right, text)
    # The translator sometimes lowers the first letter of a title.
    if source[:1].isupper() and text[:1].islower():
        text = text[:1].upper() + text[1:]
    return text


def protect(text: str, glossary: re.Pattern[str] | None) -> tuple[str, list[str]]:
    kept: list[str] = []

    def keep(match: re.Match[str]) -> str:
        kept.append(match.group(0))
        return f"[[{len(kept) - 1}]]"

    for pattern in (INLINE_CODE, LINK_TARGET, HEADING_ID, HTML_TAG):
        text = pattern.sub(keep, text)
    if glossary is not None:
        text = glossary.sub(keep, text)
    return text, kept


def restore(text: str, kept: list[str]) -> str | None:
    """Put the protected pieces back. Returns None if any was lost."""
    seen: set[int] = set()

    def put(match: re.Match[str]) -> str:
        index = int(match.group(1))
        if index >= len(kept):
            return match.group(0)
        seen.add(index)
        return kept[index]

    restored = PLACEHOLDER.sub(put, text)
    if len(seen) != len(kept) or PLACEHOLDER.search(restored):
        return None
    return restored


def translate_prose(text: str, target: str, glossary: re.Pattern[str] | None) -> str | None:
    if not re.search(r"[^\W\d_]", text):
        return text  # nothing to translate (numbers, symbols)
    lead = text[: len(text) - len(text.lstrip())]
    tail = text[len(text.rstrip()) :]
    protected, kept = protect(text.strip(), glossary)
    if not re.search(r"[^\W\d_]", PLACEHOLDER.sub("", protected)):
        return text  # only code and protected terms
    for _ in range(2):
        restored = restore(translate_text(protected, target), kept)
        if restored is not None:
            return lead + restored + tail
    return None


def translate_string(text: str, target: str, glossary: re.Pattern[str] | None) -> str | None:
    """A string of a program: its words are translated, its values (`{x}`) and
    escapes (`\\n`) and the spaces at its ends stay where they are."""
    content = code_i18n.literal_content(text)
    if content is None or not code_i18n.has_words(content) or content in code_i18n.load_keep():
        return text
    lead = content[: len(content) - len(content.lstrip())]
    tail = content[len(content.rstrip()) :]
    kept: list[str] = []

    def keep(match: re.Match[str]) -> str:
        kept.append(match.group(0))
        return f"[[{len(kept) - 1}]]"

    protected = re.sub(r"\{[^{}]*\}|\\.", keep, content.strip())
    if glossary is not None:
        protected = glossary.sub(keep, protected)
    for _ in range(2):
        restored = restore(translate_text(protected, target), kept)
        if restored is None or '"' in restored:
            continue
        translated = lead + restored.strip() + tail
        if code_i18n.same_holes(content, translated):
            return text.replace(f'"{content}"', f'"{translated}"', 1)
    return None


def translate_message(text: str, target: str, glossary: re.Pattern[str] | None) -> str | None:
    """Translate one catalog message. Returns None when the result is unusable."""
    if STRING_LITERAL.match(text):
        return translate_string(text, target, glossary)
    if CODE_FENCE.match(text):
        return text  # whole code blocks (terminal sessions) stay as written
    comment = CODE_COMMENT.match(text)
    if comment is not None:
        body = translate_prose(comment["text"], target, glossary)
        return None if body is None else comment["mark"] + body + comment["end"]
    return translate_prose(text, target, glossary)


# --------------------------------------------------------------------------
# Catalogs
# --------------------------------------------------------------------------


def run_mdbook(args: list[str], env: dict[str, str], cwd: Path = DOCS) -> None:
    for tool in ("mdbook", "mdbook-gettext", "mdbook-xgettext"):
        if shutil.which(tool) is None:
            sys.exit(
                f"error: {tool} was not found in PATH; "
                "install it with: cargo install mdbook mdbook-i18n-helpers"
            )
    subprocess.run(["mdbook", *args], cwd=cwd, env={**os.environ, **env}, check=True)


def extract() -> polib.POFile:
    """Extract the Portuguese text of the book into a catalog template."""
    with tempfile.TemporaryDirectory() as tmp:
        run_mdbook(
            ["build", "-d", tmp],
            {"MDBOOK_OUTPUT": '{"xgettext": {"pot-file": "messages.pot", "granularity": 0}}'},
        )
        return polib.pofile(str(Path(tmp) / "messages.pot"), wrapwidth=0)


def load_catalog(lang: str) -> polib.POFile:
    path = PO_DIR / f"{lang}.po"
    catalog = polib.pofile(str(path), wrapwidth=0) if path.exists() else polib.POFile(wrapwidth=0)
    # mdbook-gettext refuses a catalog that lacks any of these headers.
    # The dates stay empty so the catalogs do not change on every run.
    headers = {
        "Project-Id-Version": LANGUAGES[SOURCE]["title"],
        "POT-Creation-Date": "",
        "PO-Revision-Date": "",
        "Last-Translator": "",
        "Language-Team": "",
        "Language": LANGUAGES[lang]["code"],
        "MIME-Version": "1.0",
        "Content-Type": "text/plain; charset=UTF-8",
        "Content-Transfer-Encoding": "8bit",
        "Plural-Forms": "nplurals=2; plural=(n > 1);" if lang == "fr" else "nplurals=2; plural=(n != 1);",
    }
    for key, value in headers.items():
        catalog.metadata.setdefault(key, value)
    return catalog


def merge(catalog: polib.POFile, template: polib.POFile) -> None:
    """Add new messages, drop the ones that left the book, keep translations."""
    catalog.merge(template)
    for entry in catalog:
        # Same paths on every system, so the catalogs do not change between machines.
        entry.occurrences = [(path.replace("\\", "/"), line) for path, line in entry.occurrences]
    for entry in catalog.obsolete_entries():
        catalog.remove(entry)


def pending(catalog: polib.POFile) -> list[polib.POEntry]:
    return [e for e in catalog if not e.obsolete and (not e.msgstr or e.fuzzy)]


CHAR_LITERAL = re.compile(r"'(?:\\.|[^'\\])'")


def prepare_strings(catalog: polib.POFile) -> None:
    """Strings of programs: the ones kept as written get their source text, and
    the ones that should be translated but are not (or lost a value) are
    marked as pending."""
    keep = code_i18n.load_keep()
    for entry in catalog:
        # A character of a program, such as 'o' or '\n', is never translated.
        if CHAR_LITERAL.fullmatch(entry.msgid):
            entry.msgstr = entry.msgid
            continue
        content = code_i18n.literal_content(entry.msgid)
        if content is None:
            continue
        if not code_i18n.has_words(content) or content in keep:
            entry.msgstr = entry.msgid
            continue
        translated = code_i18n.literal_content(entry.msgstr) if entry.msgstr else None
        if translated is None or not code_i18n.same_holes(content, translated):
            entry.msgstr = ""


def sync(check: bool, translate: bool) -> int:
    template = extract()
    glossary = load_glossary()
    PO_DIR.mkdir(exist_ok=True)
    missing = 0
    for lang in TARGETS:
        catalog = load_catalog(lang)
        fixes = load_fixes(lang)
        merge(catalog, template)
        prepare_strings(catalog)
        todo = pending(catalog)
        if check:
            print(f"{lang}: {len(todo)} of {len(catalog)} messages need translation")
            missing += len(todo)
            continue
        failed = 0
        if translate:
            for number, entry in enumerate(todo, 1):
                print(f"\r{lang}: translating {number}/{len(todo)}", end="", flush=True)
                try:
                    result = translate_message(entry.msgid, lang, glossary)
                except (urllib.error.URLError, TimeoutError, ValueError) as error:
                    print(f"\n{lang}: translation stopped: {error}")
                    failed += len(todo) - number + 1
                    break
                if result is None:
                    failed += 1
                    continue
                entry.msgstr = apply_fixes(entry.msgid, result, fixes)
                if entry.fuzzy:
                    entry.flags.remove("fuzzy")
            if todo:
                print()
        else:
            failed = len(todo)
        catalog.save(str(PO_DIR / f"{lang}.po"))
        print(f"{lang}: {len(catalog) - failed} of {len(catalog)} messages translated")
        missing += failed
    if missing:
        print(f"{missing} messages are not translated; they appear in Portuguese.")
    return 1 if check and missing else 0


# --------------------------------------------------------------------------
# Build
# --------------------------------------------------------------------------

REDIRECT = """<!DOCTYPE html>
<html lang="{fallback}">
<head>
<meta charset="utf-8">
<title>Grizzly</title>
<script>
(function () {{
    var langs = {langs};
    var lang = "{fallback}";
    try {{
        var saved = localStorage.getItem("grizzly-lang");
        var wanted = saved ? [saved] : (navigator.languages || [navigator.language || ""]);
        for (var i = 0; i < wanted.length; i++) {{
            var code = String(wanted[i]).toLowerCase().split("-")[0];
            if (langs.indexOf(code) !== -1) {{ lang = code; break; }}
        }}
    }} catch (e) {{}}
    location.replace(lang + "/index.html");
}})();
</script>
<noscript><meta http-equiv="refresh" content="0; url={fallback}/index.html"></noscript>
</head>
<body>
<p>{links}</p>
</body>
</html>
"""


REDIRECT_PAGE = """<!DOCTYPE html>
<html>
<head>
<meta charset="utf-8">
<title>Grizzly</title>
<meta http-equiv="refresh" content="0; url={target}">
<link rel="canonical" href="{target}">
<script>location.replace("{target}" + location.search + location.hash);</script>
</head>
<body>
<p><a href="{target}">{target}</a></p>
</body>
</html>
"""


def page_names() -> dict[str, dict[str, str]]:
    """Language -> source page name -> published page name.

    A page without a name for a language takes its English name; a page
    without an English name keeps the source name.
    """
    table = tomllib.loads(PAGES.read_text(encoding="utf-8")) if PAGES.exists() else {}
    sources = sorted(
        page.stem for page in (DOCS / "src").glob("*.md") if page.name != "SUMMARY.md"
    )
    for unknown in sorted(set(table) - set(sources)):
        print(f"warning: {PAGES.name} names [{unknown}], which is not a page in src/")
    names: dict[str, dict[str, str]] = {}
    for lang in LANGUAGES:
        names[lang] = {}
        for source in sources:
            entry = table.get(source, {})
            name = entry.get(lang) or entry.get(FALLBACK) or source
            if not re.fullmatch(r"[a-z0-9]+(?:-[a-z0-9]+)*", name):
                sys.exit(f"error: {PAGES.name}: [{source}] {lang} = {name!r} is not a plain file name")
            if lang not in entry:
                print(f"warning: {PAGES.name} has no {lang} name for [{source}]; using {name}")
            names[lang][source] = name
        published = list(names[lang].values())
        if len(set(published)) != len(published) or "index" in published or "print" in published:
            sys.exit(f"error: {PAGES.name}: two pages share a {lang} name")
    return names


def rename_pages(
    site: Path, names: dict[str, str], every: dict[str, dict[str, str]]
) -> None:
    """Give the pages of one language their published names.

    Renames each page, fixes every link to it (pages, sidebar, search index)
    and leaves at the source name a page that redirects to the new one. The
    language selector gets the names of every language.
    """
    moves = {source: name for source, name in names.items() if source != name}
    if moves:
        link = re.compile(
            r"(?<![\w.-])(" + "|".join(map(re.escape, moves)) + r")\.html(?=[#\"'?\\)\s]|$)"
        )
        for path in site.iterdir():
            if path.suffix not in (".html", ".js") or not path.is_file():
                continue
            text = path.read_text(encoding="utf-8")
            fixed = link.sub(lambda m: moves[m.group(1)] + ".html", text)
            if fixed != text:
                path.write_text(fixed, encoding="utf-8")
        for source, name in moves.items():
            (site / f"{source}.html").replace(site / f"{name}.html")
            (site / f"{source}.html").write_text(
                REDIRECT_PAGE.format(target=f"{name}.html"), encoding="utf-8"
            )
    for selector in (site / "theme").glob("lang-*.js"):
        text = selector.read_text(encoding="utf-8")
        selector.write_text(
            text.replace("var PAGES = {};", "var PAGES = " + json.dumps(every) + ";"),
            encoding="utf-8",
        )


def book_sources(lang: str, into: Path) -> Path:
    """A copy of docs/ whose program output is in `lang` (code_i18n.py).

    The prose and the strings inside programs are translated by mdbook-gettext
    from the catalog; the copy only changes the output blocks, which the
    catalog does not hold. The source language is built from docs/ itself.
    """
    if lang == SOURCE:
        return DOCS
    copy = into / lang
    shutil.copytree(
        DOCS, copy, ignore=shutil.ignore_patterns("site", "book", "__pycache__", "tools")
    )
    catalog = polib.pofile(str(copy / "po" / f"{lang}.po"), wrapwidth=0)
    strings = code_i18n.literal_map(catalog)
    lines = code_i18n.load_lines(lang)
    # Strings quoted in the prose, like `"Olá, mundo!"`, follow the programs.
    for entry in catalog:
        if entry.msgstr and code_i18n.literal_content(entry.msgid) is None:
            entry.msgstr = code_i18n.rewrite_inline(entry.msgstr, strings)
    catalog.save()
    for page in (copy / "src").glob("*.md"):
        text = page.read_text(encoding="utf-8")
        page.write_text(code_i18n.rewrite_markdown(text, strings, lines), encoding="utf-8")
    return copy


def build_one(lang: str, dest: Path, root: Path, output: str | None = None) -> None:
    meta = LANGUAGES[lang]
    env = {
        "MDBOOK_BOOK__LANGUAGE": meta["code"],
        "MDBOOK_BOOK__TITLE": meta["title"],
        "MDBOOK_BOOK__DESCRIPTION": meta["description"],
    }
    if output is not None:
        env["MDBOOK_OUTPUT"] = output
    run_mdbook(["build", "-d", str(dest)], env, cwd=root)


def build() -> int:
    if OUT_DIR.exists():
        shutil.rmtree(OUT_DIR)
    with tempfile.TemporaryDirectory() as tmp:
        for lang in LANGUAGES:
            print(f"building {lang}")
            build_one(lang, OUT_DIR / lang, book_sources(lang, Path(tmp)))
    names = page_names()
    for lang in LANGUAGES:
        rename_pages(OUT_DIR / lang, names[lang], names)
    links = " · ".join(
        f'<a href="{lang}/index.html">{meta["title"]}</a>' for lang, meta in LANGUAGES.items()
    )
    (OUT_DIR / "index.html").write_text(
        REDIRECT.format(fallback=FALLBACK, langs=json.dumps(list(LANGUAGES)), links=links),
        encoding="utf-8",
    )
    (OUT_DIR / ".nojekyll").write_text("", encoding="utf-8")
    print("building spec")
    subprocess.run([sys.executable, str(DOCS / "tools" / "spec.py"), "build"], check=True)
    print(f"book written to {OUT_DIR}")
    return 0


def cases(check: bool) -> int:
    """The book's programs in every language, as acceptance cases.

    Builds each translated book as Markdown and runs extract_cases.py on it,
    so tests/book-<lang>/ holds the translated programs with the output the
    translated book shows. The suite runs them like tests/book/.
    """
    failed = 0
    with tempfile.TemporaryDirectory() as tmp:
        for lang in TARGETS:
            root = book_sources(lang, Path(tmp))
            markdown = Path(tmp) / f"markdown-{lang}"
            build_one(lang, markdown, root, output='{"markdown": {}}')
            command = [sys.executable, str(Path(__file__).with_name("extract_cases.py"))]
            command += ["--lang", lang, "--src", str(markdown)] + (["--check"] if check else [])
            failed |= subprocess.run(command, check=False).returncode
    return 1 if failed else 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    sync_parser = commands.add_parser("sync", help="update and translate the catalogs")
    sync_parser.add_argument(
        "--check", action="store_true", help="only report what is missing; change nothing"
    )
    sync_parser.add_argument(
        "--no-translate", action="store_true", help="update the catalogs without translating"
    )
    commands.add_parser("build", help="build every language")
    cases_parser = commands.add_parser(
        "cases", help="write the book's programs of every language into tests/book-<lang>/"
    )
    cases_parser.add_argument("--check", action="store_true", help="only check; change nothing")
    commands.add_parser("all", help="sync, then build")
    args = parser.parse_args()

    if args.command == "sync":
        return sync(args.check, not args.no_translate)
    if args.command == "build":
        return build()
    if args.command == "cases":
        return cases(args.check)
    return sync(False, True) or build()


if __name__ == "__main__":
    sys.exit(main())
