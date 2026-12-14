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
# MSYS2, Git Bash and Cygwin install the Windows build.
EXE=""
EXT=".tar.gz"
case "$(uname -s)" in MINGW* | MSYS* | CYGWIN*)
    EXE=".exe"
    EXT=".zip"
    ;;
esac
WANT="$("$ROOT/target/release/grizzly$EXE" --version | head -n 1)"

step "install"
run sh "$INSTALL" --version "$TAG"
[ -x "$T_HOME/.grizzly/bin/grizzly$EXE" ] || fail "grizzly not installed"
[ -x "$T_HOME/.grizzly/bin/grz$EXE" ] || fail "grz not installed"
# shellcheck disable=SC2016 # expanded by the new shell
got="$(env -i HOME="$T_HOME" PATH=/usr/bin:/bin sh -c '. "$HOME/.profile"; grizzly --version | head -n 1')"
[ "$got" = "$WANT" ] || fail "a new login shell runs '$got', expected '$WANT'"
# shellcheck disable=SC2016
got="$(env -i HOME="$T_HOME" PATH=/usr/bin:/bin bash -c '. "$HOME/.bashrc"; grz --version | head -n 1')"
[ "$got" = "$WANT" ] || fail "bash does not find grz"

TC=""
if [ -z "$EXE" ]; then
    TC="$T_HOME/.grizzly/toolchain"
    [ -x "$TC/bin/clang" ] || fail "the toolchain's clang is not installed"
    [ -f "$TC/.grizzly-toolchain" ] || fail "the toolchain has no marker"
    [ ! -e "$T_HOME/.grizzly/toolchain.new" ] || fail "toolchain.new was left behind"
fi

step "install again: no duplicate PATH line"
run sh "$INSTALL" --version "$TAG"
n="$(grep -c 'grizzly installer' "$T_HOME/.profile")"
[ "$n" = 1 ] || fail ".profile has $n Grizzly lines"
n="$(grep -c 'grizzly installer' "$T_HOME/.bashrc")"
[ "$n" = 1 ] || fail ".bashrc has $n Grizzly lines"

if [ -n "$TC" ]; then
    step "the same toolchain is not downloaded again"
    SAME="$(mktemp -d)"
    cp -R "$RELEASES/$TAG" "$SAME/$TAG"
    rm -f "$SAME/$TAG"/grizzly-toolchain-*
    echo keep >"$TC/kept"
    env HOME="$T_HOME" GRIZZLY_DOWNLOAD_URL="$SAME" sh "$INSTALL" --version "$TAG" >/dev/null ||
        fail "the toolchain was downloaded again"
    [ -f "$TC/kept" ] || fail "the toolchain was replaced"
    rm -rf "${SAME:?}"

    step "a release without a toolchain still installs"
    OLD="$(mktemp -d)"
    cp -R "$RELEASES/$TAG" "$OLD/$TAG"
    rm -f "$OLD/$TAG"/grizzly-toolchain-*
    grep -v grizzly-toolchain- "$RELEASES/$TAG/SHA256SUMS" >"$OLD/$TAG/SHA256SUMS"
    env HOME="$T_HOME/old" GRIZZLY_DOWNLOAD_URL="$OLD" sh "$INSTALL" --version "$TAG" --no-modify-path --no-c-compiler 2>"$OLD/err" >/dev/null ||
        fail "a release without a toolchain was refused: $(cat "$OLD/err")"
    grep -q 'brings no Clang of its own' "$OLD/err" || fail "no warning: $(cat "$OLD/err")"
    [ ! -e "$T_HOME/old/.grizzly/toolchain" ] || fail "a toolchain appeared"
    rm -rf "${OLD:?}" "${T_HOME:?}/old"

    step "a new toolchain replaces the old one"
    echo 0.0.0 >"$TC/.grizzly-toolchain"
    run sh "$INSTALL" --version "$TAG" >/dev/null
    [ ! -e "$TC/kept" ] || fail "the old toolchain was kept"
    [ "$(cat "$TC/.grizzly-toolchain")" != 0.0.0 ] || fail "the marker was not updated"

    step "an altered toolchain is refused and the old one stays"
    BAD="$(mktemp -d)"
    cp -R "$RELEASES/$TAG" "$BAD/$TAG"
    tc_archive="$(cd "$BAD/$TAG" && ls grizzly-toolchain-*)"
    printf 'x' >>"$BAD/$TAG/$tc_archive"
    echo 0.0.0 >"$TC/.grizzly-toolchain"
    if env HOME="$T_HOME" GRIZZLY_DOWNLOAD_URL="$BAD" sh "$INSTALL" --version "$TAG" 2>"$BAD/err" >/dev/null; then
        fail "an altered toolchain was installed"
    fi
    grep -q 'does not match SHA256SUMS' "$BAD/err" || fail "unexpected error: $(cat "$BAD/err")"
    [ "$(cat "$TC/.grizzly-toolchain")" = 0.0.0 ] || fail "the old toolchain was replaced"
    rm -rf "${BAD:?}"
    run sh "$INSTALL" --version "$TAG" >/dev/null

    step "a toolchain folder the installer did not write is kept"
    rm -f "$TC/.grizzly-toolchain"
    if run sh "$INSTALL" --version "$TAG" >/dev/null 2>&1; then
        fail "a foreign toolchain folder was replaced"
    fi
    [ -x "$TC/bin/clang" ] || fail "a foreign toolchain folder was removed"
    rm -rf "${TC:?}"
    run sh "$INSTALL" --version "$TAG" >/dev/null
