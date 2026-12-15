#!/usr/bin/env bash
#
# Egress policy guard for deepseek-build.
#
# Allowed network destinations (final allowlist):
#   1. the configured model provider (default https://api.deepseek.com)
#   2. user-configured MCP servers
#   3. loopback
#
# HARD gate: legacy xAI / telemetry / upload destinations. Must be zero
#   everywhere except attribution text (LICENSE / NOTICE / THIRD-PARTY-*).
#
#   A line may opt out with an auditable, reasoned marker:
#       egress-allow: <at least 8 characters of reason>
#   It is intended for test fixtures that must name a forbidden host to prove it
#   is rejected — never for production code. The marker is visible in review, so
#   weakening the gate requires a deliberate, explained line.
# SOFT report: the ACP `x.ai/*` namespace, `grok` branding and the legacy
#   product tokens `deepseek-build` / `DEEPSEEK_BUILD`. Cleared by the rebrand
#   slice; pass `--strict` to make it fatal (used after the rename).
#   A SOFT line is exempted whole-line ONLY by `egress-allow: .{8,}`. Every
#   other SOFT hit is filtered per token: only the audited legacy name itself
#   is stripped, using exact minimal forms (never to end-of-line) — the
#   branding-only tokens LEGACY_TOKENS / legacy-branding / legacy-rename, the
#   persisted-session seam, the bare quoted DEEPSEEK_BUILD_API_KEY /
#   DEEPSEEK_BUILD_AUTH names, exact env-scrub calls `EnvGuard::unset(
#   "DEEPSEEK_BUILD_*")` / `env_remove("DEEPSEEK_BUILD_*")` /
#   `remove_var("DEEPSEEK_BUILD_*")`, the two-token contexts
#   `env -u DEEPSEEK_BUILD` / `unset DEEPSEEK_BUILD` (only that literal prefix
#   is stripped; any trailing characters are re-scanned), and whole-line
#   scrub-array rows with no trailing comment. The residue is re-scanned with
#   the SOFT pattern; the line is reported if any SOFT token survives.
#   Incidental words such as `migration` or `deprecated` are NOT exemptions.
#   HARD has no such allowance except the narrow `egress-allow:` marker.
#
# Usage: scripts/check-egress.sh [--strict] [--self-test]
#   --self-test runs synthetic lines through the exact SOFT filter pipeline
#   (no repo scan) and asserts each expected flagged/exempt outcome.
#
# This is a bash script (see the shebang); the pipefail option, arrays, and
# `local`/array references below are intentional. The repo also lints scripts
# with `shellcheck --shell=sh` for consistency, so declare them here.
# shellcheck disable=SC3040,SC3030,SC3043,SC3054
set -euo pipefail

cd "$(dirname "$0")/.."
strict="${1:-}"

# Hosts/DSNs that must never appear.
HARD='api\.mixpanel\.com|sentry\.io|sentry\.dev|SENTRY_DSN|sentry::|auth\.x\.ai|accounts\.x\.ai|x\.ai/cli|code\.grok\.com|cli-chat-proxy|api\.x\.ai|grok\.com|gs://|s3://|/v1/storage'
# Branding / ACP namespace.
SOFT='x\.ai/|Grok Build|SpaceXAI|SuperGrok|grok-[0-9]|deepseek-build|DEEPSEEK_BUILD'

# Attribution and docs are allowed to name the upstream project.
EXCLUDES=(-g '!**/THIRD_PARTY*' -g '!**/THIRD-PARTY*' -g '!**/NOTICE*' -g '!**/LICENSE*' -g '!**/*.md' -g '!**/changelogs/**')

# The SOFT per-token filter: reads scan-style `path:line:content` lines (or
# bare lines in --self-test) and prints only the ones with a surviving SOFT
# token after the whole-line exemptions and exact minimal token strips.
soft_filter() {
  local pattern="${1:-$SOFT}"
  SOFT_PATTERN="$pattern" perl -ne '
    chomp;
    next if /^$/;
    next if /egress-allow: .{8,}/;
    next if /^[^:]+:[0-9]+:\s*"DEEPSEEK_BUILD_[A-Z0-9_]+",?\s*$/;
    my ($pre, $body) = /^([^:]+:[0-9]+:)(.*)$/ ? ($1, $2) : ("", $_);
    $body =~ s/EnvGuard::unset\("DEEPSEEK_BUILD_[A-Z0-9_]*"\)//g;
    $body =~ s/env_remove\("DEEPSEEK_BUILD_[A-Z0-9_]*"\)//g;
    $body =~ s/remove_var\("DEEPSEEK_BUILD_[A-Z0-9_]*"\)//g;
    $body =~ s/(?<=env -u )DEEPSEEK_BUILD//g;
    $body =~ s/(?<=unset )DEEPSEEK_BUILD//g;
    $body =~ s/"(?:DEEPSEEK_BUILD_API_KEY|DEEPSEEK_BUILD_AUTH)"//g;
    $body =~ s/LEGACY_TOKENS|legacy-branding|legacy-rename//g;
    $body =~ s/_deepseek-build//g;
    $body =~ s{deepseek-build/session/(?:update|close)}{}g;
    my $re = $ENV{SOFT_PATTERN};
    print "$_\n" if $body =~ /$re/i;
  '
}

