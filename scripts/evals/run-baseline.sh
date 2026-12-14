#!/usr/bin/env bash
#
# run-baseline.sh — baseline: both models, N runs per task, over a tier/split.
#
# Requires a working OPEN_BUILD_API_KEY (read from the environment; never printed).
# Results land in scripts/evals/results/ and a comparison table is printed at
# the end (also written to scripts/evals/results/baseline-report.md).
#
# The five-run baseline mode (QUAL-01) is `RUNS=5`; five runs is the minimum
# for a pass-rate claim and is enforced by `stats.py --five-run` when comparing
# arms. TIER defaults to L1 (the original 21-task regression suite); widen it
# for the L2/L3/L4 suite. Held-out tasks are excluded by default; run them only
# for the final, untuned report (SPLIT=heldout).
#
# Usage:
#   OPEN_BUILD_API_KEY=... scripts/evals/run-baseline.sh
#   RUNS=1 scripts/evals/run-baseline.sh          # quick pass
#   RUNS=5 TIER=L2,L3 scripts/evals/run-baseline.sh   # five-run L2/L3 baseline
#   TIER=L4 SPLIT=heldout RUNS=5 scripts/evals/run-baseline.sh
#   BIN=target/debug/open-build scripts/evals/run-baseline.sh
#
# This is a bash script (see the shebang); pipefail is intentional. The repo
# also lints scripts with `shellcheck --shell=sh` for consistency, so declare
# that here.
# shellcheck disable=SC3040
set -uo pipefail

cd "$(dirname "$0")/../.." || exit 1
BIN="${BIN:-target/release/open-build}"
RUNS="${RUNS:-3}"
CONFIG="${CONFIG:-baseline}"
TIER="${TIER:-L1}"
SPLIT="${SPLIT:-tune}"
OUT_DIR="scripts/evals/results"

TIER_ARGS=""
if [ -n "$TIER" ]; then
  TIER_ARGS="--tier $TIER"
fi
SPLIT_ARGS=""
if [ "$SPLIT" != "all" ]; then
  SPLIT_ARGS="--split $SPLIT"
fi

# egress-allow: legacy-branding one-release credential aliases, read-only fallback.
if [ -z "${OPEN_BUILD_API_KEY:-${DEEPSEEK_BUILD_API_KEY:-${DEEPSEEK_API_KEY:-}}}" ]; then
  echo "run-baseline: OPEN_BUILD_API_KEY (or a legacy alias) is not set" >&2
  exit 1
fi
if [ ! -x "$BIN" ]; then
  echo "run-baseline: binary missing at $BIN (cargo build --release -p xai-grok-pager-bin)" >&2
  exit 1
fi

mkdir -p "$OUT_DIR"
rc=0
for model in deepseek-v4-pro deepseek-flash; do
  echo "== $model ($RUNS run(s) per task) =="
  # shellcheck disable=SC2086  # TIER_ARGS/SPLIT_ARGS are intentional word splits
  python3 scripts/evals/harness.py \
    --bin "$BIN" \
    --model "$model" \
    --config "$CONFIG" \
    --runs "$RUNS" $TIER_ARGS $SPLIT_ARGS || rc=1
done

echo
echo "== comparison =="
# shellcheck disable=SC2086
python3 scripts/evals/report.py --by-task --process $TIER_ARGS --out "$OUT_DIR/baseline-report.md"
exit "$rc"