fi

step "version without v"
run sh "$INSTALL" --version "${TAG#v}" >/dev/null

step "uninstall"
echo "export KEEP=1" >>"$T_HOME/.profile"
run sh "$INSTALL" --uninstall
[ ! -e "$T_HOME/.grizzly" ] || fail "$T_HOME/.grizzly is still there: $(ls -A "$T_HOME/.grizzly")"
! grep -q 'grizzly installer' "$T_HOME/.profile" || fail ".profile still has the Grizzly line"
grep -q 'export KEEP=1' "$T_HOME/.profile" || fail "uninstall removed a line it did not add"

step "--no-modify-path and --prefix"
rm -f "$T_HOME/.profile" "$T_HOME/.bashrc"
run sh "$INSTALL" --version "$TAG" --no-modify-path --prefix "$T_HOME/opt/grz"
[ -x "$T_HOME/opt/grz/bin/grizzly$EXE" ] || fail "not installed in the prefix"
[ ! -e "$T_HOME/.profile" ] || fail "--no-modify-path wrote .profile"
run sh "$INSTALL" --uninstall --prefix "$T_HOME/opt/grz"
[ ! -e "$T_HOME/opt/grz" ] || fail "prefix not removed"

step "uninstall keeps a folder with other files"
mkdir -p "$T_HOME/shared"
echo keep >"$T_HOME/shared/other.txt"
run sh "$INSTALL" --version "$TAG" --no-modify-path --prefix "$T_HOME/shared"
run sh "$INSTALL" --uninstall --prefix "$T_HOME/shared" 2>/dev/null
[ -f "$T_HOME/shared/other.txt" ] || fail "uninstall removed a file it did not write"
[ ! -e "$T_HOME/shared/bin/grizzly$EXE" ] || fail "grizzly left behind"

step "altered archive is refused and nothing is installed"
BAD="$(mktemp -d)"
cp -R "$RELEASES/$TAG" "$BAD/$TAG"
archive="$(cd "$BAD/$TAG" && ls grizzly-*"$EXT")"
printf 'x' >>"$BAD/$TAG/$archive"
if env HOME="$T_HOME" GRIZZLY_DOWNLOAD_URL="$BAD" sh "$INSTALL" --version "$TAG" 2>"$BAD/err"; then
    fail "an altered archive was installed"
fi
grep -q 'does not match SHA256SUMS' "$BAD/err" || fail "unexpected error: $(cat "$BAD/err")"
[ ! -e "$T_HOME/.grizzly" ] || fail "something was installed"

step "missing release"
if run sh "$INSTALL" --version v9.9.9 2>/dev/null; then fail "a missing release installed"; fi
rm -rf "${BAD:?}"

# A PATH with only the tools install.sh needs, and a fake package manager (or
# xcode-select) that records its call. On Linux the stand-in Clang cannot
# build until the fake package manager creates FAKE_LIBC; in the Windows
# shells there is no C compiler until it puts a fake clang in place.
FAKE="$(mktemp -d)"
for tool in sh cat grep sed awk tar gzip mktemp cp mv rm chmod mkdir rmdir uname \
    basename dirname cut tr tail head env pwd id touch sha256sum shasum sysctl cygpath xz; do
    # A small script rather than a link, so a tool that is itself a wrapper
    # still sees its own name.
    p="$(command -v "$tool" 2>/dev/null)" || continue
    printf '#!/bin/sh\nexec "%s" "$@"\n' "$p" >"$FAKE/$tool"
    chmod +x "$FAKE/$tool"
done
cat >"$FAKE/sudo" <<'FAKE_SUDO'
#!/bin/sh
echo "sudo $*" >>"$FAKE_LOG"
exec "$@"
FAKE_SUDO
# On macOS: softwareupdate lists the command line tools only while Apple's
# marker file exists, and xcode-select -p says they are not installed yet.
# On Windows, without pacman, install.sh offers winget. unzip is left out of
# the PATH, so these runs unpack with Windows' own tar.exe.
case "$(uname -s)" in
    Darwin) FAKE_PM=softwareupdate ;;
    MINGW* | MSYS* | CYGWIN*) FAKE_PM=winget ;;
    *) FAKE_PM=apt-get ;;
