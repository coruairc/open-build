#!/usr/bin/env python3
"""Paired comparison of two eval arms, with confidence intervals.

Every comparison is paired on `(task, run)` — the same task and the same run
index in both arms. Reported:

- pass rate: baseline, variant, paired delta (percentage points), 95% paired
  bootstrap CI, win/loss/tie counts, and the exact two-sided McNemar p-value
  over discordant pairs;
- continuous metrics (wall time, estimated cost, tokens): mean paired deltas
  and 95% paired bootstrap CIs.

Also enforces the five-run floor and the held-out split marker:

- `--require-runs 5` (or `--five-run`) fails with exit 2 when any task in
  either arm has fewer than five paired runs; five runs is the minimum for a
  pass-rate claim.
- `--split tune` (default) excludes `split: "heldout"` tasks. Use
  `--split heldout` for the final, untuned report and `--split all` to mix
  (warned against).

Records without the new `split` field predate the tiered suite and count as
`tune` (the L1 regression guard).

Usage:
    python3 scripts/evals/stats.py --baseline results/base.jsonl --variant results/var.jsonl
    python3 scripts/evals/stats.py --baseline results/base/ --variant results/var/ --five-run
    python3 scripts/evals/stats.py --baseline results/base.jsonl --variant results/var.jsonl \
        --split heldout --out results/paired.md
"""

from __future__ import annotations

import argparse
import json
import math
import random
import sys
from collections import defaultdict
from pathlib import Path

RESULTS_DIR = Path(__file__).resolve().parent / "results"

CONTINUOUS_METRICS = (
    ("wall_s", "wall/task (s)", ".2f"),
    ("estimated_cost_usd", "est. USD/task", ".5f"),
    ("input_tokens", "input tokens/task", ".0f"),
    ("cache_read_input_tokens", "cache read/task", ".0f"),
    ("output_tokens", "output tokens/task", ".0f"),
    ("reasoning_tokens", "reasoning tokens/task", ".0f"),
    ("edit_failures", "edit failures/run", ".2f"),
    ("verification_coverage", "verification coverage", ".0%"),
    ("compactions", "compactions/run", ".2f"),
    ("turns_to_first_correct_patch", "turns to first correct patch", ".2f"),
)


def load_records(paths: list[Path], split: str) -> tuple[list[dict], int]:
    records: list[dict] = []
    dropped_heldout = 0
    for path in paths:
        files = sorted(path.glob("*.jsonl")) if path.is_dir() else [path]
        for file in files:
            for line in file.read_text().splitlines():
                line = line.strip()
                if not line:
                    continue
                record = json.loads(line)
                record_split = record.get("split", "tune")
                if split == "tune" and record_split == "heldout":
                    dropped_heldout += 1
                    continue
                if split == "heldout" and record_split != "heldout":
                    continue
                records.append(record)
    return records, dropped_heldout


def index_arm(records: list[dict], label: str) -> dict[tuple[str, int], dict]:
    arm: dict[tuple[str, int], dict] = {}
    duplicates = 0
    for record in records:
        key = (record.get("task", "?"), int(record.get("run", 0)))
        if key in arm:
            duplicates += 1
        arm[key] = record
    if duplicates:
        print(f"warning: {label} has {duplicates} duplicate (task, run) record(s); last wins",
              file=sys.stderr)
    return arm


def paired_pairs(
    baseline: dict[tuple[str, int], dict],
    variant: dict[tuple[str, int], dict],
) -> list[tuple[tuple[str, int], dict, dict]]:
    shared = sorted(set(baseline) & set(variant))
    return [(key, baseline[key], variant[key]) for key in shared]


def paired_bootstrap_ci(
    deltas: list[float], resamples: int = 10000, seed: int = 0, alpha: float = 0.05,
) -> tuple[float, float] | None:
    if not deltas:
        return None
    rng = random.Random(seed)
    n = len(deltas)
    means = []
    for _ in range(resamples):
        total = sum(deltas[rng.randrange(n)] for _ in range(n))
        means.append(total / n)
    means.sort()
    lo = means[int((alpha / 2) * resamples)]
    hi = means[min(resamples - 1, int((1 - alpha / 2) * resamples))]
    return lo, hi


