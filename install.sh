#!/bin/sh
# Grizzly installer for Linux, macOS and the Unix shells of Windows (MSYS2,
# Git Bash, Cygwin).
#
#   curl -fsSL https://github.com/LeviGuilherme/grizzly/releases/latest/download/install.sh | sh
#   curl -fsSL .../install.sh | sh -s -- --version v0.1.0
#
# Downloads the release archive for this system, checks it against the
# release's SHA256SUMS, installs grizzly and grz in ~/.grizzly/bin and puts
# that folder on the PATH. On Linux and macOS it also installs the release's
# Clang in ~/.grizzly/toolchain, the C compiler Grizzly uses, and offers what
# that Clang needs from the system, asking first: the C library's development
# files on Linux, Apple's command line tools on macOS. Run with --help for the
# options.
#
# In a Unix shell on Windows it installs the Windows build the same way, and
# the PATH change reaches that shell only; Clang comes from the graphical
# installer (grizzly-<tag>-x86_64-windows-setup.exe), from pacman in MSYS2 or
# from winget.

set -eu

REPO_URL="https://github.com/LeviGuilherme/grizzly"
MARK="# added by the grizzly installer"

say() { printf 'grizzly: %s\n' "$*"; }
warn() { printf 'grizzly: warning: %s\n' "$*" >&2; }
die() {
    printf 'grizzly: error: %s\n' "$*" >&2
    exit 1
}

usage() {
    cat <<'USAGE'
Grizzly installer for Linux, macOS and MSYS2, Git Bash or Cygwin on Windows

Usage: install.sh [options]

Options:
  --version <tag>     Release to install, such as v0.1.0 (default: the latest)
  --prefix <dir>      Install folder (default: ~/.grizzly)
  --no-modify-path    Do not change shell profiles; print the line to add
  --uninstall         Remove Grizzly and the PATH lines this installer added
  --with-c-compiler   Install what the C compiler needs without asking: the C
                      library's development files on Linux (the package
                      manager, with sudo), Apple's command line tools on
                      macOS, Clang in the Windows shells (pacman in MSYS2,
                      winget in the others)
  --no-c-compiler     Never offer to install those; only warn
  -h, --help          Show this help

Environment:
  GRIZZLY_VERSION, GRIZZLY_HOME, GRIZZLY_NO_MODIFY_PATH=1
                      The same as --version, --prefix and --no-modify-path
  GRIZZLY_C_COMPILER=yes|no
                      The same as --with-c-compiler and --no-c-compiler
  GRIZZLY_DOWNLOAD_URL
                      Where the releases are, instead of GitHub: a URL or a
                      local folder holding <tag>/<archive> and <tag>/SHA256SUMS
USAGE
}

# ---------------------------------------------------------------- arguments

VERSION="${GRIZZLY_VERSION:-}"
PREFIX="${GRIZZLY_HOME:-}"
MODIFY_PATH=1
if [ "${GRIZZLY_NO_MODIFY_PATH:-}" = 1 ]; then MODIFY_PATH=0; fi
UNINSTALL=0
C_COMPILER="${GRIZZLY_C_COMPILER:-ask}"

while [ $# -gt 0 ]; do
    case "$1" in
        --version)
            [ $# -ge 2 ] || die "--version needs a tag, such as v0.1.0"
            VERSION="$2"
            shift 2
            ;;
        --version=*)
            VERSION="${1#*=}"
            shift
            ;;
        --prefix)
            [ $# -ge 2 ] || die "--prefix needs a folder"
            PREFIX="$2"
            shift 2
            ;;
        --prefix=*)
            PREFIX="${1#*=}"
            shift
            ;;
        --no-modify-path)
            MODIFY_PATH=0
            shift
            ;;
        --uninstall)
            UNINSTALL=1
            shift
            ;;
        --with-c-compiler)
            C_COMPILER=yes
            shift
            ;;
        --no-c-compiler)
            C_COMPILER=no
            shift
            ;;
        -h | --help)
            usage
            exit 0
            ;;
        *) die "unknown option: $1 (see --help)" ;;
    esac
done

