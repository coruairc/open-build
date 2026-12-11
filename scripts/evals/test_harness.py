#!/usr/bin/env python3
"""Self-tests for the eval harness (offline; no model calls).

Run directly or through unittest:

    python3 scripts/evals/test_harness.py
    python3 -m unittest scripts/evals/test_harness.py -v

The slow test builds every fixture and runs its checks twice (pristine must
fail, the embedded reference must pass) and once more per trap fix. Set
`EVAL_SELFTEST_FAST=1` to skip the fixture builds and run only the schema,
metric-parser, and statistics tests.
"""

from __future__ import annotations

import importlib.util
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path

EVALS = Path(__file__).resolve().parent
sys.path.insert(0, str(EVALS))


def load_module(name: str, filename: str):
    spec = importlib.util.spec_from_file_location(name, EVALS / filename)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


harness = load_module("eval_harness", "harness.py")
validate = load_module("eval_validate", "validate.py")
stats = load_module("eval_stats", "stats.py")
report = load_module("eval_report", "report.py")

SLOW = os.environ.get("EVAL_SELFTEST_FAST") != "1"


def all_tasks() -> list[dict]:
    return harness.load_tasks(EVALS / "tasks", None)


class TaskSchemaTests(unittest.TestCase):
    def test_tier_counts(self):
        tasks = all_tasks()
        counts = {}
        for task in tasks:
            counts[task.get("tier", "L1")] = counts.get(task.get("tier", "L1"), 0) + 1
        self.assertGreaterEqual(counts.get("L2", 0), 12, counts)
        self.assertLessEqual(counts.get("L2", 0), 20, counts)
        self.assertGreaterEqual(counts.get("L3", 0), 8, counts)
        self.assertLessEqual(counts.get("L3", 0), 12, counts)
        self.assertGreaterEqual(counts.get("L4", 0), 6, counts)
        self.assertLessEqual(counts.get("L4", 0), 10, counts)
        self.assertGreaterEqual(counts.get("L1", 0), 21, counts)

    def test_unique_ids(self):
        ids = [task["id"] for task in all_tasks()]
        self.assertEqual(len(ids), len(set(ids)))

    def test_new_tiers_are_self_contained(self):
        for task in all_tasks():
            tier = task.get("tier", "L1")
            if tier == "L1":
                continue
            self.assertIn("reference", task, task["id"])
            self.assertTrue(task["reference"], task["id"])
            self.assertIn(task.get("kind"), harness.KINDS, task["id"])
            self.assertIn(task.get("split", "tune"), harness.SPLITS, task["id"])
            command_checks = [c for c in task["checks"] if c["type"] == "command"]
            self.assertTrue(command_checks, f"{task['id']}: needs a real command check")

    def test_l3_is_long_horizon_and_multi_file(self):
        for task in all_tasks():
            if task.get("tier") != "L3":
                continue
            touched = set(task["files"]) | set(task.get("reference") or {})
            self.assertGreaterEqual(len(touched), 5, task["id"])
            self.assertGreaterEqual(task.get("max_turns", 0), 30, task["id"])
            self.assertGreaterEqual(task.get("timeout_s", 0), 600, task["id"])
            self.assertTrue(
                any("cargo" in c.get("cmd", []) for c in task["checks"] if c["type"] == "command"),
                f"{task['id']}: L3 needs a real cargo test check",
            )

    def test_l4_has_trap_fix(self):
        hidden = 0
        for task in all_tasks():
            if task.get("tier") != "L4":
                continue
            self.assertIn("trap_fix", task, task["id"])
            self.assertTrue(task["trap_fix"], task["id"])
            hidden_checks = [
                check for check in task["checks"]
                if check["type"] == "command" and "hidden" in " ".join(check.get("cmd", []))
            ]
            if hidden_checks:
                hidden += 1
        # Most traps should be enforced by an independent hidden check; the
        # shared-helper regression trap is enforced by the visible suite alone.
        self.assertGreaterEqual(hidden, 5, "too few L4 tasks have hidden checks")

    def test_heldout_marker(self):
        tasks = all_tasks()
        heldout = [task for task in tasks if task.get("split", "tune") == "heldout"]
        self.assertGreaterEqual(len(heldout), 5, "held-out set is too small")
        for tier in ("L2", "L3", "L4"):
            self.assertTrue(
                any(task.get("tier") == tier for task in heldout),
                f"no held-out task in {tier}",
            )
        self.assertTrue(any(task.get("split", "tune") == "tune" for task in tasks))

    def test_filters(self):
        l2 = harness.load_tasks(EVALS / "tasks", None, tier="L2")
        self.assertTrue(l2)
        self.assertTrue(all(task.get("tier") == "L2" for task in l2))
        tune = harness.load_tasks(EVALS / "tasks", None, split="tune")
        heldout = harness.load_tasks(EVALS / "tasks", None, split="heldout")
        self.assertTrue(tune and heldout)
        self.assertFalse(set(t["id"] for t in tune) & set(t["id"] for t in heldout))


