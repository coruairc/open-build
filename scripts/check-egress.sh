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
#   SOFT exemptions are BRANDING-ONLY: they are the same audited legacy lines
#   that `scripts/rename-open-build.sh` skips via PROTECT_RE (markers, credential
#   aliases, the persisted-session seam and env-scrub rows). HARD has no such
#   allowance except the narrow `egress-allow:` marker.
#
# Usage: scripts/check-egress.sh [--strict]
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

# The audited legacy-branding allowlist (mirrors scripts/rename-open-build.sh's
# PROTECT_RE alternatives). It applies to the SOFT scan only, never to HARD.
SOFT_ALLOW='LEGACY_TOKENS|legacy-branding|legacy-rename|_deepseek-build|deepseek-build/session/close|DEEPSEEK_BUILD_API_KEY|DEEPSEEK_BUILD_AUTH|remove_var.*DEEPSEEK_BUILD|EnvGuard::unset.*DEEPSEEK_BUILD|env_remove.*DEEPSEEK_BUILD|unset .*DEEPSEEK_BUILD|[[:space:]]*"DEEPSEEK_BUILD_[A-Z0-9_]+",?[[:space:]]*$|migration|Migration|MIGRATION|deprecated|Deprecated|DEPRECATED'

# Attribution and docs are allowed to name the upstream project.
EXCLUDES=(-g '!**/THIRD_PARTY*' -g '!**/THIRD-PARTY*' -g '!**/NOTICE*' -g '!**/LICENSE*' -g '!**/*.md' -g '!**/changelogs/**')

scan() {
  local pattern="$1" mode="${2:-hard}"
  # A line may opt out with an auditable, reasoned marker:
  #     egress-allow: <at least 8 characters of reason>
  # It is for test fixtures that must name a forbidden host to prove it is
  # rejected — never for production code. The marker is visible in review.
  # The SOFT scan additionally accepts the branding-only legacy allowlist;
  # HARD never does.
  local allow='egress-allow: .{8,}'
  if [ "$mode" = "soft" ]; then
    allow="$allow|$SOFT_ALLOW"
  fi
  if command -v rg >/dev/null 2>&1; then
    rg --no-heading -n -i -e "$pattern" crates prod third_party "${EXCLUDES[@]}" 2>/dev/null \
      | grep -vE "$allow" || true
  else
    grep -rIniE "$pattern" crates prod third_party 2>/dev/null \
      | grep -vE 'THIRD_PARTY|THIRD-PARTY|NOTICE|LICENSE|\.md:|changelogs/' \
      | grep -vE "$allow" || true
  fi
}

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
