#!/bin/sh
# Tests install.sh against a local release, in a throwaway HOME.
#   installer/test/install-sh.sh <release folder> <tag>
# Expects target/release to hold the binaries the release was packaged from.
set -eu
RELEASES="$(cd "$1" && pwd)"
TAG="$2"
ROOT="$(pwd)"
INSTALL="$ROOT/install.sh"

fail() {
    printf 'FAIL: %s\n' "$*" >&2
    exit 1
}
step() { printf '\n== %s\n' "$*"; }

T_HOME="$(mktemp -d)"
trap 'rm -rf "${T_HOME:?}"' EXIT
run() { env HOME="$T_HOME" SHELL=/bin/bash GRIZZLY_DOWNLOAD_URL="$RELEASES" "$@"; }
WANT="$("$ROOT/target/release/grizzly" --version)"

step "install"
run sh "$INSTALL" --version "$TAG"
[ -x "$T_HOME/.grizzly/bin/grizzly" ] || fail "grizzly not installed"
[ -x "$T_HOME/.grizzly/bin/grz" ] || fail "grz not installed"
# shellcheck disable=SC2016 # expanded by the new shell
got="$(env -i HOME="$T_HOME" PATH=/usr/bin:/bin sh -c '. "$HOME/.profile"; grizzly --version')"
[ "$got" = "$WANT" ] || fail "a new login shell runs '$got', expected '$WANT'"
# shellcheck disable=SC2016
got="$(env -i HOME="$T_HOME" PATH=/usr/bin:/bin bash -c '. "$HOME/.bashrc"; grz --version')"
[ "$got" = "$WANT" ] || fail "bash does not find grz"

step "install again: no duplicate PATH line"
run sh "$INSTALL" --version "$TAG"
n="$(grep -c 'grizzly installer' "$T_HOME/.profile")"
[ "$n" = 1 ] || fail ".profile has $n Grizzly lines"
n="$(grep -c 'grizzly installer' "$T_HOME/.bashrc")"
[ "$n" = 1 ] || fail ".bashrc has $n Grizzly lines"

step "version without v"
run sh "$INSTALL" --version "${TAG#v}" >/dev/null

step "uninstall"
echo "export KEEP=1" >>"$T_HOME/.profile"
run sh "$INSTALL" --uninstall
[ ! -e "$T_HOME/.grizzly" ] || fail "$T_HOME/.grizzly is still there"
! grep -q 'grizzly installer' "$T_HOME/.profile" || fail ".profile still has the Grizzly line"
grep -q 'export KEEP=1' "$T_HOME/.profile" || fail "uninstall removed a line it did not add"

step "--no-modify-path and --prefix"
rm -f "$T_HOME/.profile" "$T_HOME/.bashrc"
run sh "$INSTALL" --version "$TAG" --no-modify-path --prefix "$T_HOME/opt/grz"
[ -x "$T_HOME/opt/grz/bin/grizzly" ] || fail "not installed in the prefix"
[ ! -e "$T_HOME/.profile" ] || fail "--no-modify-path wrote .profile"
run sh "$INSTALL" --uninstall --prefix "$T_HOME/opt/grz"
[ ! -e "$T_HOME/opt/grz" ] || fail "prefix not removed"

step "uninstall keeps a folder with other files"
mkdir -p "$T_HOME/shared"
echo keep >"$T_HOME/shared/other.txt"
run sh "$INSTALL" --version "$TAG" --no-modify-path --prefix "$T_HOME/shared"
run sh "$INSTALL" --uninstall --prefix "$T_HOME/shared" 2>/dev/null
[ -f "$T_HOME/shared/other.txt" ] || fail "uninstall removed a file it did not write"
[ ! -e "$T_HOME/shared/bin/grizzly" ] || fail "grizzly left behind"

step "altered archive is refused and nothing is installed"
BAD="$(mktemp -d)"
cp -R "$RELEASES/$TAG" "$BAD/$TAG"
archive="$(cd "$BAD/$TAG" && ls grizzly-*.tar.gz)"
printf 'x' >>"$BAD/$TAG/$archive"
if env HOME="$T_HOME" GRIZZLY_DOWNLOAD_URL="$BAD" sh "$INSTALL" --version "$TAG" 2>"$BAD/err"; then
    fail "an altered archive was installed"
fi
grep -q 'does not match SHA256SUMS' "$BAD/err" || fail "unexpected error: $(cat "$BAD/err")"
[ ! -e "$T_HOME/.grizzly" ] || fail "something was installed"

step "missing release"
if run sh "$INSTALL" --version v9.9.9 2>/dev/null; then fail "a missing release installed"; fi
rm -rf "${BAD:?}"

printf '\nall install.sh tests passed\n'
