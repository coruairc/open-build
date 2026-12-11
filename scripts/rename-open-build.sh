#!/bin/sh
# rename-open-build.sh — Phase 8 rename codemod (dry-run by default).
#
# Renames the user-visible product surface and retires the internal GROK_*
# environment names:
#
#   deepseek-build      -> open-build        (binary, docs, URLs, ACP namespace)
#   DeepSeek Build      -> Open Build        (prose title case)
#   DeepseekBuild       -> OpenBuild         (Homebrew formula class)
#   deepseek_build      -> open_build        (snake_case)
#   DEEPSEEK_BUILD_     -> OPEN_BUILD_       (product env prefix)
#   DEEPSEEK_BUILD      -> OPEN_BUILD        (bare prefix constant)
#   .deepseek           -> .ob               (project-scoped config dir; boundary only)
#   GROK_               -> OPEN_BUILD_       (internal env names, with allowlist)
#
# The full mapping, exceptions and per-area counts live in
#   .planning/phases/08-rename-foundation-internal-grok-codemod/08-RENAME-INVENTORY.md
#
# Deliberately NOT renamed here:
#   - DEEPSEEK_API_KEY, ANTHROPIC_API_KEY, OPENAI_API_KEY, other vendor keys
#   - the provider/model token "deepseek" (api.deepseek.com, deepseek-v4-pro,
#     deepseek_day.rs themes, scripts/evals/prompts/short-deepseek.md, ...)
#   - internal xai-grok-* crate/package names and lowercase grok_build/grok-build
#     toolset and agent names (decision D2)
#   - the persisted xai:grok-build:conversation-group: namespace
#   - the dsb command alias (installer work, not a global text rename; dsb stays
#     a deprecated alias for one release and branch names dsb/* are historical)
#   - historical evidence/planning docs, license/attribution files, the internal
#     GROK_* snapshot doc, the unshipped upstream npm/grok package, and the
#     first-party credential redaction list
#   - legacy compatibility literals: ~/.deepseek-build and .deepseek/.grok read
#     fallbacks, the _deepseek-build/ persisted-session namespace, GROK_VERSION
#     release stamping, and the GROK_* names kept for negative/security tests.
#
# Usage:
#   scripts/rename-open-build.sh [--dry-run] [--verbose]
#       Print what would change; modify nothing. Exit 0.
#   scripts/rename-open-build.sh --check [--verbose]
#       Exit 1 if any old-name line remains outside the documented allowlist.
#   scripts/rename-open-build.sh --write [--allow-dirty] [--verbose]
#       Apply the content rewrite and the file renames. Refuses to run when
#       tracked files are already modified unless --allow-dirty is given.
#
# Exit codes: 0 ok/dry-run, 1 check failures, 2 usage or tooling, 3 dirty tree.
#
# Requirements: git, perl. Byte-safe: LC_ALL=C and perl in byte mode.
# Operates on git-tracked files only (git grep); commit or stage WIP first.

set -eu
LC_ALL=C
export LC_ALL

MODE=dry-run
VERBOSE=0
ALLOW_DIRTY=0

usage() {
    cat <<'EOF'
rename-open-build.sh — Phase 8 rename codemod (dry-run by default).

Usage:
  scripts/rename-open-build.sh [--dry-run] [--verbose]
  scripts/rename-open-build.sh --check [--verbose]
  scripts/rename-open-build.sh --write [--allow-dirty] [--verbose]

Modes:
  --dry-run   Print planned content changes and file renames; write nothing.
  --check     Exit 1 if any old-name line remains outside the allowlist.
  --write     Apply the content rewrite and the git mv file renames.

The mapping, exceptions and per-area counts are documented in
.planning/phases/08-rename-foundation-internal-grok-codemod/08-RENAME-INVENTORY.md
EOF
}

die() {
    printf 'rename-open-build: %s\n' "$*" >&2
    exit 2
}

note() {
    printf '%s\n' "$*"
}

