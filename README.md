# grizzly
Programming Language

## The book

The language is described in a book written with [mdBook](https://rust-lang.github.io/mdBook/), in `docs/`. It is written in Portuguese (`docs/src`) and published in Portuguese, English, French and Spanish. The translations are kept in `docs/po`, one catalog per language, and are produced by machine translation.

To build it you need `mdbook`, `mdbook-i18n-helpers` and Python:

```
cargo install mdbook mdbook-i18n-helpers
pip install -r docs/tools/requirements.txt
```

| Command | What it does |
| --- | --- |
| `python docs/tools/book.py sync` | Translates the Portuguese text that is new or has changed |
| `python docs/tools/book.py build` | Builds the four languages into `docs/site/` |
| `python docs/tools/book.py all` | Does both |
| `python docs/tools/check_grammar.py` | Parses every code block of the book with the grammar in `docs/grammar/grizzly.lark` |

Edit only the Portuguese text. A translation can be corrected by hand in its `.po` file, and the correction is kept as long as the Portuguese sentence does not change. Terms listed in `docs/po/glossary.txt` are never translated.