[ -n "${HOME:-}" ] || die "HOME is not set"
[ -n "$PREFIX" ] || PREFIX="$HOME/.grizzly"
case "$PREFIX" in
    /*) ;;
    *) PREFIX="$(pwd)/$PREFIX" ;;
esac
PREFIX="${PREFIX%/}"
[ -n "$PREFIX" ] || die "the install folder cannot be /"
case "$VERSION" in
    "" | v*) ;;
    *) VERSION="v$VERSION" ;;
esac

# ----------------------------------------------------------- shell profiles

FISH_CONF="${XDG_CONFIG_HOME:-$HOME/.config}/fish/conf.d/grizzly.fish"

# The profiles to change: ~/.profile always, the others when they exist or
# belong to the person's login shell.
profiles() {
    shell_name="$(basename "${SHELL:-sh}")"
    printf '%s\n' "$HOME/.profile"
    if [ -f "$HOME/.bash_profile" ]; then printf '%s\n' "$HOME/.bash_profile"; fi
    if [ -f "$HOME/.bashrc" ] || [ "$shell_name" = bash ]; then
        printf '%s\n' "$HOME/.bashrc"
    fi
    if [ -f "${ZDOTDIR:-$HOME}/.zshrc" ] || [ "$shell_name" = zsh ]; then
        printf '%s\n' "${ZDOTDIR:-$HOME}/.zshrc"
    fi
}

wants_fish() {
    [ -d "$(dirname "$FISH_CONF")" ] || command -v fish >/dev/null 2>&1 ||
        [ "$(basename "${SHELL:-sh}")" = fish ]
}

write_env_files() {
    cat >"$PREFIX/env" <<ENV
# Puts Grizzly on the PATH. $MARK
case ":\${PATH}:" in
    *:"$PREFIX/bin":*) ;;
    *) export PATH="$PREFIX/bin:\$PATH" ;;
esac
ENV
    cat >"$PREFIX/env.fish" <<ENV
# Puts Grizzly on the PATH. $MARK
if not contains -- "$PREFIX/bin" \$PATH
    set -gx PATH "$PREFIX/bin" \$PATH
end
ENV
}

add_to_path() {
    write_env_files
    line=". \"$PREFIX/env\" $MARK"
    for file in $(profiles); do
        if [ -f "$file" ] && grep -qF "$line" "$file"; then
            continue
        fi
        printf '\n%s\n' "$line" >>"$file"
        say "added Grizzly to the PATH in $file"
    done
    if wants_fish; then
        mkdir -p "$(dirname "$FISH_CONF")"
        printf 'source "%s" %s\n' "$PREFIX/env.fish" "$MARK" >"$FISH_CONF"
        say "added Grizzly to the PATH in $FISH_CONF"
    fi
}

remove_from_path() {
    for file in "$HOME/.profile" "$HOME/.bash_profile" "$HOME/.bashrc" \
        "${ZDOTDIR:-$HOME}/.zshrc"; do
        [ -f "$file" ] || continue
        grep -qF "$MARK" "$file" || continue
        kept="$(grep -vF "$MARK" "$file" || true)"
        # Rewritten in place, so the file keeps its owner and permissions.
        printf '%s\n' "$kept" >"$file"
        say "removed the Grizzly line from $file"
    done
    if [ -f "$FISH_CONF" ] && grep -qF "$MARK" "$FISH_CONF"; then
        rm -f "${FISH_CONF:?}"
        say "removed $FISH_CONF"
    fi
}

# ---------------------------------------------------------------- uninstall

# Only the files this installer writes are removed, never the whole folder,
# so a --prefix that holds other things is safe.
INSTALLED_FILES="bin/grizzly bin/grz bin/grizzly.exe bin/grz.exe env env.fish README.md LICENSE LICENSE-RUNTIME NOTICE .grizzly-install share/grizzly/debug/grizzly_gdb.py share/grizzly/debug/grizzly_lldb.py"
# The Clang this installer unpacks; removed whole only when it carries the
# installer's marker.
TOOLCHAIN_MARK=.grizzly-toolchain

# remove_toolchain <folder>
remove_toolchain() {
    if [ -f "$1/$TOOLCHAIN_MARK" ]; then
        rm -rf "${1:?}"
    elif [ -e "$1" ]; then
        warn "$1 was not written by this installer; it was left in place"
    fi
}

if [ "$UNINSTALL" = 1 ]; then
    [ -e "$PREFIX/bin/grizzly" ] || [ -e "$PREFIX/.grizzly-install" ] ||
        die "Grizzly is not installed in $PREFIX"
    remove_from_path
    remove_toolchain "$PREFIX/toolchain"
    remove_toolchain "$PREFIX/toolchain.new"
    for f in $INSTALLED_FILES; do
        rm -f "${PREFIX:?}/${f:?}"
    done
    rmdir "$PREFIX/bin" "$PREFIX/share/grizzly/debug" "$PREFIX/share/grizzly" "$PREFIX/share" 2>/dev/null || true
    rmdir "$PREFIX" 2>/dev/null || warn "$PREFIX still holds other files; it was left in place"
    say "Grizzly was removed from $PREFIX"
    exit 0
fi

# ------------------------------------------------------------------- system

detect_target() {
    os="$(uname -s)"
    arch="$(uname -m)"
    case "$os" in
        Linux) os=linux ;;
        Darwin) os=macos ;;
        MINGW* | MSYS* | CYGWIN*) os=windows ;;
        *) os=other ;;
    esac
    case "$arch" in
        x86_64 | amd64) arch=x86_64 ;;
        arm64 | aarch64) arch=aarch64 ;;
    esac
    # A shell running under Rosetta reports x86_64 on Apple silicon.
    if [ "$os" = macos ] && [ "$arch" = x86_64 ] &&
        [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || echo 0)" = 1 ]; then
        arch=aarch64
    fi
    case "$os-$arch" in
        linux-x86_64) TARGET=x86_64-linux ;;
        macos-aarch64) TARGET=aarch64-macos ;;
        windows-x86_64) TARGET=x86_64-windows ;;
        *)
            die "there is no Grizzly build for $(uname -s) $(uname -m) yet.
  Build it from source instead: install Rust (https://rustup.rs), clone
  $REPO_URL and run: cargo install --path ."
            ;;
    esac
}

# ---------------------------------------------------------------- downloads

DOWNLOADER=""
if command -v curl >/dev/null 2>&1; then
    DOWNLOADER=curl
elif command -v wget >/dev/null 2>&1; then
    DOWNLOADER=wget
fi

# fetch <url or local path> <output file>
fetch() {
    case "$1" in
        *://*)
            case "$DOWNLOADER" in
                curl) curl --proto '=https,http' -fsSL --retry 3 -o "$2" "$1" ;;
                wget) wget -q --tries=3 -O "$2" "$1" ;;
                *) die "neither curl nor wget is installed" ;;
            esac
            ;;
        *) cp "$1" "$2" ;;
    esac
}

# The tag of the latest release that is not a pre-release, read from the
# redirect of /releases/latest (no API token, no rate limit).
latest_tag() {
    url=""
    case "$DOWNLOADER" in
        curl)
            url="$(curl --proto '=https' -fsSLI -o /dev/null -w '%{url_effective}' \
                "$REPO_URL/releases/latest")" || url=""
            ;;
        wget)
            url="$(wget -q -S --spider --max-redirect=0 "$REPO_URL/releases/latest" 2>&1 |
                sed -n 's/^ *[Ll]ocation: *//p' | tail -n 1 | tr -d '\r')" || url=""
            ;;
        *) die "neither curl nor wget is installed" ;;
    esac
    case "$url" in
        */releases/tag/*) printf '%s\n' "${url##*/}" ;;
        *) printf '\n' ;;
    esac
}