while [ "$#" -gt 0 ]; do
    case "$1" in
        --dry-run) MODE='dry-run' ;;
        --check) MODE='check' ;;
        --write) MODE='write' ;;
        --allow-dirty) ALLOW_DIRTY=1 ;;
        --verbose|-v) VERBOSE=1 ;;
        --help|-h) usage; exit 0 ;;
        *) die "unknown argument: $1 (try --help)" ;;
    esac
    shift
done

ROOT=$(git rev-parse --show-toplevel 2>/dev/null) || die "not inside a git repository"
cd "$ROOT" || die "cannot cd to repository root: $ROOT"
BASE=$(git rev-parse --short HEAD 2>/dev/null) || die "cannot read HEAD"

# --- exclusions -----------------------------------------------------------
#
# These paths are never read or written. Pathspecs are passed to every
# git-grep call. Keep this list in sync with the inventory's exclusion table.
with_pathspecs() {
    "$@" -- . \
        ':(exclude).git/**' \
        ':(exclude)target/**' \
        ':(exclude)third_party/**' \
        ':(exclude)LICENSE' \
        ':(exclude)NOTICE' \
        ':(exclude)THIRD-PARTY-NOTICES' \
        ':(exclude)crates/codegen/xai-grok-tools/THIRD_PARTY_NOTICES.md' \
        ':(exclude)docs/LICENSE-AUDIT.md' \
        ':(exclude)docs/license-deny-report.txt' \
        ':(exclude)docs/INTERNAL-GROK-ENV-NAMES.md' \
        ':(exclude)docs/evidence/**' \
        ':(exclude).planning/**' \
        ':(exclude)AGENTS.md' \
        ':(exclude)DECISIONS.md' \
        ':(exclude)PLAN.md' \
        ':(exclude)KNOWN-ISSUES.md' \
        ':(exclude)CHANGELOG.md' \
        ':(exclude)HANDOFF-*.md' \
        ':(exclude)docs/DROPPED-TESTS.md' \
        ':(exclude)docs/TUNING.md' \
        ':(exclude)docs/acceptance-2026-11-26.md' \
        ':(exclude)crates/codegen/xai-grok-shell/CHANGELOG.md' \
        ':(exclude)crates/codegen/xai-grok-shell/changelogs/**' \
        ':(exclude)crates/codegen/xai-grok-pager/npm/**' \
        ':(exclude)crates/codegen/xai-grok-env/src/registry.rs' \
        ':(exclude)scripts/check-egress.sh' \
        ':(exclude)scripts/egress-check.sh' \
        ':(exclude)scripts/rename-open-build.sh'
}

grep_all() {
    # -I skips binary files: the codemod never rewrites non-text fixtures.
    with_pathspecs git grep -I "$@"
}

# --- line-level allowlist -------------------------------------------------
#
# Lines matching this ERE are skipped by both --write and --check. They are
# deliberate old-name sites: legacy read fallbacks, negative/security tests,
# persisted-session dual-read seams, credential redaction lists, migration
# messages, and gate-allow markers. See the inventory's allowlist table.
# The value is intentionally literal: it is consumed as a regex by awk/perl.
# shellcheck disable=SC2089
PROTECT_RE='GROK_HOME|GROK_SANDBOX|GROK_API_KEY|GROK_CODE_XAI_API_KEY|GROK_AUTH_PATH|GROK_EXTRA_AUTH_KEY|GROK_MANAGED_CONFIG|GROK_TRACE_UPLOAD|GROK_VERSION|_deepseek-build|deepseek-build/session/close|DEEPSEEK_BUILD_API_KEY|DEEPSEEK_BUILD_AUTH|remove_var.*DEEPSEEK_BUILD|EnvGuard::unset.*DEEPSEEK_BUILD|env_remove.*DEEPSEEK_BUILD|unset .*DEEPSEEK_BUILD|^[[:space:]]*"DEEPSEEK_BUILD_[A-Z0-9_]+",?[[:space:]]*$|egress-allow:|LEGACY_TOKENS|legacy-branding|legacy-rename|migration|Migration|MIGRATION|deprecated|Deprecated|DEPRECATED'
# shellcheck disable=SC2090
export PROTECT_RE

