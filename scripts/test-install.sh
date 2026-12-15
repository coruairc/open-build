#!/bin/sh
# test-install.sh — local test harness for install.sh
#
# Builds a fake release tree (fake binary, tarballs, SHA256SUMS), serves it
# over HTTP on 127.0.0.1, and runs install.sh through its paths:
#   1. success (+ PATH hint on/off, + ob and deprecated dsb shortcuts)
#   2. checksum mismatch (must abort, install nothing)
#   3. missing platform (unsupported OS; tarball 404)
#   4. uninstall (present / absent; removes ob/dsb, preserves foreign ones)
#   5. rerun-to-update (ob and dsb survive and refresh)
#   6. unwritable INSTALL_DIR (no sudo suggestion)
#   7. pre-existing real file named `ob` or `dsb` (never clobbered)
#   8. pre-existing foreign `ob` or `dsb` symlink (never clobbered)
#   9. pinned stable release: VERSION=0.1.0, VERSION=v0.1.0 and VERSION=v0.1.0-proof1
#      (the Phase 4 tag shape) resolve /download/v<tag>/open-build-<ver>-<target>.tar.gz
#
# No network beyond 127.0.0.1. Cleans up via trap.
# Run: sh scripts/test-install.sh

set -eu

ROOT=$(cd "$(dirname "$0")/.." && pwd)
INSTALL_SH="$ROOT/install.sh"
BASE="http://127.0.0.1:0"       # rewritten by start_server (dynamic port)
BASE_BAD="http://127.0.0.1:0"  # rewritten by start_server ... bad
FAKE_VERSION=0.0.0-test
FAKE_VERSION_2=0.0.1-test
FAKE_VERSION_STABLE=0.1.0
FAKE_VERSION_PROOF=0.1.0-proof1

PASS=0
FAIL=0
FAILED_NAMES=""

# ---------------------------------------------------------------------------
# Harness helpers
# ---------------------------------------------------------------------------

say() { printf '%s\n' "$*"; }

pass() {
    PASS=$((PASS + 1))
    say "PASS: $1"
}

fail() {
    FAIL=$((FAIL + 1))
    FAILED_NAMES="$FAILED_NAMES $1"
    say "FAIL: $1"
    if [ -n "${2:-}" ]; then
        say "      detail: $2"
    fi
}

assert_contains() {
    # assert_contains <haystack> <needle> <case-name>
    case "$1" in
        *"$2"*) pass "$3" ;;
        *) fail "$3" "output missing: $2" ;;
    esac
}

assert_not_contains() {
    case "$1" in
        *"$2"*) fail "$3" "output unexpectedly contains: $2" ;;
        *) pass "$3" ;;
    esac
}