sha256_of() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | cut -d ' ' -f 1
    elif command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$1" | cut -d ' ' -f 1
    else
        die "neither sha256sum nor shasum is installed, so the download cannot be checked"
    fi
}

# --------------------------------------------------------------- C compiler

# On macOS, /usr/bin/clang, cc and gcc exist even without Apple's command line
# tools: they only open the window that installs them.
is_real_compiler() {
    case "$TARGET-$1" in
        aarch64-macos-/usr/bin/*) xcode-select -p >/dev/null 2>&1 ;;
        *) return 0 ;;
    esac
}

# In the Windows shells, where this installer brings no Clang: CC, then clang,
# cc and gcc on the PATH. Returns 1 when none is found.
find_c_compiler() {
    if [ -n "${CC:-}" ]; then
        # CC may carry flags; the program is its first word.
        if command -v "${CC%% *}" >/dev/null 2>&1; then
            say "C compiler: $CC"
            return 0
        fi
        warn "CC is set to '$CC', but that program was not found"
    fi
    for cc_prog in clang cc gcc; do
        cc_path="$(command -v "$cc_prog" 2>/dev/null)" || continue
        if is_real_compiler "$cc_path"; then
            say "C compiler: $cc_path"
            return 0
        fi
    done
    return 1
}

# Sets COMPILER_CMD to the command that installs what the C compiler needs,
# with sudo when not running as root, or leaves it empty when there is none:
# Clang in the Windows shells, the C library's development files on Linux. On
# macOS it names what install_macos_tools runs.
compiler_command() {
    COMPILER_CMD=""
    sudo_cmd=""
    if [ "$(id -u)" != 0 ]; then sudo_cmd="sudo "; fi
    if [ "$TARGET" = x86_64-windows ]; then
        # MSYS2 has pacman and names the packages of each environment by a
        # prefix; the other shells have winget.
        pkg_prefix="${MINGW_PACKAGE_PREFIX:-}"
        case "${MSYSTEM:-}" in
            UCRT64) pkg_prefix=mingw-w64-ucrt-x86_64 ;;
            CLANG64) pkg_prefix=mingw-w64-clang-x86_64 ;;
            MINGW64) pkg_prefix=mingw-w64-x86_64 ;;
        esac
        if [ -n "$pkg_prefix" ] && command -v pacman >/dev/null 2>&1; then
            COMPILER_CMD="pacman -S --needed --noconfirm ${pkg_prefix}-clang"
            return 0
        fi
        # MSYS2 leaves the Windows PATH out by default, so winget is looked
        # for in its own folder too.
        if ! command -v winget >/dev/null 2>&1 && [ -n "${LOCALAPPDATA:-}" ]; then
            apps="$(cygpath -u "$LOCALAPPDATA" 2>/dev/null)/Microsoft/WindowsApps"
            if [ -f "$apps/winget.exe" ]; then PATH="$PATH:$apps"; fi
        fi
        if command -v winget >/dev/null 2>&1; then
            COMPILER_CMD="winget install -e --id MartinStorsjo.LLVM-MinGW.UCRT"
        fi
    elif [ "$TARGET" = aarch64-macos ]; then
        COMPILER_CMD="${sudo_cmd}softwareupdate -i \"Command Line Tools for Xcode\""
    elif command -v apt-get >/dev/null 2>&1; then
        COMPILER_CMD="${sudo_cmd}apt-get install -y libc6-dev"
    elif command -v dnf >/dev/null 2>&1; then
        COMPILER_CMD="${sudo_cmd}dnf install -y glibc-devel"
    elif command -v pacman >/dev/null 2>&1; then
        COMPILER_CMD="${sudo_cmd}pacman -S --needed --noconfirm glibc"
    elif command -v zypper >/dev/null 2>&1; then
        COMPILER_CMD="${sudo_cmd}zypper install -y glibc-devel"
    fi
}

# Asks on the terminal, even when this script is piped from curl (stdin is
# then the pipe, so the answer is read from /dev/tty). Without a terminal on
# the output there is no one to ask, so nothing is installed.
ask_yes() {
    [ -t 1 ] || [ -t 2 ] || return 1
    ( : </dev/tty ) 2>/dev/null || return 1
    printf 'grizzly: %s [Y/n] ' "$1" >/dev/tty
    read -r answer </dev/tty || return 1
    case "$answer" in
        "" | y | Y | yes | YES | s | S | sim) return 0 ;;
        *) return 1 ;;
    esac
}

# Installs Apple's command line tools from the terminal, the way Apple's own
# window does: the marker file makes softwareupdate list them. Falls back to
# that window when they are not listed.
install_macos_tools() {
    marker=/tmp/.com.apple.dt.CommandLineTools.installondemand.in-progress
    touch "$marker"
    label="$(softwareupdate -l 2>/dev/null |
        sed -n 's/^[[:space:]]*\* Label: \(Command Line Tools.*\)$/\1/p' | tail -n 1)"
    if [ -z "$label" ]; then
        rm -f "$marker"
        say "Apple's command line tools are not listed by softwareupdate; opening Apple's installer"
        xcode-select --install || return 1
        say "finish the installation in the window that opened, then open a new terminal"
        return 0
    fi
    say "installing $label (this can take several minutes)"
    status=0
    if [ "$(id -u)" = 0 ]; then
        softwareupdate -i "$label" --verbose || status=$?
    else
        sudo softwareupdate -i "$label" --verbose || status=$?
    fi
    rm -f "$marker"
    return "$status"
}

# Whether the C compiler has what it needs to build a program: in the Windows
# shells, a C compiler at all; on Linux, the C library's development files,
# tried by building a small program with the installed Clang; on macOS,
# Apple's command line tools, which hold the C library and the SDK.
c_compiler_ready() {
    case "$TARGET" in
        x86_64-windows) find_c_compiler ;;
        aarch64-macos) xcode-select -p >/dev/null 2>&1 ;;
        *)
            [ -x "$PREFIX/toolchain/bin/clang" ] || {
                find_c_compiler
                return
            }
            printf '#include <stdio.h>\nint main(void) { return 0; }\n' >"$TMP/check.c"
            "$PREFIX/toolchain/bin/clang" "$TMP/check.c" -o "$TMP/check" >/dev/null 2>&1
            ;;
    esac
}

check_c_compiler() {
    c_compiler_ready && return 0
    case "$TARGET" in
        x86_64-windows) warn "no C compiler found. Grizzly translates programs to C and needs Clang to build them." ;;
        aarch64-macos) warn "Apple's command line tools are not installed. Grizzly's Clang needs the C library and the SDK they hold." ;;
        *) warn "the C library's development files are not installed. Grizzly's Clang needs them to build programs." ;;
    esac
    compiler_command
    if [ -z "$COMPILER_CMD" ]; then
        if [ "$TARGET" = x86_64-windows ]; then
            warn "  install Clang with: winget install -e --id MartinStorsjo.LLVM-MinGW.UCRT"
            warn "  (in MSYS2: pacman -S mingw-w64-ucrt-x86_64-clang), then open a new terminal"
        else
            warn "  install them with your system's package manager (the glibc development package)"
        fi
        return 0
    fi
    case "$TARGET" in
        x86_64-windows) what="the Clang C compiler" ;;
        aarch64-macos) what="Apple's command line tools" ;;
        *) what="the C library's development files" ;;
    esac
    case "$C_COMPILER" in
        no) install_it=0 ;;
        yes) install_it=1 ;;
        *)
            install_it=0
            if ask_yes "Install $what now (recommended)? It runs: $COMPILER_CMD"; then install_it=1; fi
            ;;
    esac
    if [ "$install_it" = 0 ]; then
        if [ "$TARGET" = aarch64-macos ]; then
            warn "  install Apple's command line tools with: xcode-select --install"
        else
            warn "  install it with: $COMPILER_CMD"
        fi
        return 0
    fi
    if [ "$TARGET" = aarch64-macos ]; then
        if ! install_macos_tools; then
            warn "the command line tools were not installed; run: xcode-select --install"
        fi
        return 0
    fi
    say "running: $COMPILER_CMD"
    # COMPILER_CMD is one of the fixed commands above; it is split on spaces.
    # shellcheck disable=SC2086
    if ! $COMPILER_CMD; then
        warn "it was not installed; run it yourself: $COMPILER_CMD"
        return 0
    fi
    if c_compiler_ready; then
        :
    elif [ "$TARGET" = x86_64-windows ]; then
        warn "the command finished, but no C compiler is on the PATH yet; open a new terminal"
    else
        warn "the command finished, but Clang still cannot build a program; see: $PREFIX/toolchain/bin/clang --version"
    fi
}

# ------------------------------------------------------------------ install

detect_target

if [ -z "$VERSION" ]; then
    [ -z "${GRIZZLY_DOWNLOAD_URL:-}" ] ||
        die "GRIZZLY_DOWNLOAD_URL needs a version: set GRIZZLY_VERSION or --version"
    say "looking for the latest release"
    VERSION="$(latest_tag)"
    [ -n "$VERSION" ] || die "could not find the latest release at $REPO_URL/releases"
fi

BASE="${GRIZZLY_DOWNLOAD_URL:-$REPO_URL/releases/download}"
BASE="${BASE%/}"
NAME="grizzly-$VERSION-$TARGET"
ARCHIVE="$NAME.tar.gz"
EXE=""
if [ "$TARGET" = x86_64-windows ]; then
    ARCHIVE="$NAME.zip"
    EXE=".exe"
fi

TMP="$(mktemp -d 2>/dev/null || mktemp -d -t grizzly)"
trap 'rm -rf "${TMP:?}"' EXIT
trap 'exit 1' HUP INT TERM

say "downloading Grizzly $VERSION for $TARGET"
fetch "$BASE/$VERSION/$ARCHIVE" "$TMP/$ARCHIVE" ||
    die "could not download $ARCHIVE from $BASE/$VERSION (does release $VERSION exist?)"
fetch "$BASE/$VERSION/SHA256SUMS" "$TMP/SHA256SUMS" ||
    die "could not download SHA256SUMS of release $VERSION"

expected="$(awk -v f="$ARCHIVE" '$2 == f || $2 == "*" f { print $1; exit }' "$TMP/SHA256SUMS")"
[ -n "$expected" ] || die "SHA256SUMS of release $VERSION has no line for $ARCHIVE"
actual="$(sha256_of "$TMP/$ARCHIVE")"
[ "$actual" = "$expected" ] ||
    die "$ARCHIVE does not match SHA256SUMS (expected $expected, got $actual); nothing was installed"
say "checksum verified"

# The release's Clang, named in SHA256SUMS as
# grizzly-toolchain-<llvm version>-<target>.tar.xz. Downloaded and checked
# before anything is installed; the same version is not downloaded again.
NEW_TOOLCHAIN=""
if [ "$TARGET" != x86_64-windows ]; then
    tc_archive="$(awk -v t="$TARGET" '{ f = $2; sub(/^\*/, "", f) }
        index(f, "grizzly-toolchain-") == 1 && substr(f, length(f) - length(t) - 7) == "-" t ".tar.xz" { print f; exit }' \
        "$TMP/SHA256SUMS")"