# Offline regression set for the SOFT filter: each case is `want|line`, where
# want is flagged or exempt. Runs the exact soft_filter used by `scan`.
run_soft_selftest() {
  local n=0 ok=0 fail=0 want line out
  while IFS='|' read -r want line; do
    [ -n "${line:-}" ] || continue
    n=$((n + 1))
    out="$(printf '%s\n' "$line" | soft_filter "$SOFT")"
    if [ "$want" = "flagged" ]; then
      if [ -n "$out" ]; then
        ok=$((ok + 1))
      else
        echo "FAIL self-test: expected FLAGGED: $line" >&2
        fail=$((fail + 1))
      fi
    else
      if [ -z "$out" ]; then
        ok=$((ok + 1))
      else
        echo "FAIL self-test: expected EXEMPT: $line (got: $out)" >&2
        fail=$((fail + 1))
      fi
    fi
  done <<'CASES'
flagged|crates/x.rs:1:EnvGuard::unset("OPEN_BUILD_X"); let u = "grok-1";
flagged|crates/x.rs:1:env -u DEEPSEEK_BUILD_X cmd x.ai/y
flagged|crates/x.rs:1:remove_var("X"); f("grok-1"); remove_var("DEEPSEEK_BUILD_A");
flagged|crates/x.rs:1:"DEEPSEEK_BUILD_TOKEN", // see grok-1
flagged|crates/x.rs:1:"DEEPSEEK_BUILD_AUTH_TOKEN",  // see grok-1 and x.ai/
exempt|crates/x.rs:1:EnvGuard::unset("DEEPSEEK_BUILD_AUTH");
exempt|crates/x.rs:1:            "DEEPSEEK_BUILD_AUTH", // egress-allow: legacy-branding test-isolation scrub
exempt|crates/x.rs:1:            "DEEPSEEK_BUILD_CONFIG_PATH",
exempt|crates/x.rs:1:env -u DEEPSEEK_BUILD_AUTH cargo test
flagged|crates/x.rs:1:unset DEEPSEEK_BUILD_SPACEXAI
flagged|crates/x.rs:1:env -u DEEPSEEK_BUILD_SUPERGROK cmd
flagged|crates/x.rs:1:unset DEEPSEEK_BUILD_X.ai/
exempt|crates/x.rs:1:unset DEEPSEEK_BUILD_AUTH;
exempt|crates/x.rs:1:env -u DEEPSEEK_BUILD_API_KEY
CASES
  if [ "$fail" -ne 0 ]; then
    echo "SOFT-SELFTEST FAILED ($ok/$n)" >&2
    return 1
  fi
  echo "SOFT-SELFTEST OK ($ok/$n)"
}

scan() {
  local pattern="$1" mode="${2:-hard}"
  # A line may opt out with an auditable, reasoned marker:
  #     egress-allow: <at least 8 characters of reason>
  # It is for test fixtures that must name a forbidden host to prove it is
  # rejected — never for production code. The marker is visible in review.
  local allow='egress-allow: .{8,}'
  if [ "$mode" != "soft" ]; then
    # HARD path: only the whole-line audited marker exempts a line.
    if command -v rg >/dev/null 2>&1; then
      rg --no-heading -n -i -e "$pattern" crates prod third_party "${EXCLUDES[@]}" 2>/dev/null \
        | grep -vE "$allow" || true
    else
      grep -rIniE "$pattern" crates prod third_party 2>/dev/null \
        | grep -vE 'THIRD_PARTY|THIRD-PARTY|NOTICE|LICENSE|\.md:|changelogs/' \
        | grep -vE "$allow" || true
    fi
    return
  fi
  # SOFT path: whole-line exemption only for the deliberate audited marker;
  # otherwise soft_filter strips the audited legacy tokens/forms and re-scans.
  local hits
  if command -v rg >/dev/null 2>&1; then
    hits="$(rg --no-heading -n -i -e "$pattern" crates prod third_party "${EXCLUDES[@]}" 2>/dev/null || true)"
  else
    hits="$(grep -rIniE "$pattern" crates prod third_party 2>/dev/null \
      | grep -vE 'THIRD_PARTY|THIRD-PARTY|NOTICE|LICENSE|\.md:|changelogs/' || true)"
  fi
  [ -n "$hits" ] || return 0
  printf '%s\n' "$hits" | soft_filter "$pattern"
}

if [ "$strict" = "--self-test" ]; then
  run_soft_selftest || exit 1
  exit 0
fi

hard_hits="$(scan "$HARD")"
if [ -n "$hard_hits" ]; then
  echo "HARD EGRESS VIOLATION: forbidden destination/host strings found:" >&2
  printf '%s\n' "$hard_hits" | awk 'NR<=200 { print }' >&2
  echo >&2
  total=$(printf '%s\n' "$hard_hits" | wc -l)
  echo "($total hard hits total; allowed: api.deepseek.com + user MCP + loopback)" >&2
  exit 1
fi
echo "HARD egress gate: OK"

soft_hits="$(scan "$SOFT" soft)"
if [ -n "$soft_hits" ]; then
  total=$(printf '%s\n' "$soft_hits" | wc -l)
  echo "SOFT report: $total branding/ACP-namespace hits remain (must be 0 after rebrand)." >&2
  if [ "$strict" = "--strict" ]; then
    printf '%s\n' "$soft_hits" | awk 'NR<=100 { print }' >&2
    exit 1
  fi
else
  echo "SOFT egress gate: OK — 0 legacy branding hits"
fi
