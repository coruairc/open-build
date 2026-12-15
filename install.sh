#!/bin/sh
# install.sh — open-build installer
#
# Downloads the latest (or VERSION=vX.Y.Z) release tarball and SHA256SUMS from
# GitHub Releases over HTTPS, verifies the checksum BEFORE extracting, and
# installs the binary to ${INSTALL_DIR:-$HOME/.local/bin}. No sudo.
#
# Network contract: this script contacts exactly one host — github.com (release
# download of the tarball and SHA256SUMS). Nothing else. No telemetry, no
# version-check API calls, no update checks.
#
# Usage:
#   sh install.sh                     install latest release
#   VERSION=v0.1.0 sh install.sh      install a pinned version
#   INSTALL_DIR=/opt/bin sh install.sh
#   sh install.sh --uninstall         remove the installed binary
#   sh install.sh --help
#
# On install, an `ob` symlink to `open-build` is created in INSTALL_DIR so
# the tool can be launched with the short name `ob`. A `dsb` symlink is also
# created as a deprecated alias for one release. Existing unrelated files or
# symlinks named `ob` or `dsb` are never replaced.
#
# Testing hooks (do not set in production):
#   DSB_INSTALL_BASE_URL     override the GitHub releases base URL (local HTTP
#                            server for tests). Changes nothing else.
#   DSB_INSTALL_TEST_UNAME_S / DSB_INSTALL_TEST_UNAME_M
#                            override uname -s / uname -m for platform tests.
#
# Rerunning with a newer VERSION (or default latest) overwrites the binary in
# place — that is the update path (the project has no auto-updater).

set -eu

REPO="coruairc/open-build"
DEFAULT_INSTALL_DIR="$HOME/.local/bin"
# Legacy binary name accepted only when identifying an owned shortcut symlink.
LEGACY_BIN_NAME="deepseek-build" # egress-allow: legacy-branding legacy binary name

# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------

log() { printf '%s\n' "==> $*"; }
warn() { printf '%s\n' "!!  $*" >&2; }
die() { warn "$*"; exit 1; }

have() { command -v "$1" >/dev/null 2>&1; }

# ---------------------------------------------------------------------------
# Testing hooks (no-ops in production)
# ---------------------------------------------------------------------------

if [ "${DSB_INSTALL_TEST_UNAME_S:-}" != "" ]; then
    uname_s() { printf '%s' "$DSB_INSTALL_TEST_UNAME_S"; }
else
    uname_s() { uname -s; }
fi

if [ "${DSB_INSTALL_TEST_UNAME_M:-}" != "" ]; then
    uname_m() { printf '%s' "$DSB_INSTALL_TEST_UNAME_M"; }
else
    uname_m() { uname -m; }
fi

if [ "${DSB_INSTALL_BASE_URL:-}" != "" ]; then
    base_url() { printf '%s' "$DSB_INSTALL_BASE_URL"; }
else
    base_url() { printf 'https://github.com/%s/releases' "$REPO"; }
fi

# ---------------------------------------------------------------------------
# Platform detection
# ---------------------------------------------------------------------------

# Map (uname -s, uname -m) to a release target triple. Unsupported -> empty.
map_target() {
    _os=$(uname_s)
    _arch=$(uname_m)
    case "$_os" in
        Linux)
            case "$_arch" in
                x86_64|amd64) printf '%s' "x86_64-unknown-linux-gnu" ;;
                aarch64|arm64) printf '%s' "aarch64-unknown-linux-gnu" ;;
                *) printf '' ;;
            esac
            ;;
        Darwin)
            case "$_arch" in
                x86_64|amd64) printf '%s' "x86_64-apple-darwin" ;;
                aarch64|arm64) printf '%s' "aarch64-apple-darwin" ;;
                *) printf '' ;;
            esac
            ;;
        *) printf '' ;;
    esac
}

# ---------------------------------------------------------------------------
# Download helpers
# ---------------------------------------------------------------------------

fetch() {
    # fetch <url> <dest>
    _url=$1
    _dest=$2
    if have curl; then
        curl -fSL --retry 3 --retry-delay 2 -o "$_dest" "$_url"
    elif have wget; then
        wget -q --tries=3 -O "$_dest" "$_url"
    else
        die "Neither curl nor wget is available. Install one and retry."
    fi
    [ -s "$_dest" ] || die "Downloaded file is empty: $_url"
}

