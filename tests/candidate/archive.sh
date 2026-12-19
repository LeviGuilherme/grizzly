#!/bin/sh
# Checks a release archive the way a user would unpack it (MT-REL-001).
#   tests/candidate/archive.sh <tag> <target> <assets folder>
# The checksum matches SHA256SUMS, the folder holds the binaries and the
# license files, both binaries print the version without the -rc suffix, and
# SHA256SUMS lists the Clang toolchains of Linux and macOS.
set -eu
TAG="$1"
TARGET="$2"
ASSETS="$(cd "$3" && pwd)"
VERSION="${TAG#v}"
VERSION="${VERSION%%-rc*}"
NAME="grizzly-$TAG-$TARGET"
EXE=""
ARCHIVE="$NAME.tar.gz"
case "$TARGET" in *windows) EXE=".exe"; ARCHIVE="$NAME.zip" ;; esac

fail() {
    echo "FAIL: $*" >&2
    exit 1
}

cd "$ASSETS"
[ -f "$ARCHIVE" ] || fail "no $ARCHIVE among the assets"
echo "\$ sha256sum -c SHA256SUMS --ignore-missing"
if command -v sha256sum >/dev/null 2>&1; then
    CHECKED="$(sha256sum -c SHA256SUMS --ignore-missing | tr -d '\r')"
else
    CHECKED="$(shasum -a 256 -c SHA256SUMS --ignore-missing)"
fi
echo "$CHECKED"
echo "$CHECKED" | grep -q "^$ARCHIVE: OK" || fail "the checksum of $ARCHIVE does not match"
for t in x86_64-linux aarch64-macos; do
    grep -q " grizzly-toolchain-.*-$t\.tar\.xz$" SHA256SUMS || fail "SHA256SUMS lists no toolchain for $t"
done

WORK="$(mktemp -d)"
case "$ARCHIVE" in
    *.zip)
        if command -v unzip >/dev/null 2>&1; then
            (cd "$WORK" && unzip -q "$ASSETS/$ARCHIVE")
        else
            # Windows: Explorer's "Extract All", as PowerShell does it.
            powershell -NoProfile -Command "Expand-Archive -LiteralPath '$(cygpath -w "$ASSETS/$ARCHIVE")' -DestinationPath '$(cygpath -w "$WORK")'"
        fi
        ;;
    *) tar -xzf "$ARCHIVE" -C "$WORK" ;;
esac
cd "$WORK/$NAME"
echo "\$ ls"
ls
for f in "grizzly$EXE" "grz$EXE" README.md LICENSE LICENSE-RUNTIME NOTICE; do
    [ -f "$f" ] || fail "$f is not in the archive"
done
for b in grizzly grz; do
    first="$("./$b$EXE" --version | tr -d '\r' | sed -n 1p)"
    echo "\$ ./$b$EXE --version"
    echo "$first"
    [ "$first" = "grizzly $VERSION" ] || fail "./$b$EXE --version printed \`$first\`, expected \`grizzly $VERSION\`"
done
rm -rf "$WORK"
echo "ok"