fi
# Releases before v0.3.0 carry no Clang: they use the system's compiler.
if [ "$TARGET" != x86_64-windows ] && [ -z "$tc_archive" ]; then
    warn "release $VERSION brings no Clang of its own; it uses the system's C compiler"
elif [ "$TARGET" != x86_64-windows ]; then
    tc_name="${tc_archive%.tar.xz}"
    tc_version="${tc_name#grizzly-toolchain-}"
    tc_version="${tc_version%-"$TARGET"}"
    tc_current="$(cat "$PREFIX/toolchain/$TOOLCHAIN_MARK" 2>/dev/null || true)"
    if [ "$tc_current" = "$tc_version" ]; then
        say "Clang $tc_version is already installed"
    else
        if [ "$TARGET" = x86_64-linux ] && ! command -v xz >/dev/null 2>&1; then
            die "xz is needed to unpack Clang; install it (the xz-utils or xz package) and run this again"
        fi
        say "downloading Clang $tc_version for $TARGET"
        fetch "$BASE/$VERSION/$tc_archive" "$TMP/$tc_archive" ||
            die "could not download $tc_archive from $BASE/$VERSION"
        expected="$(awk -v f="$tc_archive" '$2 == f || $2 == "*" f { print $1; exit }' "$TMP/SHA256SUMS")"
        actual="$(sha256_of "$TMP/$tc_archive")"
        [ "$actual" = "$expected" ] ||
            die "$tc_archive does not match SHA256SUMS (expected $expected, got $actual); nothing was installed"
        mkdir "$TMP/toolchain"
        tar -xJf "$TMP/$tc_archive" -C "$TMP/toolchain" || die "could not unpack $tc_archive"
        NEW_TOOLCHAIN="$TMP/toolchain/$tc_name"
        [ -f "$NEW_TOOLCHAIN/$TOOLCHAIN_MARK" ] || die "$tc_archive is not a Grizzly toolchain"
        "$NEW_TOOLCHAIN/bin/clang" --version >/dev/null 2>&1 ||
            die "the Clang of release $VERSION does not run on this system; nothing was installed"
    fi