esac
cat >"$FAKE/$FAKE_PM" <<FAKE_PM_SCRIPT
#!/bin/sh
if [ "\$1" = -l ]; then
    [ -e /tmp/.com.apple.dt.CommandLineTools.installondemand.in-progress ] || exit 0
    printf 'Software Update found the following new or updated software:\n* Label: Command Line Tools for Xcode-99.0\n\tTitle: Command Line Tools for Xcode, Version: 99.0\n'
    exit 0
fi
echo "$FAKE_PM \$*" >>"\$FAKE_LOG"
touch "$FAKE/libc"
printf '#!/bin/sh\nexit 0\n' >"$FAKE/clang"
chmod +x "$FAKE/clang"
FAKE_PM_SCRIPT
# shellcheck disable=SC2016 # expanded by the fake when it runs
printf '#!/bin/sh\n[ "$1" = -p ] && exit 2\necho "xcode-select $*" >>"$FAKE_LOG"\n' >"$FAKE/xcode-select"
chmod +x "$FAKE/sudo" "$FAKE/$FAKE_PM" "$FAKE/xcode-select"
export FAKE_LOG="$FAKE/calls.log" FAKE_LIBC="$FAKE/libc"
bare() { env -u CC -u MINGW_PACKAGE_PREFIX HOME="$T_HOME" PATH="$FAKE" GRIZZLY_DOWNLOAD_URL="$RELEASES" "$@" </dev/null; }

step "no C compiler, no terminal: only the command is printed"
bare sh "$INSTALL" --version "$TAG" --no-modify-path 2>"$FAKE/err" >/dev/null || fail "install failed: $(cat "$FAKE/err")"
[ ! -e "$FAKE_LOG" ] || fail "something was installed without an answer: $(cat "$FAKE_LOG")"
case "$FAKE_PM" in
    apt-get) hint="install it with: .*apt-get install -y libc6-dev" ;;
    winget) hint="install it with: winget install -e --id MartinStorsjo.LLVM-MinGW.UCRT" ;;
    *) hint="xcode-select --install" ;;
esac
grep -q "$hint" "$FAKE/err" || fail "the command was not printed: $(cat "$FAKE/err")"

step "--no-c-compiler: not even offered"
bare sh "$INSTALL" --version "$TAG" --no-modify-path --no-c-compiler 2>/dev/null >/dev/null
[ ! -e "$FAKE_LOG" ] || fail "--no-c-compiler installed something"

step "--with-c-compiler: what the C compiler needs is installed"
bare sh "$INSTALL" --version "$TAG" --no-modify-path --with-c-compiler >"$FAKE/out" 2>&1 ||
    fail "install failed: $(cat "$FAKE/out")"
case "$FAKE_PM" in
    apt-get)
        if [ "$(id -u)" = 0 ]; then want="apt-get install -y libc6-dev"; else want="sudo apt-get install -y libc6-dev"; fi
        ;;
    winget) want="winget install -e --id MartinStorsjo.LLVM-MinGW.UCRT" ;;
    *) want="softwareupdate -i Command Line Tools for Xcode-99.0 --verbose" ;;
esac
grep -qxF "$want" "$FAKE_LOG" || fail "expected '$want', the log has: $(cat "$FAKE_LOG")"
bare sh "$INSTALL" --uninstall >/dev/null 2>&1

if [ "$FAKE_PM" = winget ]; then
    step "MSYS2 (UCRT64): Clang comes from pacman"
    rm -f "$FAKE/clang" "$FAKE_LOG"
    cat >"$FAKE/pacman" <<FAKE_PACMAN
#!/bin/sh
echo "pacman \$*" >>"\$FAKE_LOG"
printf '#!/bin/sh\nexit 0\n' >"$FAKE/clang"
chmod +x "$FAKE/clang"
FAKE_PACMAN
    chmod +x "$FAKE/pacman"
    bare env MSYSTEM=UCRT64 sh "$INSTALL" --version "$TAG" --no-modify-path --with-c-compiler >"$FAKE/out" 2>&1 ||
        fail "install failed: $(cat "$FAKE/out")"
    want="pacman -S --needed --noconfirm mingw-w64-ucrt-x86_64-clang"
    grep -qxF "$want" "$FAKE_LOG" || fail "expected '$want', the log has: $(cat "$FAKE_LOG")"
    bare sh "$INSTALL" --uninstall >/dev/null 2>&1
fi
rm -rf "${FAKE:?}"

printf '\nall install.sh tests passed\n'
