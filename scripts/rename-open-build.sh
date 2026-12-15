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
#   scripts/rename-open-build.sh --self-test
#       Run the rewrite/check regression fixtures; modify nothing. Exit 0.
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
  scripts/rename-open-build.sh --self-test

Modes:
  --dry-run   Print planned content changes and file renames; write nothing.
  --check     Exit 1 if any old-name token remains outside the allowlist;
              every remaining line is printed with its old tokens.
  --write     Apply the content rewrite and the git mv file renames.
  --self-test Run the rewrite/check regression fixtures; write nothing.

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
        --self-test) MODE='self-test' ;;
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

# --- allowlist ------------------------------------------------------------
#
# Two exemption levels, both applied by --write and --check:
#
# PROTECT_RE marks explicit legacy lines: the trailing
# `egress-allow: legacy-branding <reason>` convention, the `LEGACY_TOKENS` /
# `legacy-branding` / `legacy-rename` markers, and credential-list rows whose
# old-name entries are audited copies of FIRST_PARTY_CREDENTIAL_ENV_VARS.
#
# PROTECT_LITERAL_RE is the token-level allowlist used only on those marker
# lines: the exact legacy values (the LEGACY_* constants in xai-grok-brand, the
# persisted-session namespace, and the audited credential/scrub names). The
# generic `deepseek-build` / `DEEPSEEK_BUILD` values count only when quoted as
# a whole; repo slugs, registry paths, asset names and `x-deepseek-build-*`
# headers on the same marker line are still renamed. Every other old-name token
# on a marker line — quoted or not — is rewritten and reported, so a marker
# cannot silently keep a runtime name such as DEEPSEEK_BUILD_HOOK_EVENT.
# Incidental words such as `migration` or `deprecated` are NOT markers, and a
# `set_var`/`remove_var` pair is renamed as a unit instead of being protected
# line by line.
#
# PROTECT_TOKEN_RE marks exact legacy/security names that may stay without a
# marker (negative tests, redaction fixtures, persisted-session seams, the
# one-release GROK_VERSION fallback and the legacy provider credential
# aliases). It is token-level, not line-level: a longer runtime name that
# merely starts with an allowlisted name (`GROK_MANAGED_CONFIG_URL`,
# `GROK_SANDBOX_MODE_*`, ...), and every other old token on the same line, are
# still rewritten and still fail --check.
#
# The values are intentionally literal: consumed as regexes by perl.
# shellcheck disable=SC2089
PROTECT_RE='egress-allow:.*(?:legacy|LEGACY)|LEGACY_TOKENS|legacy-branding|legacy-rename|^[[:space:]]*"DEEPSEEK_BUILD_(?:AUTH|DEPLOYMENT_KEY|TRACE_UPLOAD_CREDENTIALS_FILE)",?[[:space:]]*$'
# shellcheck disable=SC2089
PROTECT_LITERAL_RE='\.deepseek-build(?![A-Za-z0-9_-])|\.deepseek(?![A-Za-z0-9_.-])|(?<![A-Za-z0-9_])DEEPSEEK_BUILD_(?:API_KEY|AUTH|DEPLOYMENT_KEY|TRACE_UPLOAD_CREDENTIALS_FILE|CONFIG(?:_PATH)?|CLI_CHAT_PROXY_BASE_URL|MODELS_BASE_URL|MODELS_LIST_URL|XAI_API_BASE_URL|FEEDBACK_BASE_URL|MANAGED_CONFIG_URL|AUTH_PROVIDER_COMMAND|FEEDBACK_ENABLED|HOME)(?![A-Za-z0-9_])|(?<=["\x27])DEEPSEEK_BUILD(?=["\x27])|(?<=["\x27])deepseek-build(?=["\x27])|(?<![A-Za-z0-9_-])deepseek-build/session/(?:update|close)|/etc/deepseek-build'
# shellcheck disable=SC2089
PROTECT_TOKEN_RE='(?<![A-Za-z0-9_])(?:GROK_HOME|GROK_SANDBOX|GROK_API_KEY|GROK_CODE_XAI_API_KEY|GROK_AUTH_PATH|GROK_AGENT_DASHBOARD|GROK_EXTRA_AUTH_KEY|GROK_MANAGED_CONFIG|GROK_TRACE_UPLOAD|GROK_VERSION|_deepseek-build|deepseek-build/session/close|DEEPSEEK_BUILD_AUTH|DEEPSEEK_BUILD_API_KEY)(?![A-Za-z0-9_])'
# shellcheck disable=SC2090
export PROTECT_RE PROTECT_LITERAL_RE PROTECT_TOKEN_RE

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