def mcnemar_exact(b: int, c: int) -> float:
    """Two-sided exact McNemar p-value via the binomial distribution (p=0.5)."""
    n = b + c
    if n == 0:
        return 1.0
    tail = sum(math.comb(n, i) for i in range(0, min(b, c) + 1)) / (2 ** n)
    return min(1.0, 2 * tail)


def mean(values: list[float]) -> float | None:
    return sum(values) / len(values) if values else None


def fmt(value, spec=".2f", dash="n/a"):
    if value is None:
        return dash
    if isinstance(value, float):
        return format(value, spec)
    return str(value)


def signed(value: float | None, spec: str) -> str:
    if value is None:
        return "n/a"
    return f"{value:+{spec}}"


def metric_values(record: dict, metric: str) -> float | None:
    value = record.get(metric)
    if value is None:
        return None
    if metric == "pass":
        return 1.0 if value else 0.0
    if metric == "verification_coverage":
        return 1.0 if value is True else 0.0
    try:
        return float(value)
    except (TypeError, ValueError):
        return None


def compare(
    pairs: list[tuple[tuple[str, int], dict, dict]],
    resamples: int,
    seed: int,
) -> list[dict]:
    rows: list[dict] = []
    if not pairs:
        return rows

    base_pass = [pair[1].get("pass") is True for pair in pairs]
    var_pass = [pair[2].get("pass") is True for pair in pairs]
    b = sum(1 for base, var in zip(base_pass, var_pass) if not base and var)
    c = sum(1 for base, var in zip(base_pass, var_pass) if base and not var)
    wins = sum(1 for base, var in zip(base_pass, var_pass) if not base and var)
    losses = sum(1 for base, var in zip(base_pass, var_pass) if base and not var)
    ties = len(pairs) - wins - losses
    deltas = [float(var) - float(base) for base, var in zip(base_pass, var_pass)]
    ci = paired_bootstrap_ci(deltas, resamples, seed)
    base_rate = sum(base_pass) / len(pairs)
    var_rate = sum(var_pass) / len(pairs)
    rows.append({
        "metric": "pass rate",
        "baseline": fmt(base_rate, ".1%"),
        "variant": fmt(var_rate, ".1%"),
        "delta": signed((var_rate - base_rate) * 100, ".1f") + "pp",
        "ci": f"[{ci[0] * 100:+.1f}pp, {ci[1] * 100:+.1f}pp]" if ci else "n/a",
        "notes": f"wins {wins} / losses {losses} / ties {ties}; McNemar p={mcnemar_exact(b, c):.4f}",
        "significant": (ci is not None and (ci[0] > 0 or ci[1] < 0)),
    })

    for metric, label, spec in CONTINUOUS_METRICS:
        metric_pairs = [
            (metric_values(base, metric), metric_values(var, metric))
            for _, base, var in pairs
        ]
        metric_pairs = [(base, var) for base, var in metric_pairs if base is not None and var is not None]
        if not metric_pairs:
            continue
        base_values = [base for base, _ in metric_pairs]
        var_values = [var for _, var in metric_pairs]
        metric_deltas = [var - base for base, var in metric_pairs]
        ci = paired_bootstrap_ci(metric_deltas, resamples, seed)
        base_mean = mean(base_values)
        var_mean = mean(var_values)
        rows.append({
            "metric": label,
            "baseline": fmt(base_mean, spec),
            "variant": fmt(var_mean, spec),
            "delta": signed(mean(metric_deltas), spec),
            "ci": f"[{ci[0]:+{spec}}, {ci[1]:+{spec}}]" if ci else "n/a",
            "notes": f"n={len(metric_pairs)} paired",
            "significant": (ci is not None and (ci[0] > 0 or ci[1] < 0)),
        })
    return rows