# ---------------------------------------------------------------------------
# Checksum verification (before any extraction)
# ---------------------------------------------------------------------------

sha256_of() {
    if have sha256sum; then
        sha256sum "$1" | cut -d' ' -f1
    elif have shasum; then
        shasum -a 256 "$1" | cut -d' ' -f1
    else
        die "Neither sha256sum nor shasum is available to verify the checksum."
    fi
}

# Extract the expected hash for <filename> from a sha256sum-format file.
# Format: <hash>  <filename>  (two spaces). Returns nonzero if not listed.
expected_hash_for() {
    # expected_hash_for <sums-file> <filename>
    _sums=$1
    _name=$2
    # Anchor the filename at end-of-line to avoid prefix collisions
    # (e.g. "open-build-0.1.0-x86_64" vs "...-x86_64-unknown-linux-gnu").
    _line=$(grep -E "^[0-9a-fA-F]{64}  ${_name}$" "$_sums" | head -n 1 || true)
    if [ -z "$_line" ]; then
        return 1
    fi
    printf '%s' "$_line" | cut -d' ' -f1
}

# Find the tarball filename for <target> in a SHA256SUMS file. Returns nonzero
# if the release has no asset for that target.
tarball_name_for_target() {
    # tarball_name_for_target <sums-file> <target>
    _sums=$1
    _target=$2
    _line=$(grep -E "^[0-9a-fA-F]{64}  open-build-[^ ]*-${_target}\.tar\.gz$" "$_sums" | head -n 1 || true)
    if [ -z "$_line" ]; then
        return 1
    fi
    printf '%s' "$_line" | sed -E 's/^[0-9a-fA-F]{64}[[:space:]]+//'
}

# Extract the version number from a tarball filename for a known target.
version_from_tarball() {
    # version_from_tarball <tarball-name> <target>
    _name=$1
    _target=$2
    printf '%s' "$_name" | sed -E "s/^open-build-(.*)-${_target}\\.tar\\.gz\$/\\1/"
}

# ---------------------------------------------------------------------------
# Argument handling
# ---------------------------------------------------------------------------

MODE="install"
case "${1:-}" in
    "") ;;
    --uninstall) MODE="uninstall" ;;
    --help|-h)
        cat <<EOF
install.sh — open-build installer

Usage:
  sh install.sh                     Install the latest release
  VERSION=v0.1.0 sh install.sh      Install a pinned version
  INSTALL_DIR=/path sh install.sh   Install elsewhere (default: \$HOME/.local/bin)
  sh install.sh --uninstall         Remove the installed binary
  sh install.sh --help              This help

Environment:
  VERSION       Release tag to install, with or without the leading "v"
                (default: latest release)
  INSTALL_DIR   Target directory (default: \$HOME/.local/bin)

