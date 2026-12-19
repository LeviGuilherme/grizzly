#!/bin/sh
# Installs a candidate with the one-line command of the README, the way a user
# would, and checks what the user would see (MT-INST-003, 006, 007, 008).
#   tests/candidate/install-unix.sh <tag> [options]
# Options:
#   --assets <folder>   The release's assets, served over a local HTTP server
#                       (a commit packaged by package.yml); without it the
#                       assets come from $GRIZZLY_DOWNLOAD_URL when it is
#                       set, else from the release page on GitHub.
#   --answer-yes        Answer Enter to every question of the installer, in a
#                       terminal made with `script`.
#   --with-c-compiler   Give the installer the answer in advance, without a
#                       terminal: install what the C compiler needs.
#   --no-toolchain      The target has no Clang of the release (Windows
#                       shells): the C compiler is the one the shell has.
#   --uninstall         Uninstall at the end and check nothing is left.
# Needs HOME to be a fresh folder; writes the installer's output to
# $HOME/install.log.
set -eu

TAG="$1"
shift
ASSETS=""
ANSWER_YES=""
INSTALLER_ARGS=""
TOOLCHAIN=yes
UNINSTALL=""
while [ $# -gt 0 ]; do
    case "$1" in
        --assets) ASSETS="$2"; shift ;;
        --answer-yes) ANSWER_YES=yes ;;
        --with-c-compiler) INSTALLER_ARGS="--with-c-compiler" ;;
        --no-toolchain) TOOLCHAIN="" ;;
        --uninstall) UNINSTALL=yes ;;
        *) echo "unknown option $1" >&2; exit 2 ;;
    esac
    shift
done

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
VERSION="${TAG#v}"
VERSION="${VERSION%%-rc*}"
PORT=8765
LOG="$HOME/install.log"

fail() {
    echo "FAIL: $*" >&2
    exit 1
}

if [ -n "$ASSETS" ]; then
    # The layout the release page has: <base>/<tag>/<asset>.
    SERVED="$(mktemp -d)"
    mkdir -p "$SERVED/$TAG"
    cp "$ASSETS"/* "$SERVED/$TAG/"
    PYTHON="$(command -v python3 || command -v python)"
    "$PYTHON" -m http.server "$PORT" --bind 127.0.0.1 --directory "$SERVED" >/dev/null 2>&1 &
    SERVER=$!
    trap 'kill "$SERVER" 2>/dev/null || true' EXIT
    for _ in $(seq 1 30); do
        curl -fsS -o /dev/null "http://127.0.0.1:$PORT/$TAG/install.sh" && break
        sleep 1
    done
    export GRIZZLY_DOWNLOAD_URL="http://127.0.0.1:$PORT"
    URL="$GRIZZLY_DOWNLOAD_URL/$TAG/install.sh"
elif [ -n "${GRIZZLY_DOWNLOAD_URL:-}" ]; then
    URL="$GRIZZLY_DOWNLOAD_URL/$TAG/install.sh"
else
    URL="https://github.com/LeviGuilherme/grizzly/releases/download/$TAG/install.sh"
fi

COMMAND="curl -fsSL $URL | sh -s -- --version $TAG $INSTALLER_ARGS"
echo "\$ $COMMAND"
if [ -n "$ANSWER_YES" ] && ! command -v script >/dev/null 2>&1; then
    echo "no \`script\` here to give the installer a terminal; it runs without one"
    ANSWER_YES=""
fi
if [ -n "$ANSWER_YES" ]; then
    # The installer reads its answers from /dev/tty; `script` gives it one,
    # fed with empty lines (Enter).
    if [ "$(uname -s)" = Darwin ]; then
        yes '' | script -q /dev/null sh -c "$COMMAND" >"$LOG" 2>&1 || true
    else
        yes '' | script -qec "$COMMAND" /dev/null >"$LOG" 2>&1 || true
    fi
else
    sh -c "$COMMAND" >"$LOG" 2>&1 || true
fi
tr -d '\r' <"$LOG" >"$LOG.txt"
cat "$LOG.txt"

grep -q "checksum verified" "$LOG.txt" || fail "the installer did not print \`checksum verified\`"
grep -q "installed grizzly $VERSION" "$LOG.txt" || grep -q "installed .*$VERSION" "$LOG.txt" ||
    fail "the installer did not print the installed version $VERSION"
if [ -n "$TOOLCHAIN" ]; then
    CLANG_VERSION="$(sed -n "s|.*installed Clang \([^ ]*\) in $HOME/.grizzly/toolchain.*|\1|p" "$LOG.txt" | head -1)"
    [ -n "$CLANG_VERSION" ] || fail "the installer did not print \`installed Clang <version> in $HOME/.grizzly/toolchain\`"
fi

# A new terminal: the environment file the installer wrote.
# shellcheck disable=SC1091 # written by the installer
. "$HOME/.grizzly/env"
echo "\$ grizzly --version"
grizzly --version | tr -d '\r' | tee "$HOME/version.txt"
[ "$(head -1 "$HOME/version.txt")" = "grizzly $VERSION" ] || fail "grizzly --version does not print \`grizzly $VERSION\` first"
if [ -n "$TOOLCHAIN" ]; then
    sed -n 2p "$HOME/version.txt" | grep -q "C compiler:.*\.grizzly/toolchain/bin/clang" ||
        fail "the second line of --version does not name the installation's Clang"
    grep -q "clang version $CLANG_VERSION" "$HOME/version.txt" ||
        fail "--version does not show \`clang version $CLANG_VERSION\`"
fi
echo "\$ grz --version"
[ "$(grz --version | tr -d '\r' | sed -n 1p)" = "grizzly $VERSION" ] || fail "grz --version does not print \`grizzly $VERSION\`"

# The program of Chapter 1 of the book.
sed '/^\/\//d' "$ROOT/tests/book/pass/ch01-01.grz" | sed '/./,$!d' >"$HOME/hello.grz"
echo "\$ grizzly run hello.grz"
OUT="$(cd "$HOME" && grizzly run hello.grz | tr -d '\r')"
echo "$OUT"
[ "$OUT" = "Olá, mundo!" ] || fail "the program printed \`$OUT\`, expected \`Olá, mundo!\`"

if [ -n "$TOOLCHAIN" ]; then
    # Only the C compiler of the installation is supported (ADR-0021).
    echo "\$ CC=clang-none grizzly run hello.grz"
    if CC_OUT="$(cd "$HOME" && CC=clang-none grizzly run hello.grz 2>&1)"; then
        fail "grizzly ran with CC=clang-none"
    fi
    echo "$CC_OUT"
    echo "$CC_OUT" | grep -q "warning: CC is set; only the C compiler of the installation is supported" ||
        fail "no warning about CC"
fi

if [ -n "$UNINSTALL" ]; then
    echo "\$ curl -fsSL $URL | sh -s -- --uninstall"
    curl -fsSL "$URL" | sh -s -- --uninstall
    [ ! -e "$HOME/.grizzly" ] || fail "$HOME/.grizzly is still there after the uninstall"
fi
echo "ok"