class BothWaysFixtureTests(unittest.TestCase):
    @unittest.skipUnless(SLOW, "set EVAL_SELFTEST_FAST=1 to skip fixture builds")
    def test_every_task_fails_pristine_and_passes_reference(self):
        for task in all_tasks():
            if not (task.get("reference") or task.get("trap_fix") or task["id"] in validate.PATCHES):
                self.fail(f"{task['id']}: no reference fix registered")
            with self.subTest(task=task["id"]), tempfile.TemporaryDirectory(
                prefix="eval-selftest-"
            ) as tmp:
                pristine_fail, fixed_pass, trap_fails, pristine, fixed = validate.check_task(
                    harness, task, Path(tmp),
                )
                self.assertTrue(
                    pristine_fail,
                    f"{task['id']}: pristine fixture already passes",
                )
                self.assertTrue(
                    fixed_pass,
                    f"{task['id']}: reference fix fails: "
                    + "; ".join(
                        f"{check['type']}:{check.get('detail', '')[:120]}"
                        for check in fixed if not check["pass"]
                    ),
                )
                if task.get("trap_fix"):
                    self.assertTrue(
                        trap_fails,
                        f"{task['id']}: the stored trap_fix passes — the task is not adversarial",
                    )


class ProcessMetricTests(unittest.TestCase):
    @staticmethod
    def update(**kwargs):
        return {"params": {"update": kwargs}}

    def test_analyze_updates(self):
        events = [
            self.update(sessionUpdate="turn_completed"),
            self.update(
                sessionUpdate="tool_call",
                toolCallId="1",
                title="search_replace",
                rawInput={"file_path": "src/lib.rs"},
                _meta={"deepseek-build/tool": {"name": "search_replace"}},
            ),
            self.update(sessionUpdate="tool_call_update", toolCallId="1", status="failed"),
            self.update(
                sessionUpdate="tool_call",
                toolCallId="2",
                title="search_replace",
                rawInput={"file_path": "src/lib.rs"},
                _meta={"deepseek-build/tool": {"name": "search_replace"}},
            ),
            self.update(sessionUpdate="tool_call_update", toolCallId="2", status="completed"),
            self.update(
                sessionUpdate="tool_call",
                toolCallId="3",
                title="bash",
                rawInput={"command": "cargo test --offline --quiet"},
                _meta={"deepseek-build/tool": {"name": "bash"}},
            ),
            self.update(
                sessionUpdate="tool_call_update",
                toolCallId="3",
                status="completed",
                rawOutput={"exit_code": 0},
            ),
            self.update(sessionUpdate="compaction_checkpoint"),
            self.update(sessionUpdate="turn_completed"),
        ]
        metrics = harness.analyze_updates(events)
        self.assertEqual(metrics["turns"], 2)
        self.assertEqual(metrics["tool_calls"], 3)
        self.assertEqual(metrics["edit_calls"], 2)
        self.assertEqual(metrics["edit_failures"], 1)
        self.assertEqual(metrics["edit_retries"], 1)
        self.assertEqual(metrics["first_try_edit_success_rate"], 0.5)
        self.assertEqual(metrics["tests_run"], 1)
        self.assertTrue(metrics["verification_coverage"])
        self.assertEqual(metrics["compactions"], 1)
        self.assertEqual(metrics["tool_errors"], 1)

    def test_verification_coverage_false_when_check_precedes_last_edit(self):
        events = [
            self.update(
                sessionUpdate="tool_call",
                toolCallId="1",
                title="bash",
                rawInput={"command": "cargo test"},
                _meta={"deepseek-build/tool": {"name": "bash"}},
            ),
            self.update(sessionUpdate="tool_call_update", toolCallId="1", status="completed"),
            self.update(
                sessionUpdate="tool_call",
                toolCallId="2",
                title="search_replace",
                rawInput={"file_path": "src/lib.rs"},
                _meta={"deepseek-build/tool": {"name": "search_replace"}},
            ),
            self.update(sessionUpdate="tool_call_update", toolCallId="2", status="completed"),
        ]
        metrics = harness.analyze_updates(events)
        self.assertEqual(metrics["tests_run"], 1)
        self.assertFalse(metrics["verification_coverage"])

    def test_snapshot_reference_matching(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "src").mkdir()
            (root / "src" / "lib.rs").write_text("fixed\n")
            reference = {"src/lib.rs": "fixed\n"}
            self.assertTrue(harness._snapshot_matches_reference(root, reference))
            self.assertFalse(harness._snapshot_matches_reference(root, {"src/lib.rs": "other\n"}))
            self.assertFalse(harness._snapshot_matches_reference(root, {"missing.rs": "x"}))

    def test_trajectory_write(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = harness.write_trajectory(
                Path(tmp), "task/id", "cfg", "model", 2,
                [self.update(sessionUpdate="turn_completed")],
            )
            self.assertIsNotNone(path)
            self.assertNotIn("/", path.name)
            lines = path.read_text().splitlines()
            self.assertEqual(len(lines), 1)
            self.assertEqual(json.loads(lines[0])["params"]["update"]["sessionUpdate"], "turn_completed")


class StatsTests(unittest.TestCase):
    def test_mcnemar_exact(self):
        self.assertAlmostEqual(stats.mcnemar_exact(0, 0), 1.0)
        self.assertAlmostEqual(stats.mcnemar_exact(1, 9), 2 * 11 / 1024)
        self.assertAlmostEqual(stats.mcnemar_exact(5, 5), 1.0)

    def test_bootstrap_ci_degenerate(self):
        self.assertEqual(stats.paired_bootstrap_ci([1.0] * 10), (1.0, 1.0))
        ci = stats.paired_bootstrap_ci([0.0, 1.0] * 5, resamples=2000, seed=7)
        self.assertLessEqual(ci[0], 0.5)
        self.assertGreaterEqual(ci[1], 0.5)

    def test_paired_compare(self):
        def record(task, run, passed, cost):
            return {
                "task": task, "run": run, "pass": passed, "split": "tune",
                "estimated_cost_usd": cost, "wall_s": 1.0,
            }

        baseline = {
            ("a", 1): record("a", 1, True, 0.10),
            ("b", 1): record("b", 1, False, 0.20),
        }
        variant = {
            ("a", 1): record("a", 1, True, 0.05),
            ("b", 1): record("b", 1, False, 0.10),
        }
        pairs = stats.paired_pairs(baseline, variant)
        rows = stats.compare(pairs, resamples=500, seed=1)
        pass_row = next(row for row in rows if row["metric"] == "pass rate")
        self.assertIn("wins 0 / losses 0 / ties 2", pass_row["notes"])
        cost_row = next(row for row in rows if "USD" in row["metric"])
        self.assertEqual(cost_row["delta"], "-0.07500")

    def test_main_five_run_gate(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for arm, passed in (("base", False), ("var", True)):
                rows = [
                    {"task": "a", "run": run, "pass": passed, "split": "tune"}
                    for run in range(1, 6)
                ]
                (root / f"{arm}.jsonl").write_text(
                    "\n".join(json.dumps(row) for row in rows) + "\n"
                )
            rc = stats.main([
                "--baseline", str(root / "base.jsonl"),
                "--variant", str(root / "var.jsonl"),
                "--five-run", "--resamples", "200",
            ])
            self.assertEqual(rc, 0)
            short = root / "short.jsonl"
            short.write_text(json.dumps({"task": "a", "run": 1, "pass": True}) + "\n")
            rc = stats.main([
                "--baseline", str(short),
                "--variant", str(root / "var.jsonl"),
                "--five-run", "--resamples", "200",
            ])
            self.assertEqual(rc, 2)

    def test_split_filtering(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "r.jsonl"
            rows = [
                {"task": "a", "run": 1, "pass": True, "split": "tune"},
                {"task": "b", "run": 1, "pass": True, "split": "heldout"},
                {"task": "c", "run": 1, "pass": True},
            ]
            path.write_text("\n".join(json.dumps(row) for row in rows) + "\n")
            tune, dropped = stats.load_records([path], "tune")
            self.assertEqual([row["task"] for row in tune], ["a", "c"])
            self.assertEqual(dropped, 1)
            heldout, _ = stats.load_records([path], "heldout")
            self.assertEqual([row["task"] for row in heldout], ["b"])


class SchemaCompatibilityTests(unittest.TestCase):
    def test_legacy_record_summarizes(self):
        legacy = {
            "task": "py-fix-add", "config": "baseline", "model": "m", "run": 1,
            "pass": True, "wall_s": 1.0, "estimated_cost_usd": 0.01,
        }
        summary = report.summarize([legacy])
        self.assertEqual(summary["runs"], 1)
        self.assertEqual(summary["passed"], 1)
        self.assertIsNone(summary["edit_failures"])
        self.assertIsNone(summary["verification_coverage"])

    def test_new_fields_are_additive(self):
        record = {
            "task": "rs-l2-fix-add", "config": "baseline", "model": "m", "run": 1,
            "pass": True, "tier": "L2", "split": "heldout",
            "edit_calls": 3, "edit_failures": 1,
            "verification_coverage": True, "compactions": 0,
            "turns_to_first_correct_patch": 2,
        }
        summary = report.summarize([record])
        self.assertEqual(summary["process_runs"], 0)
        self.assertAlmostEqual(summary["edit_failure_rate"], 1 / 3)
        self.assertEqual(summary["verification_coverage"], 1.0)
        self.assertEqual(summary["turns_to_first_correct_patch"], 2.0)


if __name__ == "__main__":
    unittest.main(verbosity=2)