fi

unpack_zip() {
    if command -v unzip >/dev/null 2>&1; then
        unzip -q -o "$1" -d "$2"
    else
        # Windows 10 and 11 ship a tar.exe that reads zip files.
        win_tar="$(cygpath -u "${SYSTEMROOT:-C:\\Windows}")/System32/tar.exe"
        [ -x "$win_tar" ] || die "neither unzip nor Windows' tar.exe was found to unpack $ARCHIVE"
        "$win_tar" -xf "$(cygpath -w "$1")" -C "$(cygpath -w "$2")"
    fi
}

if [ -n "$EXE" ]; then
    unpack_zip "$TMP/$ARCHIVE" "$TMP" || die "could not unpack $ARCHIVE"
else
    tar -xzf "$TMP/$ARCHIVE" -C "$TMP" || die "could not unpack $ARCHIVE"
fi
SRC="$TMP/$NAME"
for f in grizzly grz; do
    [ -f "$SRC/$f$EXE" ] || die "$ARCHIVE does not contain $f$EXE"
done
"$SRC/grizzly$EXE" --version >/dev/null 2>&1 ||
    die "the $TARGET build of Grizzly $VERSION does not run on this system (an older C library?).
  Build it from source instead: cargo install --path . in a clone of $REPO_URL"

