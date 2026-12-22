"""Checks a released VS Code extension (MT-EDIT-001).

    python tests/candidate/vsix_checks.py <grizzly-<tag>.vsix> --version <X.Y.Z>

Unpacks the .vsix and checks that its manifest declares the language Grizzly
for .grz files with its icons, the extension's icon and version, the line
comment `//` and the closing pairs of quotes and parentheses, and that it
starts the language server (its `main`, the `grizzly.path` setting and the
client library inside the .vsix) and formats .grz files on save; then tokenizes
the samples of editors/test with the grammar inside the .vsix and compares
the scopes with the snapshots (editors/test/run.mjs, which needs `npm ci` in
editors/vscode). Exits 1 with what differed.
"""

import argparse
import json
import os
import subprocess
import sys
import tempfile
import zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
RUNNER = os.path.join(ROOT, "editors", "test", "run.mjs")


class CheckFailed(Exception):
    pass


def expect(condition, message):
    if not condition:
        raise CheckFailed(message)


def read_json(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def check_manifest(ext, version):
    manifest = read_json(os.path.join(ext, "package.json"))
    expect(manifest.get("version") == version, f"the extension's version is {manifest.get('version')}, expected {version}")
    icon = manifest.get("icon")
    expect(icon and os.path.isfile(os.path.join(ext, icon)), "the extension has no icon")
    languages = manifest.get("contributes", {}).get("languages", [])
    grizzly = next((lang for lang in languages if lang.get("id") == "grizzly"), None)
    expect(grizzly is not None, "no language `grizzly`")
    expect(".grz" in grizzly.get("extensions", []), "the language does not claim .grz files")
    expect("Grizzly" in grizzly.get("aliases", []), "the language is not named Grizzly")
    for theme in ("light", "dark"):
        file_icon = grizzly.get("icon", {}).get(theme)
        expect(file_icon and os.path.isfile(os.path.join(ext, file_icon)), f"no {theme} file icon")
    config = read_json(os.path.join(ext, grizzly["configuration"]))
    expect(config.get("comments", {}).get("lineComment") == "//", "the line comment is not //")
    opens = {pair.get("open") for pair in config.get("autoClosingPairs", [])}
    for opener in ('"', "(", "{"):
        expect(opener in opens, f"`{opener}` does not close on its own")
    main = manifest.get("main")
    expect(main and os.path.isfile(os.path.join(ext, main)), "the extension has no `main` to start the server")
    expect("onLanguage:grizzly" in manifest.get("activationEvents", []), "the extension does not start with .grz files")
    settings = manifest.get("contributes", {}).get("configuration", {}).get("properties", {})
    expect("grizzly.path" in settings, "no `grizzly.path` setting")
    defaults = manifest.get("contributes", {}).get("configurationDefaults", {}).get("[grizzly]", {})
    expect(defaults.get("editor.formatOnSave") is True, "a .grz file is not formatted on save")
    extension_id = f"{manifest.get('publisher')}.{manifest.get('name')}"
    expect(defaults.get("editor.defaultFormatter") == extension_id, "the extension is not the default formatter of .grz files")
    expect(os.path.isdir(os.path.join(ext, "node_modules", "vscode-languageclient")), "the client library is not in the .vsix")
    grammars = manifest.get("contributes", {}).get("grammars", [])
    grammar = next((g for g in grammars if g.get("language") == "grizzly"), None)
    expect(grammar is not None, "no grammar for the language")
    path = os.path.join(ext, grammar["path"])
    expect(os.path.isfile(path), f"the grammar {grammar['path']} is not in the .vsix")
    return path


def check_scopes(grammar):
    env = dict(os.environ, GRIZZLY_GRAMMAR=grammar)
    proc = subprocess.run(["node", RUNNER], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, encoding="utf-8", errors="replace")
    print(proc.stdout.rstrip())
    expect(proc.returncode == 0, "the grammar of the .vsix does not give the snapshots' scopes")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("vsix")
    parser.add_argument("--version", required=True)
    args = parser.parse_args(argv)
    with tempfile.TemporaryDirectory() as work:
        try:
            with zipfile.ZipFile(args.vsix) as z:
                z.extractall(work)
            ext = os.path.join(work, "extension")
            grammar = check_manifest(ext, args.version)
            check_scopes(grammar)
        except (CheckFailed, zipfile.BadZipFile, OSError, KeyError, ValueError) as e:
            print(f"FAIL: {e}")
            return 1
    print("ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