# Host target triple, same mapping as install.sh.
host_target() {
    _os=$(uname -s)
    _arch=$(uname -m)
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
# Fake release tree
# ---------------------------------------------------------------------------

make_fake_binary() {
    # make_fake_binary <dir> <version-string>
    mkdir -p "$1"
    cat >"$1/open-build" <<EOF
#!/bin/sh
if [ "\${1:-}" = "--version" ]; then
    printf '%s\n' "open-build $2 (deadbeefdead)"
    exit 0
fi
printf '%s\n' "fake binary"
EOF
    chmod +x "$1/open-build"
}

make_tarball() {
    # make_tarball <stage-dir> <version> <target> <outdir> [corrupt]
    # Writes the tarball and a SHA256SUMS containing the PRISTINE hash (computed
    # before any corruption), so a corrupt tree yields a checksum mismatch.
    _stage=$1
    _ver=$2
    _target=$3
    _out=$4
    _name="open-build-$_ver-$_target.tar.gz"
    rm -rf "$_stage"
    mkdir -p "$_stage"
    make_fake_binary "$_stage" "$_ver"
    printf 'license\n' >"$_stage/LICENSE"
    printf 'notice\n' >"$_stage/NOTICE"
    printf 'third-party\n' >"$_stage/THIRD-PARTY-NOTICES"
    printf 'readme\n' >"$_stage/README.txt"
    tar -czf "$_out/$_name" -C "$_stage" open-build LICENSE NOTICE THIRD-PARTY-NOTICES README.txt
    (cd "$_out" && sha256sum "$_name" >SHA256SUMS)
    if [ "${5:-}" = "corrupt" ]; then
        # Flip one byte in the middle of the gzip stream (after the sums file
        # was written, so the recorded hash no longer matches the file).
        _size=$(wc -c <"$_out/$_name")
        _off=$((_size / 2))
        printf '\x00' | dd of="$_out/$_name" bs=1 seek=$_off count=1 conv=notrunc status=none
    fi
}

build_fake_tree() {
    # build_fake_tree <tree-dir> [corrupt]
    # Mirrors the GitHub releases URL layout: <tree>/download/<tag>/<asset>.
    _tree=$1
    _corrupt=${2:-}
    _host=$(host_target)
    [ -n "$_host" ] || {
        say "SKIP: unknown host platform, cannot build fake tree"
        exit 77
    }
    mkdir -p "$_tree/download/v$FAKE_VERSION" "$_tree/download/v$FAKE_VERSION_2" \
        "$_tree/download/v$FAKE_VERSION_STABLE" "$_tree/download/v$FAKE_VERSION_PROOF" \
        "$_tree/latest/download"
    make_tarball "$_tree/stage" "$FAKE_VERSION" "$_host" "$_tree/download/v$FAKE_VERSION" "$_corrupt"
    # A second version for the rerun-to-update case.
    make_tarball "$_tree/stage2" "$FAKE_VERSION_2" "$_host" "$_tree/download/v$FAKE_VERSION_2"
    # The stable release and the Phase 4 proof tag (a prerelease by hyphen).
    make_tarball "$_tree/stage_stable" "$FAKE_VERSION_STABLE" "$_host" "$_tree/download/v$FAKE_VERSION_STABLE"
    make_tarball "$_tree/stage_proof" "$FAKE_VERSION_PROOF" "$_host" "$_tree/download/v$FAKE_VERSION_PROOF"
    # The "latest" release points at the newest version (v2). Deliberately NOT at
    # the stable 0.1.0: the latest-install assertions pin v0.0.1-test, so a tree
    # reshuffle that changed "latest" would fail here instead of passing quietly.
    cp "$_tree/download/v$FAKE_VERSION_2/open-build-$FAKE_VERSION_2-$_host.tar.gz" "$_tree/latest/download/"
    cp "$_tree/download/v$FAKE_VERSION_2/SHA256SUMS" "$_tree/latest/download/SHA256SUMS"
    # install.sh as a release asset (some tests fetch it).
    cp "$INSTALL_SH" "$_tree/install.sh"
}

# ---------------------------------------------------------------------------
# HTTP server
# ---------------------------------------------------------------------------

SERVER_PID=""
BAD_PID=""
free_port() {
    # free_port — pick an unused TCP port on 127.0.0.1
    python3 - <<'PY'
import socket
s = socket.socket()
s.bind(("127.0.0.1", 0))
print(s.getsockname()[1])
s.close()
PY
}

start_server() {
    # start_server <dir> [bad] — serves <dir> on a fresh port (or the "bad" port)
    _dir=$1
    if [ "${2:-}" = "bad" ]; then
        PORT_BAD=$(free_port)
        BASE_BAD="http://127.0.0.1:$PORT_BAD"
        python3 -m http.server "$PORT_BAD" --bind 127.0.0.1 --directory "$_dir" >/dev/null 2>&1 &
        BAD_PID=$!
        _probe="$BASE_BAD/download/v$FAKE_VERSION/SHA256SUMS"
    else
        PORT=$(free_port)
        BASE="http://127.0.0.1:$PORT"
        python3 -m http.server "$PORT" --bind 127.0.0.1 --directory "$_dir" >/dev/null 2>&1 &
        SERVER_PID=$!
        _probe="$BASE/download/v$FAKE_VERSION/SHA256SUMS"
    fi
    _i=0
    while ! fetch_ok "$_probe" 2>/dev/null; do
        _i=$((_i + 1))
        if [ "$_i" -gt 50 ]; then
            say "FAIL: local HTTP server did not come up"
            exit 1
        fi
        sleep 0.2
    done
}

stop_server() {
    if [ -n "$SERVER_PID" ]; then
        kill "$SERVER_PID" 2>/dev/null || true
        wait "$SERVER_PID" 2>/dev/null || true
        SERVER_PID=""
    fi
    if [ -n "$BAD_PID" ]; then
        kill "$BAD_PID" 2>/dev/null || true
        wait "$BAD_PID" 2>/dev/null || true
        BAD_PID=""
    fi
}

fetch_ok() {
    # fetch_ok <url> — exit 0 if the URL is fetchable
    if command -v curl >/dev/null 2>&1; then
        curl -fsS -o /dev/null "$1"
    else
        wget -q -O /dev/null "$1"
    fi
}

# ---------------------------------------------------------------------------
# Sandbox helpers
# ---------------------------------------------------------------------------

new_sandbox() {
    # new_sandbox <name> — creates a fresh HOME + INSTALL_DIR; sets SB_HOME/SB_BIN
    SB_HOME=$(mktemp -d "${TMPDIR:-/tmp}/dsb-test-home-$1.XXXXXX")
    SB_BIN="$SB_HOME/bin"
}

cleanup() {
    # shellcheck disable=SC2317  # reached via trap
    stop_server
    # shellcheck disable=SC2317  # reached via trap
    [ -n "${SB_HOME:-}" ] && rm -rf "$SB_HOME"
    # shellcheck disable=SC2317  # reached via trap
    [ -n "${TREE:-}" ] && rm -rf "$TREE"
    # shellcheck disable=SC2317  # reached via trap
    [ -n "${TREE_BAD:-}" ] && rm -rf "$TREE_BAD"
    # shellcheck disable=SC2317  # reached via trap
    [ -n "${TREE_NOHOST:-}" ] && rm -rf "$TREE_NOHOST"
}
trap cleanup EXIT HUP INT TERM

# ---------------------------------------------------------------------------
# Setup
# ---------------------------------------------------------------------------

TREE=$(mktemp -d "${TMPDIR:-/tmp}/dsb-test-tree.XXXXXX")
TREE_BAD=$(mktemp -d "${TMPDIR:-/tmp}/dsb-test-treebad.XXXXXX")
build_fake_tree "$TREE"
build_fake_tree "$TREE_BAD" corrupt
start_server "$TREE"
start_server "$TREE_BAD" bad

say "=== install.sh test suite (host target: $(host_target)) ==="

# ---------------------------------------------------------------------------
# Case 1: success + PATH hint behavior
# ---------------------------------------------------------------------------

new_sandbox success
OUT=$(HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" VERSION="$FAKE_VERSION" \
    PATH="$SB_BIN:/usr/bin:/bin" DSB_INSTALL_BASE_URL="$BASE" sh "$INSTALL_SH" 2>&1) || fail "success-install" "exit nonzero"
if [ -x "$SB_BIN/open-build" ]; then
    pass "success-install: binary installed and executable"
else
    fail "success-install" "binary missing or not executable at $SB_BIN/open-build"
fi
assert_contains "$OUT" "Independent project, not affiliated with DeepSeek." "success-install: non-affiliation line"
assert_contains "$OUT" "open-build $FAKE_VERSION" "success-install: version printed"
assert_not_contains "$OUT" "not in your PATH" "success-install: no PATH hint when dir is on PATH"
if [ -L "$SB_BIN/ob" ]; then
    pass "success-install: ob shortcut created"
else
    fail "success-install: ob shortcut created" "no symlink at $SB_BIN/ob"
fi
assert_contains "$OUT" "Run it as: ob" "success-install: ob shortcut mentioned in report"
OB_VER=$(HOME="$SB_HOME" "$SB_BIN/ob" --version 2>&1) || true
assert_contains "$OB_VER" "open-build $FAKE_VERSION" "success-install: ob runs the binary"
if [ -L "$SB_BIN/dsb" ]; then
    pass "success-install: dsb shortcut created"
else
    fail "success-install: dsb shortcut created" "no symlink at $SB_BIN/dsb"
fi
assert_contains "$OUT" "Run it as: dsb   (deprecated shortcut; prefer ob" "success-install: dsb marked deprecated in report"
DSB_VER=$(HOME="$SB_HOME" "$SB_BIN/dsb" --version 2>&1) || true
assert_contains "$DSB_VER" "open-build $FAKE_VERSION" "success-install: dsb runs the binary"

# PATH hint when INSTALL_DIR is not on PATH
new_sandbox hint
OUT=$(HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" VERSION="$FAKE_VERSION" \
    PATH="/usr/bin:/bin" DSB_INSTALL_BASE_URL="$BASE" sh "$INSTALL_SH" 2>&1) || true
assert_contains "$OUT" "not in your PATH" "path-hint: hint printed when dir not on PATH"

# ---------------------------------------------------------------------------
# Case 1b: default "latest" (no VERSION) resolves via latest/download/SHA256SUMS
# ---------------------------------------------------------------------------

new_sandbox latest
OUT=$(HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" \
    PATH="$SB_BIN:/usr/bin:/bin" DSB_INSTALL_BASE_URL="$BASE" sh "$INSTALL_SH" 2>&1) || fail "latest-install" "exit nonzero"
if [ -x "$SB_BIN/open-build" ]; then
    pass "latest-install: binary installed"
else
    fail "latest-install" "binary missing"
fi
assert_contains "$OUT" "Latest release: v$FAKE_VERSION_2" "latest-install: resolved newest tag"
assert_contains "$OUT" "open-build $FAKE_VERSION_2" "latest-install: newest version installed"
assert_contains "$OUT" "Independent project, not affiliated with DeepSeek." "latest-install: non-affiliation line"
if [ -L "$SB_BIN/ob" ]; then
    pass "latest-install: ob shortcut created"
else
    fail "latest-install: ob shortcut created" "no symlink at $SB_BIN/ob"
fi
if [ -L "$SB_BIN/dsb" ]; then
    pass "latest-install: dsb shortcut created"
else
    fail "latest-install: dsb shortcut created" "no symlink at $SB_BIN/dsb"
fi

# ---------------------------------------------------------------------------
# Case 1c: pinned stable release — VERSION=0.1.0 and VERSION=v0.1.0
# ---------------------------------------------------------------------------
# `install.sh` accepts either form, normalises to the tag v0.1.0, builds
# `open-build-0.1.0-<target>.tar.gz` and fetches /download/v0.1.0/. This is
# the shape of the real release the `version` job derives (release.yml).

HOST=$(host_target)

new_sandbox stable
OUT=$(HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" VERSION="$FAKE_VERSION_STABLE" \
    PATH="$SB_BIN:/usr/bin:/bin" DSB_INSTALL_BASE_URL="$BASE" sh "$INSTALL_SH" 2>&1) || fail "stable-0.1.0: install" "exit nonzero"
if [ -x "$SB_BIN/open-build" ]; then
    pass "stable-0.1.0: binary installed"
else
    fail "stable-0.1.0: binary installed" "binary missing at $SB_BIN/open-build"
fi
assert_contains "$OUT" "Downloading open-build-$FAKE_VERSION_STABLE-$HOST.tar.gz" "stable-0.1.0: tarball name"
assert_contains "$OUT" "Installed v$FAKE_VERSION_STABLE to" "stable-0.1.0: installed tag"
assert_contains "$OUT" "open-build $FAKE_VERSION_STABLE" "stable-0.1.0: version printed"

new_sandbox stablev
OUT=$(HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" VERSION="v$FAKE_VERSION_STABLE" \
    PATH="$SB_BIN:/usr/bin:/bin" DSB_INSTALL_BASE_URL="$BASE" sh "$INSTALL_SH" 2>&1) || fail "stable-v0.1.0: install" "exit nonzero"
if [ -x "$SB_BIN/open-build" ]; then
    pass "stable-v0.1.0: binary installed"
else
    fail "stable-v0.1.0: binary installed" "binary missing at $SB_BIN/open-build"
fi
assert_contains "$OUT" "Downloading open-build-$FAKE_VERSION_STABLE-$HOST.tar.gz" "stable-v0.1.0: same tarball as the unprefixed form"
assert_contains "$OUT" "Installed v$FAKE_VERSION_STABLE to" "stable-v0.1.0: installed tag"
assert_contains "$OUT" "open-build $FAKE_VERSION_STABLE" "stable-v0.1.0: version printed"

# The exact tag Phase 4 pushes: hyphenated, so release.yml classifies it as a
# prerelease and the image never moves :latest.
new_sandbox proof
OUT=$(HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" VERSION="v$FAKE_VERSION_PROOF" \
    PATH="$SB_BIN:/usr/bin:/bin" DSB_INSTALL_BASE_URL="$BASE" sh "$INSTALL_SH" 2>&1) || fail "proof-0.1.0-proof1: install" "exit nonzero"
if [ -x "$SB_BIN/open-build" ]; then
    pass "proof-0.1.0-proof1: binary installed"
else
    fail "proof-0.1.0-proof1: binary installed" "binary missing at $SB_BIN/open-build"
fi
assert_contains "$OUT" "Downloading open-build-$FAKE_VERSION_PROOF-$HOST.tar.gz" "proof-0.1.0-proof1: tarball name"
assert_contains "$OUT" "Installed v$FAKE_VERSION_PROOF to" "proof-0.1.0-proof1: installed tag"
assert_contains "$OUT" "open-build $FAKE_VERSION_PROOF" "proof-0.1.0-proof1: version printed"

# A VERSION whose v-prefixed form does not start with v<digit> dies before any
# download.
new_sandbox invalid
OUT=$(HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" VERSION="not-a-version" \
    DSB_INSTALL_BASE_URL="$BASE" sh "$INSTALL_SH" 2>&1) && RC=0 || RC=$?
if [ "$RC" -ne 0 ]; then
    pass "invalid-version: nonzero exit"
else
    fail "invalid-version" "exited 0 for VERSION=not-a-version"
fi
assert_contains "$OUT" "Invalid VERSION: not-a-version" "invalid-version: clear message"
if [ -e "$SB_BIN" ] && [ -n "$(ls -A "$SB_BIN" 2>/dev/null)" ]; then
    fail "invalid-version: nothing installed" "INSTALL_DIR not empty: $(ls -A "$SB_BIN")"
else
    pass "invalid-version: nothing installed"
fi

# FINDING (recorded, not fixed): `VERSION=0.1` passes install.sh's `v[0-9]*`
# prefix check — the tag becomes v0.1 — and then the download 404s at
# /download/v0.1/open-build-0.1-<target>.tar.gz. That shape cannot reach a
# real release because release.yml's `version` job rejects a non-semver tag
# before anything builds ("release tag 'v0.1' is not a semver tag", pinned by
# scripts/check-release-tag-shape.py), so install.sh's lenient prefix check is
# a usability gap, not a release hazard. install.sh is not modified.
new_sandbox loose
OUT=$(HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" VERSION="0.1" \
    DSB_INSTALL_BASE_URL="$BASE" sh "$INSTALL_SH" 2>&1) && RC=0 || RC=$?
if [ "$RC" -ne 0 ]; then
    pass "loose-version-0.1: fails at download"
else
    fail "loose-version-0.1" "exited 0 for VERSION=0.1 (the fake tree has no v0.1 release)"
fi
assert_contains "$OUT" "Downloading open-build-0.1-$HOST.tar.gz" "loose-version-0.1: passed the prefix check, then built a v0.1 URL"
assert_not_contains "$OUT" "Installed v" "loose-version-0.1: no install reported"
if [ -e "$SB_BIN" ] && [ -n "$(ls -A "$SB_BIN" 2>/dev/null)" ]; then
    fail "loose-version-0.1: nothing installed" "INSTALL_DIR not empty: $(ls -A "$SB_BIN")"
else
    pass "loose-version-0.1: nothing installed"
fi

# ---------------------------------------------------------------------------
# Case 2: checksum mismatch — abort, install nothing
# ---------------------------------------------------------------------------

new_sandbox mismatch
OUT=$(HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" VERSION="$FAKE_VERSION" \
    DSB_INSTALL_BASE_URL="$BASE_BAD" sh "$INSTALL_SH" 2>&1) && RC=0 || RC=$?
if [ "$RC" -ne 0 ]; then
    pass "checksum-mismatch: nonzero exit"
else
    fail "checksum-mismatch" "script exited 0 despite corrupt tarball"
fi
assert_contains "$OUT" "Checksum mismatch" "checksum-mismatch: mismatch message"
if [ -e "$SB_BIN" ] && [ -n "$(ls -A "$SB_BIN" 2>/dev/null)" ]; then
    fail "checksum-mismatch: nothing installed" "INSTALL_DIR not empty: $(ls -A "$SB_BIN")"
else
    pass "checksum-mismatch: nothing installed"
fi

# ---------------------------------------------------------------------------
# Case 3: missing platform
# ---------------------------------------------------------------------------

# 3a: unsupported OS via test hook
new_sandbox bados
OUT=$(HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" VERSION="$FAKE_VERSION" \
    DSB_INSTALL_TEST_UNAME_S=SunOS DSB_INSTALL_BASE_URL="$BASE" sh "$INSTALL_SH" 2>&1) && RC=0 || RC=$?
if [ "$RC" -ne 0 ]; then
    pass "unsupported-os: nonzero exit"
else
    fail "unsupported-os" "exited 0 for SunOS"
fi
assert_contains "$OUT" "Unsupported platform" "unsupported-os: clear error"
assert_contains "$OUT" "SunOS" "unsupported-os: names the OS"

# 3b: tarball 404 for the host target (tree lacks the host tarball)
TREE_NOHOST=$(mktemp -d "${TMPDIR:-/tmp}/dsb-test-nohost.XXXXXX")
mkdir -p "$TREE_NOHOST/download/v$FAKE_VERSION"
cp "$TREE/download/v$FAKE_VERSION/SHA256SUMS" "$TREE_NOHOST/download/v$FAKE_VERSION/SHA256SUMS"
cp "$TREE/install.sh" "$TREE_NOHOST/install.sh"
stop_server
start_server "$TREE_NOHOST"
new_sandbox nohost
OUT=$(HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" VERSION="$FAKE_VERSION" \
    DSB_INSTALL_BASE_URL="$BASE" sh "$INSTALL_SH" 2>&1) && RC=0 || RC=$?
if [ "$RC" -ne 0 ]; then
    pass "tarball-404: nonzero exit"
else
    fail "tarball-404" "exited 0 despite missing tarball"
fi
assert_contains "$OUT" "error" "tarball-404: error surfaced"
if [ -e "$SB_BIN" ] && [ -n "$(ls -A "$SB_BIN" 2>/dev/null)" ]; then
    fail "tarball-404: nothing installed" "INSTALL_DIR not empty"
else
    pass "tarball-404: nothing installed"
fi
# Restore the good tree on the main port for the remaining cases.
stop_server
start_server "$TREE"

# ---------------------------------------------------------------------------
# Case 4: uninstall
# ---------------------------------------------------------------------------

new_sandbox uninstall
HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" VERSION="$FAKE_VERSION" \
    DSB_INSTALL_BASE_URL="$BASE" sh "$INSTALL_SH" >/dev/null 2>&1 || true
[ -x "$SB_BIN/open-build" ] || fail "uninstall: setup" "binary missing before uninstall"
[ -L "$SB_BIN/ob" ] || fail "uninstall: setup" "ob shortcut missing before uninstall"
[ -L "$SB_BIN/dsb" ] || fail "uninstall: setup" "dsb shortcut missing before uninstall"
OUT=$(HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" DSB_INSTALL_BASE_URL="$BASE" sh "$INSTALL_SH" --uninstall 2>&1) && RC=0 || RC=$?
if [ "$RC" -eq 0 ] && [ ! -e "$SB_BIN/open-build" ]; then
    pass "uninstall: removes binary"
else
    fail "uninstall: removes binary" "rc=$RC"
fi
if [ ! -e "$SB_BIN/ob" ] && [ ! -L "$SB_BIN/ob" ]; then
    pass "uninstall: removes ob shortcut"
else
    fail "uninstall: removes ob shortcut" "ob still present at $SB_BIN/ob"
fi
if [ ! -e "$SB_BIN/dsb" ] && [ ! -L "$SB_BIN/dsb" ]; then
    pass "uninstall: removes dsb shortcut"
else
    fail "uninstall: removes dsb shortcut" "dsb still present at $SB_BIN/dsb"
fi
assert_not_contains "$OUT" "http" "uninstall: no network (no URL in output)"
OUT=$(HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" sh "$INSTALL_SH" --uninstall 2>&1) && RC=0 || RC=$?
if [ "$RC" -eq 0 ]; then
    pass "uninstall: idempotent when absent"
else
    fail "uninstall: idempotent when absent" "rc=$RC"
fi

# Symlinks that we did not create (points elsewhere) are left alone.
new_sandbox foreignlink
mkdir -p "$SB_BIN"
ln -s /bin/true "$SB_BIN/ob"
ln -s /bin/true "$SB_BIN/dsb"
HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" sh "$INSTALL_SH" --uninstall >/dev/null 2>&1 || true
if [ -L "$SB_BIN/ob" ] && [ "$(readlink "$SB_BIN/ob")" = "/bin/true" ]; then
    pass "uninstall: preserves a foreign ob symlink"
else
    fail "uninstall: preserves a foreign ob symlink" "an unrelated ob symlink was removed"
fi
if [ -L "$SB_BIN/dsb" ] && [ "$(readlink "$SB_BIN/dsb")" = "/bin/true" ]; then
    pass "uninstall: preserves a foreign dsb symlink"
else
    fail "uninstall: preserves a foreign dsb symlink" "an unrelated dsb symlink was removed"
fi

# ---------------------------------------------------------------------------
# Case 5: rerun-to-update
# ---------------------------------------------------------------------------

new_sandbox update
HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" VERSION="$FAKE_VERSION" \
    DSB_INSTALL_BASE_URL="$BASE" sh "$INSTALL_SH" >/dev/null 2>&1
HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" VERSION="$FAKE_VERSION_2" \
    DSB_INSTALL_BASE_URL="$BASE" sh "$INSTALL_SH" >/dev/null 2>&1
V2=$(HOME="$SB_HOME" "$SB_BIN/open-build" --version)
case "$V2" in
    *"$FAKE_VERSION_2"*) pass "rerun-update: binary replaced with new version" ;;
    *) fail "rerun-update" "expected $FAKE_VERSION_2 in $V2" ;;
esac
if [ -L "$SB_BIN/ob" ]; then
    OB_V2=$(HOME="$SB_HOME" "$SB_BIN/ob" --version)
    case "$OB_V2" in
        *"$FAKE_VERSION_2"*) pass "rerun-update: ob shortcut survives and updates" ;;
        *) fail "rerun-update: ob shortcut survives and updates" "got: $OB_V2" ;;
    esac
else
    fail "rerun-update: ob shortcut survives and updates" "ob symlink missing after update"
fi
if [ -L "$SB_BIN/dsb" ]; then
    DSB_V2=$(HOME="$SB_HOME" "$SB_BIN/dsb" --version)
    case "$DSB_V2" in
        *"$FAKE_VERSION_2"*) pass "rerun-update: dsb shortcut survives and updates" ;;
        *) fail "rerun-update: dsb shortcut survives and updates" "got: $DSB_V2" ;;
    esac
else
    fail "rerun-update: dsb shortcut survives and updates" "dsb symlink missing after update"
fi

# ---------------------------------------------------------------------------
# Case 6: unwritable INSTALL_DIR — clear failure, no sudo suggestion
# ---------------------------------------------------------------------------

new_sandbox ro
mkdir -p "$SB_BIN"
chmod 555 "$SB_BIN"
OUT=$(HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" VERSION="$FAKE_VERSION" \
    DSB_INSTALL_BASE_URL="$BASE" sh "$INSTALL_SH" 2>&1) && RC=0 || RC=$?
chmod 755 "$SB_BIN"
if [ "$RC" -ne 0 ]; then
    pass "unwritable-dir: nonzero exit"
else
    fail "unwritable-dir" "exited 0 despite read-only INSTALL_DIR"
fi
assert_contains "$OUT" "not writable" "unwritable-dir: clear message"
assert_not_contains "$OUT" "sudo" "unwritable-dir: no sudo suggestion"

# ---------------------------------------------------------------------------
# Case 7: a pre-existing real file named `dsb` is never clobbered
# ---------------------------------------------------------------------------

new_sandbox existingfile
mkdir -p "$SB_BIN"
printf '#!/bin/sh\necho user-owned\n' >"$SB_BIN/dsb"
chmod +x "$SB_BIN/dsb"
OUT=$(HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" VERSION="$FAKE_VERSION" \
    PATH="$SB_BIN:/usr/bin:/bin" DSB_INSTALL_BASE_URL="$BASE" sh "$INSTALL_SH" 2>&1) || true
assert_contains "$OUT" "not a symlink" "existing-dsb-file: warns and skips"
assert_not_contains "$OUT" "Run it as: dsb" "existing-dsb-file: no shortcut claim"
if [ -x "$SB_BIN/open-build" ] && [ ! -L "$SB_BIN/dsb" ]; then
    pass "existing-dsb-file: binary installed, user file preserved"
else
    fail "existing-dsb-file: binary installed, user file preserved" "dsb replaced or binary missing"
fi
HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" sh "$INSTALL_SH" --uninstall >/dev/null 2>&1 || true
if [ -f "$SB_BIN/dsb" ] && [ ! -L "$SB_BIN/dsb" ]; then
    pass "existing-dsb-file: user file untouched by uninstall"
else
    fail "existing-dsb-file: user file untouched by uninstall" "the user's dsb file was removed"
fi

# ---------------------------------------------------------------------------
# Case 7b: a pre-existing real file named `ob` is never clobbered
# ---------------------------------------------------------------------------

new_sandbox existingobfile
mkdir -p "$SB_BIN"
printf '#!/bin/sh\necho user-owned-ob\n' >"$SB_BIN/ob"
chmod +x "$SB_BIN/ob"
OUT=$(HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" VERSION="$FAKE_VERSION" \
    PATH="$SB_BIN:/usr/bin:/bin" DSB_INSTALL_BASE_URL="$BASE" sh "$INSTALL_SH" 2>&1) || true
assert_contains "$OUT" "not a symlink" "existing-ob-file: warns and skips"
assert_not_contains "$OUT" "Run it as: ob" "existing-ob-file: no ob shortcut claim"
if [ -x "$SB_BIN/open-build" ] && [ ! -L "$SB_BIN/ob" ] && grep -q user-owned-ob "$SB_BIN/ob"; then
    pass "existing-ob-file: binary installed, user file preserved"
else
    fail "existing-ob-file: binary installed, user file preserved" "ob replaced or binary missing"
fi
HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" sh "$INSTALL_SH" --uninstall >/dev/null 2>&1 || true
if [ -f "$SB_BIN/ob" ] && [ ! -L "$SB_BIN/ob" ]; then
    pass "existing-ob-file: user file untouched by uninstall"
else
    fail "existing-ob-file: user file untouched by uninstall" "the user's ob file was removed"
fi

# ---------------------------------------------------------------------------
# Case 8: a pre-existing foreign `dsb` symlink is never clobbered
# ---------------------------------------------------------------------------

new_sandbox foreignsymlink
mkdir -p "$SB_BIN"
ln -s /bin/true "$SB_BIN/dsb"
OUT=$(HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" VERSION="$FAKE_VERSION" \
    PATH="$SB_BIN:/usr/bin:/bin" DSB_INSTALL_BASE_URL="$BASE" sh "$INSTALL_SH" 2>&1) || true
assert_contains "$OUT" "points to" "existing-dsb-symlink: warns and skips"
assert_not_contains "$OUT" "Run it as: dsb" "existing-dsb-symlink: no shortcut claim"
if [ -x "$SB_BIN/open-build" ] && [ -L "$SB_BIN/dsb" ] \
    && [ "$(readlink "$SB_BIN/dsb")" = "/bin/true" ]; then
    pass "existing-dsb-symlink: binary installed, foreign symlink preserved"
else
    fail "existing-dsb-symlink: binary installed, foreign symlink preserved" "dsb was replaced"
fi

# ---------------------------------------------------------------------------
# Case 8b: a pre-existing foreign `ob` symlink is never clobbered
# ---------------------------------------------------------------------------

new_sandbox foreignobsymlink
mkdir -p "$SB_BIN"
ln -s /bin/true "$SB_BIN/ob"
OUT=$(HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" VERSION="$FAKE_VERSION" \
    PATH="$SB_BIN:/usr/bin:/bin" DSB_INSTALL_BASE_URL="$BASE" sh "$INSTALL_SH" 2>&1) || true
assert_contains "$OUT" "points to" "existing-ob-symlink: warns and skips"
assert_not_contains "$OUT" "Run it as: ob" "existing-ob-symlink: no ob shortcut claim"
if [ -x "$SB_BIN/open-build" ] && [ -L "$SB_BIN/ob" ] \
    && [ "$(readlink "$SB_BIN/ob")" = "/bin/true" ]; then
    pass "existing-ob-symlink: binary installed, foreign symlink preserved"
else
    fail "existing-ob-symlink: binary installed, foreign symlink preserved" "ob was replaced"
fi

# ---------------------------------------------------------------------------
# Case 8c: a suffix-impostor `ob` symlink is never treated as owned
# ---------------------------------------------------------------------------

new_sandbox suffiximpostor
mkdir -p "$SB_BIN"
ln -s /usr/bin/not-open-build "$SB_BIN/ob"
OUT=$(HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" VERSION="$FAKE_VERSION" \
    PATH="$SB_BIN:/usr/bin:/bin" DSB_INSTALL_BASE_URL="$BASE" sh "$INSTALL_SH" 2>&1) || true
assert_contains "$OUT" "points to" "suffix-impostor: warns and skips"
assert_not_contains "$OUT" "Run it as: ob" "suffix-impostor: no ob shortcut claim"
if [ -x "$SB_BIN/open-build" ] && [ -L "$SB_BIN/ob" ] \
    && [ "$(readlink "$SB_BIN/ob")" = "/usr/bin/not-open-build" ]; then
    pass "suffix-impostor: binary installed, impostor symlink preserved"
else
    fail "suffix-impostor: binary installed, impostor symlink preserved" "ob was replaced"
fi
HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" sh "$INSTALL_SH" --uninstall >/dev/null 2>&1 || true
if [ -L "$SB_BIN/ob" ] && [ "$(readlink "$SB_BIN/ob")" = "/usr/bin/not-open-build" ]; then
    pass "suffix-impostor: uninstall preserves impostor symlink"
else
    fail "suffix-impostor: uninstall preserves impostor symlink" "impostor symlink was removed"
fi

# ---------------------------------------------------------------------------
# Case 8d: an `ob` symlink to a directory is never followed or clobbered
# ---------------------------------------------------------------------------

new_sandbox symlinkdir
mkdir -p "$SB_BIN" "$SB_HOME/elsewhere/open-build"
ln -s "$SB_HOME/elsewhere/open-build" "$SB_BIN/ob"
OUT=$(HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" VERSION="$FAKE_VERSION" \
    PATH="$SB_BIN:/usr/bin:/bin" DSB_INSTALL_BASE_URL="$BASE" sh "$INSTALL_SH" 2>&1) || true
assert_contains "$OUT" "points to" "symlink-to-dir: warns and skips"
assert_not_contains "$OUT" "Run it as: ob" "symlink-to-dir: no ob shortcut claim"
if [ -x "$SB_BIN/open-build" ] && [ -L "$SB_BIN/ob" ] \
    && [ "$(readlink "$SB_BIN/ob")" = "$SB_HOME/elsewhere/open-build" ] \
    && [ ! -e "$SB_HOME/elsewhere/open-build/open-build" ]; then
    pass "symlink-to-dir: binary installed, symlink preserved, nothing created inside"
else
    fail "symlink-to-dir: binary installed, symlink preserved, nothing created inside" "ob was replaced or followed"
fi
HOME="$SB_HOME" INSTALL_DIR="$SB_BIN" sh "$INSTALL_SH" --uninstall >/dev/null 2>&1 || true
if [ -L "$SB_BIN/ob" ] && [ "$(readlink "$SB_BIN/ob")" = "$SB_HOME/elsewhere/open-build" ]; then
    pass "symlink-to-dir: uninstall preserves symlink"
else
    fail "symlink-to-dir: uninstall preserves symlink" "symlink was removed"
fi

# ---------------------------------------------------------------------------
# Summary
# ---------------------------------------------------------------------------

say ""
if [ "$FAIL" -eq 0 ]; then
    say "ALL PASS (${PASS}/${PASS} assertions)"
    exit 0
else
    say "FAILED: $FAIL of $((PASS + FAIL)) assertions ($FAILED_NAMES)"
    exit 1
fi