# All rename triggers, used to select candidate files for --write.
ALL_PAT='deepseek-build|DeepSeek Build|DeepseekBuild|deepseek_build|DEEPSEEK_BUILD|\.deepseek([^A-Za-z0-9_.-]|$)|GROK_[A-Z0-9_]+'

# --- helpers --------------------------------------------------------------

count_lines() {
    # count_lines <text>
    if [ -z "$1" ]; then
        printf '0'
    else
        printf '%s\n' "$1" | wc -l | tr -d ' '
    fi
}

count_files() {
    if [ -z "$1" ]; then
        printf '0'
    else
        printf '%s\n' "$1" | sort -u | wc -l | tr -d ' '
    fi
}

# hit_lines <pattern>: print unprotected matching lines (path:line:content).
hit_lines() {
    _pat=$1
    grep_all -n -E "$_pat" 2>/dev/null | awk -v prot="$PROTECT_RE" '
        {
            content = $0
            sub(/^[^:]*:[0-9]+:/, "", content)
            if (content ~ prot) next
            print
        }
    ' || true
}

# allowlisted_lines <pattern>: print the count of protected matching lines.
allowlisted_count() {
    _pat=$1
    grep_all -n -E "$_pat" 2>/dev/null | awk -v prot="$PROTECT_RE" '
        {
            content = $0
            sub(/^[^:]*:[0-9]+:/, "", content)
            if (content ~ prot) n++
        }
        END { print n + 0 }
    ' || true
}

# candidate_files <pattern>: unprotected candidate files (may still only have
# protected lines; --write skips those lines, --check re-filters).
candidate_files() {
    _pat=$1
    grep_all -l -E "$_pat" 2>/dev/null || true
}

report_pattern() {
    _label=$1
    _pat=$2
    _hits=$(hit_lines "$_pat")
    _files=$(candidate_files "$_pat")
    _allowed=$(allowlisted_count "$_pat")
    note "  $_label: $(count_lines "$_hits") unprotected line(s) in $(count_files "$_files") candidate file(s); $_allowed protected line(s)"
    if [ "$VERBOSE" -eq 1 ] && [ -n "$_hits" ]; then
        printf '%s\n' "$_hits" | sed 's/^/    /'
    fi
}

# --- file renames ---------------------------------------------------------

rename_path() {
    _old=$1
    _new=$2
    if [ -e "$_old" ] && [ -e "$_new" ]; then
        if [ "$MODE" = check ]; then
            note "FAIL rename: both $_old and $_new exist"
        else
            note "rename: both $_old and $_new exist; resolve by hand"
        fi
        RENAME_ERRORS=$((RENAME_ERRORS + 1))
        return 0
    fi
    if [ -e "$_old" ]; then
        case "$MODE" in
            write)
                git mv -- "$_old" "$_new" || die "git mv failed: $_old -> $_new"
                note "renamed: $_old -> $_new"
                ;;
            check)
                note "FAIL rename pending: $_old -> $_new"
                RENAME_ERRORS=$((RENAME_ERRORS + 1))
                ;;
            *)
                note "would rename: $_old -> $_new"
                ;;
        esac
    fi
}

do_renames() {
    rename_path \
        'packaging/homebrew/deepseek-build.rb' \
        'packaging/homebrew/open-build.rb'
    rename_path \
        'crates/codegen/xai-grok-pager/docs/user-guide/27-deepseek-build-clone.md' \
        'crates/codegen/xai-grok-pager/docs/user-guide/27-open-build-clone.md'
}

RENAME_ERRORS=0

# --- main -----------------------------------------------------------------

note "rename-open-build: mode=$MODE base=$BASE"