The binary is installed as \`open-build\`; an \`ob\` symlink to it is created
in the same directory so the tool can be launched with the short name \`ob\`.
A \`dsb\` symlink is also created as a deprecated alias for one release.
Existing unrelated files or symlinks named \`ob\` or \`dsb\` are never replaced.

Supported platforms:
  Linux x86_64 / arm64 (glibc), macOS x86_64 / arm64

The script downloads the release tarball and SHA256SUMS from github.com,
verifies the checksum before extracting, and installs without sudo. It makes
no other network calls and sends no telemetry.

Independent project, not affiliated with DeepSeek.
EOF
        exit 0
        ;;
    *) die "Unknown argument: $1 (try --help)" ;;
esac

# ---------------------------------------------------------------------------
# Uninstall mode (no network)
# ---------------------------------------------------------------------------

if [ "$MODE" = "uninstall" ]; then
    INSTALL_DIR="${INSTALL_DIR:-$DEFAULT_INSTALL_DIR}"
    TARGET_FILE="$INSTALL_DIR/open-build"
    if [ -f "$TARGET_FILE" ]; then
        rm -f "$TARGET_FILE"
        log "Removed $TARGET_FILE"
    else
        log "Nothing to remove: $TARGET_FILE is absent"
    fi
    # Remove `ob` and `dsb` shortcuts only if they are symlinks we own (point
    # at open-build or the legacy binary name, or are left dangling by the
    # removal above). A user's real file or unrelated symlink is left untouched.
    for _name in ob dsb; do
        SHORTCUT="$INSTALL_DIR/$_name"
        if [ -L "$SHORTCUT" ]; then
            _dest=$(readlink "$SHORTCUT" 2>/dev/null || true)
            case "$_dest" in
                open-build|"$INSTALL_DIR/open-build"|"$LEGACY_BIN_NAME"|"$INSTALL_DIR/$LEGACY_BIN_NAME"|"")
                    rm -f "$SHORTCUT"
                    log "Removed $SHORTCUT"
                    ;;
                *) : ;;
            esac
        fi
    done
    exit 0
fi

# ---------------------------------------------------------------------------
# Install mode
# ---------------------------------------------------------------------------

INSTALL_DIR="${INSTALL_DIR:-$DEFAULT_INSTALL_DIR}"

# Normalize VERSION: accept vX.Y.Z or X.Y.Z; empty -> latest (resolved below).
VERSION="${VERSION:-}"

# ---------------------------------------------------------------------------
# Platform target
# ---------------------------------------------------------------------------

TARGET=$(map_target)
if [ -z "$TARGET" ]; then
    die "Unsupported platform: $(uname_s)/$(uname_m). Supported: Linux x86_64/arm64, macOS x86_64/arm64."
fi

# ---------------------------------------------------------------------------
# Download (SHA256SUMS + tarball) — the only network activity
# ---------------------------------------------------------------------------
# The tarball name embeds the version, so for "latest" the version is learned
# from the version-independent SHA256SUMS asset on the latest release. Both
# requests go to github.com; no API host is contacted.

TMPDIR_DSB=$(mktemp -d "${TMPDIR:-/tmp}/dsb-install.XXXXXX")
trap 'rm -rf "$TMPDIR_DSB"' EXIT HUP INT TERM

if [ "$VERSION" = "" ]; then
    log "Resolving the latest release"
    fetch "$(base_url)/latest/download/SHA256SUMS" "$TMPDIR_DSB/SHA256SUMS"
    TARBALL=$(tarball_name_for_target "$TMPDIR_DSB/SHA256SUMS" "$TARGET") || \
        die "The latest release has no asset for $TARGET (not listed in SHA256SUMS)."
    VERSION_NUM=$(version_from_tarball "$TARBALL" "$TARGET")
    VERSION_TAG="v$VERSION_NUM"
    log "Latest release: $VERSION_TAG"
    log "Downloading $TARBALL"
    fetch "$(base_url)/latest/download/$TARBALL" "$TMPDIR_DSB/$TARBALL"
else
    case "$VERSION" in
        v*) VERSION_TAG="$VERSION"; VERSION_NUM="${VERSION#v}" ;;
        *) VERSION_TAG="v$VERSION"; VERSION_NUM="$VERSION" ;;
    esac
    case "$VERSION_TAG" in
        v[0-9]*) ;;
        *) die "Invalid VERSION: $VERSION (expected vX.Y.Z or X.Y.Z)" ;;
    esac
    TARBALL="open-build-${VERSION_NUM}-${TARGET}.tar.gz"
    log "Downloading $TARBALL"
    fetch "$(base_url)/download/$VERSION_TAG/$TARBALL" "$TMPDIR_DSB/$TARBALL"
    log "Downloading SHA256SUMS"
    fetch "$(base_url)/download/$VERSION_TAG/SHA256SUMS" "$TMPDIR_DSB/SHA256SUMS"
fi

# ---------------------------------------------------------------------------
# Verify checksum BEFORE extracting
# ---------------------------------------------------------------------------

EXPECTED=$(expected_hash_for "$TMPDIR_DSB/SHA256SUMS" "$TARBALL") || {
    die "$TARBALL is not listed in SHA256SUMS (refusing to install an unverified tarball)"
}
ACTUAL=$(sha256_of "$TMPDIR_DSB/$TARBALL")
if [ "$ACTUAL" != "$EXPECTED" ]; then
    warn "Checksum mismatch for $TARBALL"
    warn "  expected: $EXPECTED"
    warn "  actual:   $ACTUAL"
    die "Aborting: the downloaded tarball does not match SHA256SUMS. Nothing was installed."
fi
log "Checksum OK ($ACTUAL)"

# ---------------------------------------------------------------------------
# Extract and install (no sudo; create the dir if needed)
# ---------------------------------------------------------------------------

tar -xzf "$TMPDIR_DSB/$TARBALL" -C "$TMPDIR_DSB" open-build
[ -f "$TMPDIR_DSB/open-build" ] || die "Tarball does not contain a open-build binary"
[ -x "$TMPDIR_DSB/open-build" ] || chmod +x "$TMPDIR_DSB/open-build"

if ! mkdir -p "$INSTALL_DIR" 2>/dev/null; then
    die "Cannot create $INSTALL_DIR (not writable?). Set INSTALL_DIR to a writable directory."
fi
if ! mv -f "$TMPDIR_DSB/open-build" "$INSTALL_DIR/open-build" 2>/dev/null; then
    die "Cannot write $INSTALL_DIR/open-build (not writable?). Set INSTALL_DIR to a writable directory."
fi
chmod +x "$INSTALL_DIR/open-build" 2>/dev/null || true

# ---------------------------------------------------------------------------
# `ob` primary shortcut and deprecated `dsb` shortcut
# ---------------------------------------------------------------------------
# The canonical binary name is `open-build` (decision D1), but typing it is
# long. Install an `ob` symlink next to it, plus a `dsb` symlink kept as a
# deprecated alias for one release. Never clobber anything we do not own: a
# real file, or a symlink that points somewhere other than this binary, is left
# in place with a warning.

install_shortcut() {
    _shortcut_name=$1
    SHORTCUT="$INSTALL_DIR/$_shortcut_name"
    SHORTCUT_STATUS=skipped
    if [ -e "$SHORTCUT" ] && [ ! -L "$SHORTCUT" ]; then
        warn "$SHORTCUT already exists and is not a symlink; leaving it in place."
        warn "Remove it to get the '$_shortcut_name' shortcut, or use a different INSTALL_DIR."
    elif [ -L "$SHORTCUT" ]; then
        _dest=$(readlink "$SHORTCUT" 2>/dev/null || true)
        case "$_dest" in
            open-build|"$INSTALL_DIR/open-build"|"$LEGACY_BIN_NAME"|"$INSTALL_DIR/$LEGACY_BIN_NAME"|"")
                if ln -sfn open-build "$SHORTCUT" 2>/dev/null; then
                    SHORTCUT_STATUS=ok
                else
                    SHORTCUT_STATUS=failed
                fi
                ;;
            *) warn "$SHORTCUT points to '${_dest:-nowhere}'; leaving it in place." ;;
        esac
    elif ln -s open-build "$SHORTCUT" 2>/dev/null; then
        SHORTCUT_STATUS=ok
    else
        SHORTCUT_STATUS=failed
    fi
    if [ "$SHORTCUT_STATUS" = ok ] && [ -L "$SHORTCUT" ]; then
        log "Installed shortcut $SHORTCUT -> open-build"
    elif [ "$SHORTCUT_STATUS" = failed ]; then
        warn "Could not create the '$_shortcut_name' shortcut at $SHORTCUT."
        warn "open-build is installed and usable; create the shortcut manually if you want it."
    fi
}

install_shortcut ob
OB_SHORTCUT_STATUS=$SHORTCUT_STATUS
install_shortcut dsb
DSB_SHORTCUT_STATUS=$SHORTCUT_STATUS

# ---------------------------------------------------------------------------
# PATH hint
# ---------------------------------------------------------------------------

case ":$PATH:" in
    *":$INSTALL_DIR:"*) ;;
    *)
        warn "$INSTALL_DIR is not in your PATH."
        warn "Add it, e.g.:  export PATH=\"$INSTALL_DIR:\$PATH\""
        warn "Make it permanent in ~/.profile or your shell's rc file."
        ;;
esac

# ---------------------------------------------------------------------------
# Report
# ---------------------------------------------------------------------------

log "Installed $VERSION_TAG to $INSTALL_DIR/open-build"
if [ "$OB_SHORTCUT_STATUS" = ok ] && [ -L "$INSTALL_DIR/ob" ]; then
    log "Run it as: ob   (shortcut; full name: open-build)"
fi
if [ "$DSB_SHORTCUT_STATUS" = ok ] && [ -L "$INSTALL_DIR/dsb" ]; then
    log "Run it as: dsb   (deprecated shortcut; prefer ob; full name: open-build)"
fi
if "$INSTALL_DIR/open-build" --version; then
    :
else
    warn "The installed binary did not report a version (install itself succeeded)."
fi

printf '%s\n' "Independent project, not affiliated with DeepSeek."