mkdir -p "$PREFIX/bin" || die "could not create $PREFIX"
# Each program is copied next to its place and renamed over it, so a running
# grizzly is never left half-written.
for f in grizzly grz; do
    cp "$SRC/$f$EXE" "$PREFIX/bin/.$f.new$EXE"
    chmod 755 "$PREFIX/bin/.$f.new$EXE"
    mv -f "$PREFIX/bin/.$f.new$EXE" "$PREFIX/bin/$f$EXE"
done
for f in README.md LICENSE LICENSE-RUNTIME NOTICE; do
    if [ -f "$SRC/$f" ]; then cp "$SRC/$f" "$PREFIX/$f"; fi
done
# The scripts that show Grizzly's values in GDB and LLDB.
if [ -d "$SRC/share/grizzly/debug" ]; then
    mkdir -p "$PREFIX/share/grizzly/debug"
    for f in grizzly_gdb.py grizzly_lldb.py; do
        if [ -f "$SRC/share/grizzly/debug/$f" ]; then
            cp "$SRC/share/grizzly/debug/$f" "$PREFIX/share/grizzly/debug/$f"
        fi
    done
fi
printf '%s\n' "$VERSION" >"$PREFIX/.grizzly-install"

# The new Clang goes next to the old one, is checked there, and only then
# takes its place, so a failure leaves the old one working.
if [ -n "$NEW_TOOLCHAIN" ]; then
    if [ -e "$PREFIX/toolchain" ] && [ ! -f "$PREFIX/toolchain/$TOOLCHAIN_MARK" ]; then
        die "$PREFIX/toolchain was not written by this installer; move it away and run this again"
    fi
    remove_toolchain "$PREFIX/toolchain.new"
    mv "$NEW_TOOLCHAIN" "$PREFIX/toolchain.new" || die "could not write $PREFIX/toolchain.new"
    if ! "$PREFIX/toolchain.new/bin/clang" --version >/dev/null 2>&1; then
        remove_toolchain "$PREFIX/toolchain.new"
        die "the new Clang does not run from $PREFIX; the old one was kept"
    fi
    remove_toolchain "$PREFIX/toolchain"
    mv "$PREFIX/toolchain.new" "$PREFIX/toolchain"
    say "installed Clang $tc_version in $PREFIX/toolchain"
fi

# sed reads to the end: a closed pipe would stop grizzly with an error.
installed="$("$PREFIX/bin/grizzly$EXE" --version | sed -n 1p)"
say "installed $installed in $PREFIX/bin"

if [ "$MODIFY_PATH" = 1 ]; then
    add_to_path
    say "open a new terminal, or run this in the current one:"
else
    write_env_files
    say "the PATH was not changed. To use Grizzly, add this line to your shell profile:"
fi
say "  . \"$PREFIX/env\""

if [ -n "$EXE" ]; then
    say "this PATH change reaches this kind of shell only; for cmd and PowerShell, use the setup.exe of the release"
fi

check_c_compiler
say "done. Try: grizzly --version"