case "$MODE" in
    write)
        if [ "$ALLOW_DIRTY" -eq 0 ]; then
            _dirty=$(git status --porcelain --untracked-files=no)
            if [ -n "$_dirty" ]; then
                printf '%s\n' "refusing --write: tracked files are modified; commit/stash first or pass --allow-dirty" >&2
                printf '%s\n' "$_dirty" | sed 's/^/  /' >&2
                exit 3
            fi
        fi

        _files=$(candidate_files "$ALL_PAT")
        if [ -n "$_files" ]; then
            # Perl source, not shell: $ENV{PROTECT_RE} is expanded by perl.
            # shellcheck disable=SC2016
            grep_all -z -l -E "$ALL_PAT" 2>/dev/null | xargs -0 perl -pi -e '
                next if /$ENV{PROTECT_RE}/;
                s/DeepSeek Build/Open Build/g;
                s/DeepseekBuild/OpenBuild/g;
                s/deepseek_build/open_build/g;
                s/deepseek-build/open-build/g;
                s/DEEPSEEK_BUILD_/OPEN_BUILD_/g;
                s/DEEPSEEK_BUILD(?!_)/OPEN_BUILD/g;
                s/\.deepseek(?![A-Za-z0-9_.-])/.ob/g;
                s/GROK_/OPEN_BUILD_/g;
            ' || die "perl rewrite failed"
            note "processed $(count_files "$_files") candidate file(s)"
        else
            note "processed 0 files (idempotent: no matches)"
        fi
        do_renames
        note "done. Review with: git diff HEAD; then scripts/rename-open-build.sh --check"
        ;;

    check)
        _total=0
        note "checking for old-name lines outside the allowlist:"
        for _pair in \
            'product name|deepseek-build' \
            'title case|DeepSeek Build' \
            'camel case|DeepseekBuild' \
            'snake case|deepseek_build' \
            'env prefix|DEEPSEEK_BUILD' \
            'project dir|\.deepseek([^A-Za-z0-9_.-]|$)' \
            'GROK_ names|GROK_[A-Z0-9_]+'
        do
            _label=${_pair%%|*}
            _pat=${_pair#*|}
            _hits=$(hit_lines "$_pat")
            _n=$(count_lines "$_hits")
            _allowed=$(allowlisted_count "$_pat")
            note "  $_label: $_n unprotected line(s), $_allowed protected line(s)"
            if [ "$_n" -gt 0 ]; then
                _total=$((_total + _n))
                if [ "$VERBOSE" -eq 1 ]; then
                    printf '%s\n' "$_hits" | sed 's/^/    /'
                fi
            fi
        done
        do_renames
        if [ "$_total" -gt 0 ] || [ "$RENAME_ERRORS" -gt 0 ]; then
            printf '%s\n' "CHECK FAILED: $_total old-name line(s) outside the allowlist; $RENAME_ERRORS pending file rename(s)" >&2
            exit 1
        fi
        note "CHECK OK: no old-name occurrences outside the documented allowlist"
        ;;

    *)
        note "planned content changes (nothing is written):"
        report_pattern 'product name  deepseek-build -> open-build' 'deepseek-build'
        report_pattern 'title case    DeepSeek Build -> Open Build' 'DeepSeek Build'
        report_pattern 'camel case    DeepseekBuild -> OpenBuild' 'DeepseekBuild'
        report_pattern 'snake case    deepseek_build -> open_build' 'deepseek_build'
        report_pattern 'env prefix    DEEPSEEK_BUILD[_] -> OPEN_BUILD[_]' 'DEEPSEEK_BUILD'
        report_pattern 'project dir   .deepseek -> .ob (boundary only)' '\.deepseek([^A-Za-z0-9_.-]|$)'
        report_pattern 'GROK_ names   GROK_ -> OPEN_BUILD_ (allowlisted lines skipped)' 'GROK_[A-Z0-9_]+'
        note "planned file renames:"
        do_renames
        note "excluded: target/ .git/ third_party/ LICENSE NOTICE THIRD-PARTY-NOTICES"
        note "  license/attribution files, docs/evidence/, docs/INTERNAL-GROK-ENV-NAMES.md,"
        note "  .planning/, historical handoffs/changelogs, npm/grok/, credential registry,"
        note "  check-egress.sh, egress-check.sh (manual follow-ups; see the inventory)."
        note "not renamed by design: DEEPSEEK_API_KEY and vendor provider keys, deepseek"
        note "  (provider/model token), xai-grok-* crate names, grok_build toolset names,"
        note "  dsb alias, and the documented legacy read fallbacks."
        ;;
esac