# --- perl engine ----------------------------------------------------------
#
# One rewrite program (--write in place with RW_MODE=rewrite; --self-test as a
# stdin filter) and one scan program (--check/--dry-run). Both apply exactly
# the same protection rules, so --check reports what --write would change and
# an allowlisted token is the only token either mode leaves alone.

# shellcheck disable=SC2016
REWRITE_PERL=$(cat <<'PERL'
use strict;
use warnings;

my $marker = qr/$ENV{PROTECT_RE}/;
my $legacy = qr/$ENV{PROTECT_TOKEN_RE}/;
my $literal = qr/$ENV{PROTECT_LITERAL_RE}/;

sub subst {
    my ($ref) = @_;
    $$ref =~ s/DeepSeek Build/Open Build/g;
    $$ref =~ s/DeepseekBuild/OpenBuild/g;
    $$ref =~ s/deepseek_build/open_build/g;
    $$ref =~ s/deepseek-build/open-build/g;
    $$ref =~ s/DEEPSEEK_BUILD_/OPEN_BUILD_/g;
    $$ref =~ s/DEEPSEEK_BUILD(?!_)/OPEN_BUILD/g;
    $$ref =~ s/\.deepseek(?![A-Za-z0-9_.-])/.ob/g;
    $$ref =~ s/GROK_/OPEN_BUILD_/g;
}

$^I = '' if (($ENV{RW_MODE} // 'filter') eq 'rewrite');
while (my $line = <>) {
    my $marked = ($line =~ $marker) ? 1 : 0;
    my @parts = split /($legacy)/, $line, -1;
    for (my $i = 0; $i <= $#parts; $i += 2) {
        if ($marked) {
            # A marker vouches only for the exact legacy values on its line,
            # not for a runtime name beside them (quoted or not): keep the
            # literal matches, rewrite everything else.
            my @sub = split /($literal)/, $parts[$i], -1;
            for (my $j = 0; $j <= $#sub; $j += 2) {
                subst(\$sub[$j]);
            }
            $parts[$i] = join '', @sub;
        } else {
            subst(\$parts[$i]);
        }
    }
    print join '', @parts;
}
PERL
)

# shellcheck disable=SC2016
SCAN_PERL=$(cat <<'PERL'
use strict;
use warnings;

my $marker = qr/$ENV{PROTECT_RE}/;
my $legacy = qr/$ENV{PROTECT_TOKEN_RE}/;
my $literal = qr/$ENV{PROTECT_LITERAL_RE}/;
my $target = qr/$ENV{TARGET_RE}/;
my $kind = $ENV{SCAN_KIND} // 'hit';

# Drop exact legacy tokens everywhere, and exact legacy values on an explicit
# legacy line. Everything else is old-name evidence, even on a marker line.
sub remaining {
    my ($line) = @_;
    my $marked = ($line =~ $marker) ? 1 : 0;
    my @parts = split /($legacy)/, $line, -1;
    my $rest = '';
    for (my $i = 0; $i <= $#parts; $i += 2) {
        my $seg = $parts[$i];
        if ($marked) {
            my @sub = split /($literal)/, $seg, -1;
            my $keep = '';
            for (my $j = 0; $j <= $#sub; $j += 2) {
                $keep .= $sub[$j];
            }
            $seg = $keep;
        }
        $rest .= $seg;
    }
    return $rest;
}

my $count = 0;
while (my $line = <STDIN>) {
    chomp $line;
    my $prefix = '';
    if ($line =~ s/^([^:]*:[0-9]+:)//) {
        $prefix = $1;
    }
    my $rest = remaining($line);
    if ($kind eq 'allowed') {
        $count++ unless $rest =~ /$target/;
        next;
    }
    next unless $rest =~ /$target/;
    my (%seen, @tokens);
    while ($rest =~ /$target/g) {
        push @tokens, $& unless $seen{$&}++;
    }
    print $prefix, $line, "\t[remaining: ", join(', ', @tokens), "]\n";
}
print $count + 0 if $kind eq 'allowed';
PERL
)

# hit_lines <pattern>: print lines that still match <pattern> after removing
# exact allowlisted legacy tokens and quoted literals on explicit legacy lines,
# annotated with the old tokens that remain
# (path:line:content<TAB>[remaining: token, ...]).
hit_lines() {
    _pat=$1
    grep_all -n -E "$_pat" 2>/dev/null \
        | SCAN_KIND=hit TARGET_RE="$_pat" perl -e "$SCAN_PERL" || true
}

# allowlisted_count <pattern>: count matching lines whose old tokens are all
# protected (an exact legacy token or a quoted literal on a legacy marker line).
allowlisted_count() {
    _pat=$1
    grep_all -n -E "$_pat" 2>/dev/null \
        | SCAN_KIND=allowed TARGET_RE="$_pat" perl -e "$SCAN_PERL" || true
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
            # RW_MODE=rewrite makes the engine edit each candidate file in
            # place. The same engine and allowlist drive --check, so the two
            # modes cannot disagree about what is protected.
            #
            # Buffer the NUL-separated list first: xargs runs its command once
            # even with no input (and BSD xargs has no -r), so an empty list
            # would start perl with no files and make it read stdin.
            _targets=$(mktemp "${TMPDIR:-/tmp}/open-build-codemod.XXXXXX") \
                || die "mktemp failed"
            grep_all -z -l -E "$ALL_PAT" 2>/dev/null > "$_targets" || true
            if [ -s "$_targets" ]; then
                xargs -0 env RW_MODE=rewrite perl -e "$REWRITE_PERL" < "$_targets" \
                    || { rm -f "$_targets"; die "perl rewrite failed"; }
            fi
            rm -f "$_targets"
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
                # Report every remaining line and its tokens. A protected
                # token elsewhere on the line must never hide a runtime name
                # that --write would rename.
                printf '%s\n' "$_hits" | sed 's/^/    /'
            fi
        done
        do_renames
        if [ "$_total" -gt 0 ] || [ "$RENAME_ERRORS" -gt 0 ]; then
            printf '%s\n' "CHECK FAILED: $_total old-name line(s) outside the allowlist; $RENAME_ERRORS pending file rename(s)" >&2
            exit 1
        fi
        note "CHECK OK: no old-name occurrences outside the documented allowlist"
        ;;

    self-test)
        # Regression fixtures for the review finding that a protected
        # substring on a line used to suppress every rename on it while
        # --check still said CHECK OK. Each case runs the real rewrite or scan
        # engine, so the two modes are proven to agree.
        _fail=0
        _passed=0
        _cases=0
        _rewrite() {
            printf '%s\n' "$1" | RW_MODE=filter perl -e "$REWRITE_PERL"
        }
        _scan() {
            printf 'self-test:1:%s\n' "$1" \
                | SCAN_KIND=hit TARGET_RE="$2" perl -e "$SCAN_PERL"
        }
        _expect_rewrite() {
            _cases=$((_cases + 1))
            _got=$(_rewrite "$2")
            if [ "$_got" = "$3" ]; then
                _passed=$((_passed + 1))
            else
                printf 'FAIL rewrite: %s\n  in:   %s\n  want: %s\n  got:  %s\n' \
                    "$1" "$2" "$3" "$_got" >&2
                _fail=$((_fail + 1))
            fi
        }
        _expect_hit() {
            _cases=$((_cases + 1))
            if _scan "$2" "$3" | grep -q "$4"; then
                _passed=$((_passed + 1))
            else
                printf 'FAIL scan hit: %s (%s not reported in: %s)\n' \
                    "$1" "$4" "$2" >&2
                _fail=$((_fail + 1))
            fi
        }
        _expect_clean() {
            _cases=$((_cases + 1))
            _out=$(_scan "$2" "$3")
            if [ -z "$_out" ]; then
                _passed=$((_passed + 1))
            else
                printf 'FAIL scan clean: %s\n  %s\n' "$1" "$_out" >&2
                _fail=$((_fail + 1))
            fi
        }
        note "self-test: regression fixtures (rewrite and check agree)"
        # A runtime env row is renamed in code and docs together; an incidental
        # `deprecated` comment is not a legacy exemption.
        _row='            "DEEPSEEK_BUILD_HOOK_EVENT", // deprecated alias'
        _expect_rewrite 'runtime env row is renamed' "$_row" \
            '            "OPEN_BUILD_HOOK_EVENT", // deprecated alias'
        _expect_hit 'runtime env row is reported before the write' "$_row" \
            'DEEPSEEK_BUILD' 'DEEPSEEK_BUILD_HOOK_EVENT'
        _expect_clean 'rewritten runtime env row is clean' \
            '            "OPEN_BUILD_HOOK_EVENT", // deprecated alias' \
            'DEEPSEEK_BUILD'
        # A legacy literal on an explicit marker line is kept...
        _const='pub const LEGACY_CONFIG_DIR_NAME: &str = ".deepseek-build"; // egress-allow: legacy-branding read-only config-dir compatibility'
        _expect_rewrite 'marker line keeps its quoted literal' "$_const" "$_const"
        _expect_clean 'marker literal is not reported' "$_const" 'deepseek-build'
        # ...but a runtime name on that same line is rewritten, unquoted...
        _mixed='const X: &str = ".deepseek-build"; // DEEPSEEK_BUILD_HOOK_EVENT // egress-allow: legacy-branding fixture'
        _expect_rewrite 'marker line rewrites an unquoted runtime name' \
            "$_mixed" \
            'const X: &str = ".deepseek-build"; // OPEN_BUILD_HOOK_EVENT // egress-allow: legacy-branding fixture'
        _expect_hit 'unquoted runtime name is reported on a marker line' \
            "$_mixed" 'DEEPSEEK_BUILD' 'DEEPSEEK_BUILD_HOOK_EVENT'
        _expect_clean 'rewritten unquoted marker line is clean' \
            'const X: &str = ".deepseek-build"; // OPEN_BUILD_HOOK_EVENT // egress-allow: legacy-branding fixture' \
            'DEEPSEEK_BUILD'
        # ...and quoted. A marker must not keep a quoted runtime env name.
        _quoted='const X: &str = ".deepseek-build"; const y: &str = "DEEPSEEK_BUILD_HOOK_EVENT"; // egress-allow: legacy-branding fixture'
        _expect_rewrite 'marker line rewrites a quoted runtime name' \
            "$_quoted" \
            'const X: &str = ".deepseek-build"; const y: &str = "OPEN_BUILD_HOOK_EVENT"; // egress-allow: legacy-branding fixture'
        _expect_hit 'quoted runtime name is reported on a marker line' \
            "$_quoted" 'DEEPSEEK_BUILD' 'DEEPSEEK_BUILD_HOOK_EVENT'
        _expect_clean 'rewritten quoted marker line is clean' \
            'const X: &str = ".deepseek-build"; const y: &str = "OPEN_BUILD_HOOK_EVENT"; // egress-allow: legacy-branding fixture' \
            'DEEPSEEK_BUILD'
        # Repo/registry/asset/header forms are not legacy values: only the
        # exact quoted bare value stays on a marker line.
        _generic='const X: &str = "deepseek-build"; // coruairc/deepseek-build deepseek-build-1.0-x86_64.tar.gz x-deepseek-build-trace DEEPSEEK_BUILD-1.0.tar.gz // egress-allow: legacy-branding fixture'
        _expect_rewrite 'marker keeps only the exact quoted legacy value' \
            "$_generic" \
            'const X: &str = "deepseek-build"; // coruairc/open-build open-build-1.0-x86_64.tar.gz x-open-build-trace OPEN_BUILD-1.0.tar.gz // egress-allow: legacy-branding fixture'
        _expect_hit 'asset/registry forms are reported on a marker line' \
            "$_generic" 'deepseek-build' 'coruairc/deepseek-build'
        _expect_clean 'rewritten asset marker line is clean' \
            'const X: &str = "deepseek-build"; // coruairc/open-build open-build-1.0-x86_64.tar.gz x-open-build-trace OPEN_BUILD-1.0.tar.gz // egress-allow: legacy-branding fixture' \
            'deepseek-build'
        # The exact legacy scrub names stay; another runtime name on the same
        # marker line does not.
        _scrub='            "DEEPSEEK_BUILD_CONFIG_PATH", "DEEPSEEK_BUILD_MODELS_ENDPOINT", // egress-allow: legacy-branding test-isolation scrub'
        _expect_rewrite 'marker keeps exact legacy scrub names only' \
            "$_scrub" \
            '            "DEEPSEEK_BUILD_CONFIG_PATH", "OPEN_BUILD_MODELS_ENDPOINT", // egress-allow: legacy-branding test-isolation scrub'
        _scrub_cfg='            "DEEPSEEK_BUILD_XAI_API_BASE_URL", "DEEPSEEK_BUILD_FEEDBACK_BASE_URL", "DEEPSEEK_BUILD_MANAGED_CONFIG_URL", "DEEPSEEK_BUILD_AUTH_PROVIDER_COMMAND", "DEEPSEEK_BUILD_MODELS_ENDPOINT", // egress-allow: legacy-branding test-isolation scrub'
        _expect_rewrite 'marker keeps audited legacy config-scrub names only' \
            "$_scrub_cfg" \
            '            "DEEPSEEK_BUILD_XAI_API_BASE_URL", "DEEPSEEK_BUILD_FEEDBACK_BASE_URL", "DEEPSEEK_BUILD_MANAGED_CONFIG_URL", "DEEPSEEK_BUILD_AUTH_PROVIDER_COMMAND", "OPEN_BUILD_MODELS_ENDPOINT", // egress-allow: legacy-branding test-isolation scrub'
        # An allowlisted name protects only the exact token, not a runtime name
        # built on its prefix.
        _expect_rewrite 'longer runtime name is not covered by the prefix token' \
            'let u = std::env::var("GROK_MANAGED_CONFIG_URL");' \
            'let u = std::env::var("OPEN_BUILD_MANAGED_CONFIG_URL");'
        _expect_hit 'longer runtime name is reported' \
            'let u = std::env::var("GROK_MANAGED_CONFIG_URL");' \
            'GROK_MANAGED_CONFIG' 'GROK_MANAGED_CONFIG_URL'
        _expect_rewrite 'exact legacy token is kept' \
            'let u = std::env::var("GROK_MANAGED_CONFIG");' \
            'let u = std::env::var("GROK_MANAGED_CONFIG");'
        # The retired dashboard env name is kept for the negative test that
        # proves the branded-only reader ignores it.
        _expect_rewrite 'retired dashboard env token is kept' \
            'unsafe { std::env::set_var("GROK_AGENT_DASHBOARD", "0") };' \
            'unsafe { std::env::set_var("GROK_AGENT_DASHBOARD", "0") };'
        # A set/remove pair is one contract: both lines move together.
        _expect_rewrite 'set_var half of a home pair is renamed' \
            'std::env::set_var("DEEPSEEK_BUILD_HOME", p);' \
            'std::env::set_var("OPEN_BUILD_HOME", p);'
        _expect_rewrite 'remove_var half of a home pair is renamed' \
            'std::env::remove_var("DEEPSEEK_BUILD_HOME");' \
            'std::env::remove_var("OPEN_BUILD_HOME");'
        # Scrub arrays: an unmarked runtime row is renamed, a marker-bearing
        # legacy credential row is kept.
        _expect_rewrite 'unmarked scrub row is renamed' \
            '            "DEEPSEEK_BUILD_CURSOR_SKILLS_ENABLED",' \
            '            "OPEN_BUILD_CURSOR_SKILLS_ENABLED",'
        _cred='        "DEEPSEEK_BUILD_DEPLOYMENT_KEY",'
        _expect_rewrite 'credential audit row is kept' "$_cred" "$_cred"
        _expect_clean 'credential audit row is not reported' "$_cred" \
            'DEEPSEEK_BUILD'
        # Boundary cases: the provider token survives, the project dir moves.
        _expect_rewrite 'provider host is untouched' \
            'base_url = "https://api.deepseek.com"' \
            'base_url = "https://api.deepseek.com"'
        _expect_rewrite 'project dir moves to .ob' \
            'path = "repo/.deepseek/config.toml"' \
            'path = "repo/.ob/config.toml"'
        note "self-test: $_passed/$_cases case(s) passed"
        if [ "$_fail" -gt 0 ]; then
            printf 'SELF-TEST FAILED: %s case(s)\n' "$_fail" >&2
            exit 1
        fi
        note "SELF-TEST OK"
        ;;

    *)
        note "planned content changes (nothing is written):"
        report_pattern 'product name  deepseek-build -> open-build' 'deepseek-build'
        report_pattern 'title case    DeepSeek Build -> Open Build' 'DeepSeek Build'
        report_pattern 'camel case    DeepseekBuild -> OpenBuild' 'DeepseekBuild'
        report_pattern 'snake case    deepseek_build -> open_build' 'deepseek_build'
        report_pattern 'env prefix    DEEPSEEK_BUILD[_] -> OPEN_BUILD[_]' 'DEEPSEEK_BUILD'
        report_pattern 'project dir   .deepseek -> .ob (boundary only)' '\.deepseek([^A-Za-z0-9_.-]|$)'
        report_pattern 'GROK_ names   GROK_ -> OPEN_BUILD_ (exact legacy tokens kept)' 'GROK_[A-Z0-9_]+'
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