def render_markdown(
    rows: list[dict],
    *,
    baseline_label: str,
    variant_label: str,
    split: str,
    pair_count: int,
    dropped_heldout: int,
    missing: int,
) -> str:
    lines = [
        f"# Paired comparison — {baseline_label} vs {variant_label}",
        "",
        f"- split: `{split}`" + (" (held-out: report only, never tune on it)" if split == "heldout" else ""),
        f"- paired (task, run) pairs: {pair_count}",
        f"- pairs missing from one arm: {missing}",
    ]
    if dropped_heldout:
        lines.append(f"- held-out records excluded by `--split tune`: {dropped_heldout}")
    lines += [
        "",
        "| metric | baseline | variant | paired delta | 95% CI | notes |",
        "|---|---|---|---|---|---|",
    ]
    for row in rows:
        marker = " *" if row["significant"] else ""
        lines.append(
            f"| {row['metric']} | {row['baseline']} | {row['variant']} | {row['delta']}{marker} "
            f"| {row['ci']} | {row['notes']} |"
        )
    lines += [
        "",
        "`*` = the 95% paired bootstrap CI excludes zero. CIs are paired bootstrap "
        "percentile intervals over (task, run) pairs; McNemar is exact (binomial).",
        "",
    ]
    return "\n".join(lines)


def run_counts(arm: dict[tuple[str, int], dict]) -> dict[str, int]:
    counts: dict[str, int] = defaultdict(int)
    for task, _ in arm:
        counts[task] += 1
    return dict(counts)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--baseline", type=Path, required=True,
                        help="baseline results JSONL file or directory")
    parser.add_argument("--variant", type=Path, required=True,
                        help="variant results JSONL file or directory")
    parser.add_argument("--split", choices=("all", "tune", "heldout"), default="tune",
                        help="task split filter (default: tune; heldout is report-only)")
    parser.add_argument("--require-runs", type=int, default=0,
                        help="fail (exit 2) unless every task has at least this many paired runs")
    parser.add_argument("--five-run", action="store_true",
                        help="alias for --require-runs 5 (the pass-rate claim floor)")
    parser.add_argument("--resamples", type=int, default=10000, help="bootstrap resamples")
    parser.add_argument("--seed", type=int, default=0, help="bootstrap seed")
    parser.add_argument("--out", type=Path, help="write the Markdown report here")
    args = parser.parse_args(argv)

    for path in (args.baseline, args.variant):
        if not path.exists():
            parser.error(f"no such file or directory: {path}")
    if args.split == "all":
        print("warning: --split all mixes held-out tasks into the comparison; "
              "use it only to inspect coverage", file=sys.stderr)

    baseline_records, dropped_base = load_records([args.baseline], args.split)
    variant_records, dropped_variant = load_records([args.variant], args.split)
    baseline_arm = index_arm(baseline_records, "baseline")
    variant_arm = index_arm(variant_records, "variant")
    pairs = paired_pairs(baseline_arm, variant_arm)
    missing = len(set(baseline_arm) ^ set(variant_arm))

    required = 5 if args.five_run else args.require_runs
    insufficient = False
    if required:
        base_counts = run_counts(baseline_arm)
        var_counts = run_counts(variant_arm)
        paired_counts: dict[str, int] = defaultdict(int)
        for (task, _run), _baseline, _variant in pairs:
            paired_counts[task] += 1
        tasks = sorted(set(base_counts) | set(var_counts))
        for task in tasks:
            base_n = base_counts.get(task, 0)
            var_n = var_counts.get(task, 0)
            paired_n = paired_counts.get(task, 0)
            if base_n < required or var_n < required or paired_n < required:
                insufficient = True
                print(
                    f"insufficient runs for {task}: baseline={base_n}, variant={var_n}, "
                    f"paired={paired_n}, required={required}",
                    file=sys.stderr,
                )
        if insufficient:
            print(f"FAIL: the {required}-run floor is not met; results are not claimable",
                  file=sys.stderr)
            return 2

    if not pairs:
        print("error: the arms share no (task, run) pairs", file=sys.stderr)
        return 2

    rows = compare(pairs, args.resamples, args.seed)
    report = render_markdown(
        rows,
        baseline_label=str(args.baseline),
        variant_label=str(args.variant),
        split=args.split,
        pair_count=len(pairs),
        dropped_heldout=dropped_base + dropped_variant,
        missing=missing,
    )
    print(report)
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(report + "\n")
        print(f"wrote {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
