#!/usr/bin/env python3
"""DeepSeek tuning eval harness (Phase E1; QUAL-01 process/trajectory upgrade).

Runs self-contained coding tasks against a `deepseek-build` binary and records
an automatic pass/fail verdict plus cost and process metrics for each run.

Task format (JSON, one file per task):

    {
      "id": "rs-l2-fix-add",
      "tier": "L2",                  # L1 regression, L2 repo-scale, L3 long-horizon, L4 adversarial
      "split": "tune",               # "tune" (default) or "heldout"
      "kind": "bugfix",              # feature | bugfix | refactor
      "summary": "one line",
      "prompt": "what to tell the agent",
      "files": { "Cargo.toml": "…", "src/lib.rs": "…" },
      "reference": { "src/lib.rs": "…" },   # complete reference-fix file contents
      "trap_fix": { "src/lib.rs": "…" },    # L4 only: the plausible wrong fix
      "init_git": true,
      "timeout_s": 420,
      "max_turns": 15,
      "fails_before": true,
      "checks": [
        {"type": "command", "cmd": ["cargo", "test", "--offline", "--quiet"]},
        {"type": "file_contains", "path": "src/lib.rs", "text": "pub fn add"}
      ]
    }

Checks:
  command           — pass when the exit code equals `expect_exit` (default 0),
                      and (optionally) stdout contains `expect_stdout_contains`
  file_contains     — file exists and contains `text` (literal)
  file_not_contains — file exists and does NOT contain `text` (literal)
  file_matches      — file exists and `pattern` (regex) matches somewhere
  file_absent       — path does not exist
  file_exists       — path exists

Each model run gets a fresh scratch repo (files written, optionally git-init'd)
and a fresh HOME, so runs never contaminate each other. One JSON line per run
is appended to the results file.

Process metrics (added to every record when the binary persists a session):

  turns, tool_calls, tool_errors, tool_errors_by_tool, edit_calls,
  edit_failures, edit_retries, first_try_edit_success_rate, tests_run,
  verification_commands, verification_coverage, compactions,
  turns_to_first_correct_patch, turns_after_first_correct_patch, self_undo,
  diff_lines_added, diff_lines_removed, files_touched, gold_files_touched,
  trajectory_path, trajectory_lines

They are derived from the session's `updates.jsonl` under the run's scratch
$OPEN_BUILD_HOME and from per-turn working-tree snapshots. A per-run
trajectory (the native ACP session-update stream, one JSON object per line) is
written to `results/trajectories/` unless `--no-trajectory` is passed.

The API key is read from the environment only, never printed, and is scrubbed
from any recorded output.

Usage:
    python3 scripts/evals/harness.py --list
    python3 scripts/evals/harness.py --dry-run            # validate fixtures offline
    python3 scripts/evals/harness.py --model deepseek-flash --config baseline
    python3 scripts/evals/harness.py --model deepseek-v4-pro --runs 3
    python3 scripts/evals/harness.py --tier L2,L3 --split tune --runs 5
    python3 scripts/evals/harness.py --tier L4 --split heldout --no-trajectory
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from datetime import datetime, timezone
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
DEFAULT_BIN = REPO_ROOT / "target" / "release" / "deepseek-build"
DEFAULT_TASKS_DIR = Path(__file__).resolve().parent / "tasks"
DEFAULT_RESULTS_DIR = Path(__file__).resolve().parent / "results"
DEFAULT_TRAJECTORY_DIR = DEFAULT_RESULTS_DIR / "trajectories"

CHECK_TYPES = ("command", "file_contains", "file_not_contains", "file_matches", "file_absent", "file_exists")
TIERS = ("L1", "L2", "L3", "L4")
SPLITS = ("tune", "heldout")
KINDS = ("feature", "bugfix", "refactor")

# Tool wire names whose calls mutate files; a failure here is an edit failure.
EDIT_TOOLS = frozenset({
    "search_replace", "edit", "hashline_edit", "apply_patch", "write",
    "write_file", "edit_file", "replace", "str_replace",
})
# Tool wire names that run commands; used for verification coverage.
RUN_TOOLS = frozenset({"bash", "run_terminal_command", "run_terminal_cmd", "run_command", "shell"})
# A command that plausibly verifies the project. Deliberately broad; the record
# keeps the command text so a consumer can re-classify.
VERIFY_PATTERN = re.compile(
    r"(?:^|[;&|]\s*|\b)(?:"
    r"cargo\s+(?:test|check|clippy|build)|"
    r"pytest|python3?\s+-m\s+unittest|"
    r"npm\s+(?:test|run)|yarn\s+test|pnpm\s+test|"
    r"go\s+test|make\s+(?:test|check)|just\s+(?:test|check|ci)|"
    r"sh\s+\S*test\S*|bash\s+\S*test\S*|"
    r"tsc|mypy|ruff"
    r")\b"
)


# --------------------------------------------------------------------------
# Task loading and validation
# --------------------------------------------------------------------------
def load_task(path: Path) -> dict:
    with path.open() as fh:
        task = json.load(fh)
    task["_path"] = str(path)
    missing = [k for k in ("id", "prompt", "checks") if k not in task]
    if missing:
        raise ValueError(f"{path}: missing required field(s): {', '.join(missing)}")
    if not task["checks"]:
        raise ValueError(f"{path}: task has no checks")
    tier = task.get("tier", "L1")
    if tier not in TIERS:
        raise ValueError(f"{path}: unknown tier {tier!r} (expected one of {TIERS})")
    split = task.get("split", "tune")
    if split not in SPLITS:
        raise ValueError(f"{path}: unknown split {split!r} (expected one of {SPLITS})")
    kind = task.get("kind")
    if kind is not None and kind not in KINDS:
        raise ValueError(f"{path}: unknown kind {kind!r} (expected one of {KINDS})")
    for field in ("reference", "trap_fix"):
        value = task.get(field)
        if value is not None:
            if not isinstance(value, dict) or not value:
                raise ValueError(f"{path}: `{field}` must be a non-empty object of path → content")
            for rel, content in value.items():
                if not isinstance(content, str):
                    raise ValueError(f"{path}: `{field}.{rel}` must be a string")
    for check in task["checks"]:
        ctype = check.get("type")
        if ctype not in CHECK_TYPES:
            raise ValueError(f"{path}: unknown check type {ctype!r}")
        if ctype == "command" and not check.get("cmd"):
            raise ValueError(f"{path}: command check needs a `cmd` list")
        if ctype in ("file_contains", "file_absent", "file_exists") and not check.get("path"):
            raise ValueError(f"{path}: {ctype} check needs a `path`")
    return task


def load_tasks(
    tasks_dir: Path,
    selector: str | None,
    tier: str | None = None,
    split: str = "all",
) -> list[dict]:
    paths = sorted(tasks_dir.glob("*.json"))
    if selector:
        wanted = {s.strip() for s in selector.split(",") if s.strip()}
        paths = [p for p in paths if p.stem in wanted or p.name in wanted]
    tasks = [load_task(p) for p in paths]
    if tier:
        wanted_tiers = {s.strip() for s in tier.split(",") if s.strip()}
        unknown = wanted_tiers - set(TIERS)
        if unknown:
            raise ValueError(f"unknown tier(s): {', '.join(sorted(unknown))}")
        tasks = [t for t in tasks if t.get("tier", "L1") in wanted_tiers]
    if split not in ("all", *SPLITS):
        raise ValueError(f"unknown split {split!r}")
    if split != "all":
        # Tasks without a split predate the tiered suite and are part of the
        # tuning/regression set (L1), never the held-out set.
        tasks = [t for t in tasks if t.get("split", "tune") == split]
    ids = [t["id"] for t in tasks]
    if len(ids) != len(set(ids)):
        raise ValueError("duplicate task ids in selection")
    return tasks


def build_fixture(task: dict, dest: Path) -> None:
    """Write the task's initial files into `dest`; optionally git-init a repo."""
    dest.mkdir(parents=True, exist_ok=True)
    for rel, content in (task.get("files") or {}).items():
        target = dest / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(content)
    if task.get("init_git", True):
        run = lambda *a: subprocess.run(  # noqa: E731
            a, cwd=dest, check=True, capture_output=True, text=True
        )
        run("git", "init", "-q")
        run("git", "config", "user.email", "eval@example.com")
        run("git", "config", "user.name", "eval")
        run("git", "add", "-A")
        run("git", "commit", "-qm", "init")


# --------------------------------------------------------------------------
# Checks
# --------------------------------------------------------------------------
def run_check(check: dict, cwd: Path, timeout_s: int) -> dict:
    ctype = check["type"]
    result = {"type": ctype, "pass": False}
    if ctype == "command":
        cmd = check["cmd"]
        expect = int(check.get("expect_exit", 0))
        result["cmd"] = cmd
        try:
            proc = subprocess.run(
                cmd,
                cwd=cwd,
                capture_output=True,
                text=True,
                timeout=check.get("timeout_s", timeout_s),
            )
        except subprocess.TimeoutExpired:
            result["detail"] = "check command timed out"
            return result
        result["exit_code"] = proc.returncode
        result["pass"] = proc.returncode == expect
        if result["pass"] and check.get("expect_stdout_contains"):
            needle = check["expect_stdout_contains"]
            result["expect_stdout_contains"] = needle
            result["pass"] = needle in proc.stdout
        if not result["pass"]:
            tail = (proc.stdout + proc.stderr).strip().splitlines()
            result["detail"] = " | ".join(tail[-6:])[:600]
        return result
    path = cwd / check["path"]
    if ctype == "file_exists":
        result["pass"] = path.exists()
        return result
    if ctype == "file_absent":
        result["pass"] = not path.exists()
        return result
    if ctype == "file_contains":
        text = check["text"]
        result["text"] = text
        if not path.exists():
            result["detail"] = "file missing"
            return result
        body = path.read_text(errors="replace")
        result["pass"] = text in body
        return result
    if ctype == "file_not_contains":
        text = check["text"]
        result["text"] = text
        if not path.exists():
            result["detail"] = "file missing"
            return result
        body = path.read_text(errors="replace")
        result["pass"] = text not in body
        return result
    if ctype == "file_matches":
        pattern = check["pattern"]
        result["pattern"] = pattern
        if not path.exists():
            result["detail"] = "file missing"
            return result
        body = path.read_text(errors="replace")
        result["pass"] = re.search(pattern, body) is not None
        return result
    raise AssertionError(f"unreachable check type {ctype!r}")


def run_checks(task: dict, cwd: Path, timeout_s: int) -> list[dict]:
    return [run_check(c, cwd, timeout_s) for c in task["checks"]]


def clear_pycache(root: Path) -> None:
    """Drop byte-compiled caches so checks never score stale code.

    Python's timestamp-based invalidation has one-second granularity, so an
    agent edit landing in the same second as a previous test run could be
    served from a stale `__pycache__` of the same size.
    """
    for cache in root.rglob("__pycache__"):
        shutil.rmtree(cache, ignore_errors=True)
    for stale in root.rglob("*.pyc"):
        stale.unlink(missing_ok=True)


# --------------------------------------------------------------------------
# Running the binary
# --------------------------------------------------------------------------
def scrub(text: str, secrets: list[str]) -> str:
    for secret in secrets:
        if secret:
            text = text.replace(secret, "[REDACTED]")
    return text


def file_sha256(path: Path) -> str | None:
    """Content hash of a run input (binary, config, prompt), or None."""
    if path is None or not Path(path).exists():
        return None
    import hashlib

    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def parse_headless_json(stdout: str) -> dict | None:
    """Headless `--output-format json` prints one (pretty) JSON object."""
    stdout = stdout.strip()
    if not stdout:
        return None
    try:
        return json.loads(stdout)
    except json.JSONDecodeError:
        pass
    # Tolerate log noise on stdout: try each line as a JSON object, last wins.
    found = None
    for line in stdout.splitlines():
        line = line.strip()
        if line.startswith("{") and line.endswith("}"):
            try:
                found = json.loads(line)
            except json.JSONDecodeError:
                continue
    return found


def extract_metrics(payload: dict | None) -> dict:
    if not payload or payload.get("type") == "error":
        return {}
    usage = payload.get("usage") or {}
    inp = usage.get("input_tokens")
    cached = usage.get("cache_read_input_tokens")
    created = usage.get("cache_creation_input_tokens")
    try:
        prompt_total = int(inp or 0) + int(cached or 0) + int(created or 0)
        hit_rate = (int(cached or 0) / prompt_total) if prompt_total else None
    except (TypeError, ValueError):
        hit_rate = None
    cost = payload.get("estimated_cost_usd")
    estimate = payload.get("estimate")
    if cost is None:
        cost = payload.get("total_cost_usd")
        estimate = False
    return {
        "input_tokens": inp,
        "cache_read_input_tokens": cached,
        "cache_creation_input_tokens": created,
        "output_tokens": usage.get("output_tokens"),
        "reasoning_tokens": usage.get("reasoning_tokens"),
        "total_tokens": usage.get("total_tokens"),
        "cache_hit_rate": hit_rate,
        "estimated_cost_usd": cost,
        "estimate": estimate,
        "total_cost_usd": payload.get("total_cost_usd"),
        "num_turns": payload.get("num_turns"),
        "model_usage": payload.get("modelUsage"),
        "session_id": payload.get("sessionId"),
        "stop_reason": payload.get("stopReason"),
    }


def git_snapshot(cwd: Path) -> dict:
    try:
        # Do not strip the whole output: a leading " M path" status starts with
        # a space, and stripping would shift the fixed-width XY prefix.
        status = subprocess.run(
            ["git", "status", "--porcelain"],
            cwd=cwd, capture_output=True, text=True, timeout=30,
        ).stdout
        diffstat = subprocess.run(
            ["git", "diff", "--stat"],
            cwd=cwd, capture_output=True, text=True, timeout=30,
        ).stdout.strip()
    except (subprocess.SubprocessError, OSError):
        return {"changed": None, "dirty_files": [], "diffstat": ""}
    files = [ln[3:].strip() for ln in status.splitlines() if len(ln) > 3]
    return {"changed": bool(files), "dirty_files": files, "diffstat": diffstat}


def git_diff_size(cwd: Path) -> dict:
    """Added/removed line counts and touched-file count, including untracked files."""
    added = 0
    removed = 0
    files = 0
    try:
        proc = subprocess.run(
            ["git", "diff", "--numstat"],
            cwd=cwd, capture_output=True, text=True, timeout=30,
        )
        for line in proc.stdout.splitlines():
            parts = line.split("\t")
            if len(parts) < 3:
                continue
            files += 1
            if parts[0].isdigit():
                added += int(parts[0])
            if parts[1].isdigit():
                removed += int(parts[1])
        status = subprocess.run(
            ["git", "status", "--porcelain"],
            cwd=cwd, capture_output=True, text=True, timeout=30,
        ).stdout
        for line in status.splitlines():
            if not line.startswith("?? "):
                continue
            rel = line[3:].strip()
            # Build output is not part of the agent's diff.
            if rel.endswith("/") or rel.split("/", 1)[0] == "target":
                continue
            files += 1
            path = cwd / rel
            if path.is_file():
                try:
                    added += len(path.read_text(errors="replace").splitlines())
                except OSError:
                    pass
    except (subprocess.SubprocessError, OSError):
        return {"diff_lines_added": None, "diff_lines_removed": None, "files_touched": None}
    return {"diff_lines_added": added, "diff_lines_removed": removed, "files_touched": files}


# --------------------------------------------------------------------------
# Trajectory capture and process metrics
# --------------------------------------------------------------------------
def _update_of(event: dict) -> dict:
    params = event.get("params") if isinstance(event, dict) else None
    if not isinstance(params, dict):
        return {}
    update = params.get("update")
    return update if isinstance(update, dict) else {}


def _tool_name(update: dict) -> str:
    meta = update.get("_meta")
    tool = meta.get("deepseek-build/tool") if isinstance(meta, dict) else None
    if isinstance(tool, dict) and tool.get("name"):
        return str(tool["name"])
    title = update.get("title")
    return str(title) if title else "unknown"


def _edit_path(raw_input: dict) -> str:
    for key in ("file_path", "path", "file", "target_file"):
        value = raw_input.get(key)
        if isinstance(value, str) and value:
            return value
    return ""


def analyze_updates(events: list[dict]) -> dict:
    """Derive process metrics from the persisted ACP session-update stream.

    The stream is `$OPEN_BUILD_HOME/sessions/<cwd>/<session>/updates.jsonl`:
    `tool_call` carries the tool wire name and raw input; `tool_call_update`
    carries status/exit code; `turn_completed` and `compaction_checkpoint` count
    turns and compactions. Unknown shapes are ignored rather than fatal.
    """
    calls: dict[str, dict] = {}
    order: list[dict] = []
    turns = 0
    checkpoints = 0
    auto_compactions = 0
    for seq, event in enumerate(events):
        update = _update_of(event)
        kind = update.get("sessionUpdate")
        if kind == "tool_call":
            call_id = str(update.get("toolCallId") or f"anon-{seq}")
            raw_input = update.get("rawInput")
            call = {
                "id": call_id,
                "name": _tool_name(update),
                "seq": seq,
                "input": raw_input if isinstance(raw_input, dict) else {},
                "status": None,
                "exit_code": None,
            }
            calls[call_id] = call
            order.append(call)
        elif kind == "tool_call_update":
            call_id = str(update.get("toolCallId") or "")
            call = calls.get(call_id)
            if call is None:
                call = {
                    "id": call_id,
                    "name": _tool_name(update),
                    "seq": seq,
                    "input": {},
                    "status": None,
                    "exit_code": None,
                }
                calls[call_id] = call
                order.append(call)
            status = update.get("status")
            if status:
                call["status"] = str(status).lower()
            raw_output = update.get("rawOutput")
            if isinstance(raw_output, dict) and raw_output.get("exit_code") is not None:
                call["exit_code"] = raw_output.get("exit_code")
            raw_input = update.get("rawInput")
            if isinstance(raw_input, dict) and not call["input"]:
                call["input"] = raw_input
        elif kind == "turn_completed":
            turns += 1
        elif kind == "compaction_checkpoint":
            checkpoints += 1
        elif kind == "auto_compact_completed":
            auto_compactions += 1

    def failed(call: dict) -> bool:
        status = call.get("status")
        if status in ("failed", "error", "cancelled"):
            return True
        exit_code = call.get("exit_code")
        return call["name"] in RUN_TOOLS and exit_code not in (None, 0)

    errors_by_tool: dict[str, int] = {}
    for call in order:
        if failed(call):
            errors_by_tool[call["name"]] = errors_by_tool.get(call["name"], 0) + 1

    edit_calls = [call for call in order if call["name"] in EDIT_TOOLS]
    successful_edits = [call for call in edit_calls if not failed(call)]
    edit_failures = len(edit_calls) - len(successful_edits)

    attempts_by_path: dict[str, list[dict]] = {}
    for call in edit_calls:
        attempts_by_path.setdefault(_edit_path(call["input"]), []).append(call)
    edit_retries = 0
    for attempts in attempts_by_path.values():
        for previous, following in zip(attempts, attempts[1:]):
            if failed(previous):
                edit_retries += 1

    verification_commands: list[str] = []
    verification_seqs: list[int] = []
    for call in order:
        if call["name"] not in RUN_TOOLS:
            continue
        command = call["input"].get("command") or call["input"].get("cmd")
        if not isinstance(command, str):
            continue
        if VERIFY_PATTERN.search(command):
            verification_commands.append(command.strip()[:300])
            verification_seqs.append(call["seq"])

    last_edit_seq = max((call["seq"] for call in edit_calls), default=None)
    verification_coverage = (
        True
        if last_edit_seq is None
        else any(seq > last_edit_seq for seq in verification_seqs)
    )

    return {
        "turns": turns or None,
        "tool_calls": len(order),
        "tool_errors": sum(errors_by_tool.values()),
        "tool_errors_by_tool": errors_by_tool,
        "edit_calls": len(edit_calls),
        "edit_failures": edit_failures,
        "edit_retries": edit_retries,
        "first_try_edit_success_rate": (
            len(successful_edits) / len(edit_calls) if edit_calls else None
        ),
        "tests_run": len(verification_commands),
        "verification_commands": verification_commands[:20],
        "verification_coverage": verification_coverage,
        "compactions": checkpoints if checkpoints else auto_compactions,
    }


class TrajectoryWatcher(threading.Thread):
    """Poll the session update stream while the agent runs and snapshot per turn.

    The snapshot is the working tree minus `target/` and `.git/`, taken when a
    `turn_completed` update appears. Comparing a snapshot against the task's
    `reference` files yields `turns_to_first_correct_patch` without re-running
    the checks. Polling is best-effort: if the stream is flushed only at exit,
    metrics degrade to a final-state snapshot instead of failing the run.
    """

    def __init__(self, home: Path, repo: Path, snapshot_dir: Path, stop: threading.Event):
        super().__init__(daemon=True)
        self.home = home
        self.repo = repo
        self.snapshot_dir = snapshot_dir
        self.stop = stop
        self.snapshots: list[dict] = []
        self.errors: list[str] = []
        self._seen_lines: dict[str, int] = {}
        self._turn = 0

    def _update_paths(self) -> list[Path]:
        try:
            return sorted(self.home.glob("sessions/**/updates.jsonl"))
        except OSError:
            return []

    def _drain(self) -> list[dict]:
        events: list[dict] = []
        for path in self._update_paths():
            key = str(path)
            try:
                lines = path.read_text(errors="replace").splitlines()
            except OSError:
                continue
            seen = self._seen_lines.get(key, 0)
            for line in lines[seen:]:
                line = line.strip()
                if not line:
                    seen += 1
                    continue
                try:
                    events.append(json.loads(line))
                except json.JSONDecodeError:
                    break
                seen += 1
            self._seen_lines[key] = seen
        return events

    def _snapshot(self, name: str) -> None:
        dest = self.snapshot_dir / name
        if dest.exists():
            return
        try:
            shutil.copytree(
                self.repo, dest,
                ignore=shutil.ignore_patterns("target", ".git"),
                symlinks=True,
            )
        except (OSError, shutil.Error) as exc:
            self.errors.append(str(exc))
            return
        turn = int(name.split("-", 1)[1]) if name.startswith("turn-") else None
        self.snapshots.append({"turn": turn, "path": str(dest)})

    def run(self) -> None:
        while not self.stop.is_set():
            for event in self._drain():
                if _update_of(event).get("sessionUpdate") == "turn_completed":
                    self._turn += 1
                    self._snapshot(f"turn-{self._turn}")
            self.stop.wait(0.15)
        for event in self._drain():
            if _update_of(event).get("sessionUpdate") == "turn_completed":
                self._turn += 1
                self._snapshot(f"turn-{self._turn}")
        self._snapshot("final")


def _read_session_events(home: Path) -> tuple[list[dict], list[str]]:
    """Return the primary session's update events and every update-file path."""
    paths = sorted(home.glob("sessions/**/updates.jsonl"))
    best: tuple[int, list[dict], Path] | None = None
    for path in paths:
        events: list[dict] = []
        try:
            for line in path.read_text(errors="replace").splitlines():
                line = line.strip()
                if not line:
                    continue
                try:
                    events.append(json.loads(line))
                except json.JSONDecodeError:
                    continue
        except OSError:
            continue
        score = sum(1 for event in events if _update_of(event).get("sessionUpdate", "").startswith("tool_call"))
        score += 2 * sum(1 for event in events if _update_of(event).get("sessionUpdate") == "turn_completed")
        if best is None or score > best[0]:
            best = (score, events, path)
    if best is None:
        return [], []
    return best[1], [str(path) for path in paths]


def _snapshot_matches_reference(snapshot: Path, reference: dict[str, str]) -> bool:
    if not reference:
        return False
    for rel, content in reference.items():
        path = snapshot / rel
        if not path.is_file():
            return False
        if path.read_text(errors="replace") != content:
            return False
    return True


def collect_process_metrics(
    task: dict,
    home: Path,
    snapshots: list[dict],
    fallback_turns: int | None,
) -> tuple[dict, list[dict]]:
    """Combine the session event analysis with gold-snapshot timing."""
    events, update_paths = _read_session_events(home)
    metrics = analyze_updates(events)
    if metrics["turns"] is None and fallback_turns is not None:
        metrics["turns"] = fallback_turns

    reference = task.get("reference") or {}
    turns_total = metrics["turns"]
    first_correct = None
    final_matches = False
    ordered = sorted(
        snapshots,
        key=lambda snap: (snap["turn"] is None, snap["turn"] if snap["turn"] is not None else 10**9),
    )
    for snap in ordered:
        if not _snapshot_matches_reference(Path(snap["path"]), reference):
            continue
        if snap["turn"] is not None:
            first_correct = snap["turn"]
        elif turns_total is not None:
            first_correct = turns_total
        final_matches = snap is ordered[-1]
        break
    if reference and ordered:
        final_matches = _snapshot_matches_reference(Path(ordered[-1]["path"]), reference)

    metrics.update({
        "turns_to_first_correct_patch": first_correct,
        "turns_after_first_correct_patch": (
            turns_total - first_correct
            if turns_total is not None and first_correct is not None
            else None
        ),
        "self_undo": bool(first_correct is not None and reference and ordered and not final_matches),
        "session_update_files": len(update_paths),
    })
    return metrics, events


def write_trajectory(
    trajectory_dir: Path,
    task_id: str,
    config: str,
    model: str,
    run_index: int,
    events: list[dict],
) -> Path | None:
    if not events:
        return None
    stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    safe = lambda text: re.sub(r"[^A-Za-z0-9._-]+", "_", text)  # noqa: E731
    path = trajectory_dir / (
        f"{stamp}-{safe(task_id)}-{safe(config)}-{safe(model)}-r{run_index}.jsonl"
    )
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w") as fh:
        for event in events:
            fh.write(json.dumps(event, separators=(",", ":")) + "\n")
    return path


def run_agent(
    task: dict,
    run_index: int,
    *,
    bin_path: Path,
    model: str,
    config: str,
    workdir: Path,
    timeout_s: int,
    extra_args: list[str],
    config_file: Path | None,
    base_url: str | None,
    keep_work: bool,
    secrets: list[str],
    system_prompt_file: Path | None = None,
    rules_file: Path | None = None,
    trajectory_dir: Path | None = None,
) -> dict:
    task_id = task["id"]
    run_dir = workdir / f"{task_id}-{config}-{model}-r{run_index}"
    scratch = run_dir / "repo"
    home = run_dir / "home"
    build_fixture(task, scratch)
    # OPEN_BUILD_HOME is the binary's config home verbatim: config.toml and
    # sessions/ both resolve directly under it, so the run stays isolated.
    home.mkdir(parents=True, exist_ok=True)

    conf = home / "config.toml"
    if config_file:
        conf.write_text(config_file.read_text())
    if base_url:
        with conf.open("a") as fh:
            fh.write(f"\n[model.{model}]\nbase_url = \"{base_url}\"\n")

    env = dict(os.environ)
    env["HOME"] = str(home)
    env["OPEN_BUILD_HOME"] = str(home)
    # An inherited config overlay would merge the caller's settings into every
    # task; drop both the current and the legacy fallback spellings.
    for name in (
        "OPEN_BUILD_CONFIG",
        "OPEN_BUILD_CONFIG_PATH",
        # Legacy branded fallbacks: the binary still reads these when the new
        # name is absent, so remove them too.
        "DEEPSEEK_BUILD_CONFIG",  # egress-allow: legacy-branding config-overlay fallback scrub
        "DEEPSEEK_BUILD_CONFIG_PATH",  # egress-allow: legacy-branding config-overlay fallback scrub
        "DEEPSEEK_BUILD_HOME",  # egress-allow: legacy-branding home-override fallback scrub
    ):
        env.pop(name, None)
    env["NO_COLOR"] = "1"

    cmd = [
        str(bin_path),
        "--always-approve",
        "--no-plan",
        "--no-subagents",
        "--disable-web-search",
        "--max-turns",
        str(task.get("max_turns", 15)),
        "-m", model,
        "--output-format", "json",
        *extra_args,
        "-p", task["prompt"],
    ]

    # The watcher serves both process metrics and trajectory capture, so it
    # runs even when trajectory files are disabled.
    stop_watcher = threading.Event()
    watcher = TrajectoryWatcher(home, scratch, run_dir / "snapshots", stop_watcher)
    watcher.start()

    started = time.monotonic()
    timed_out = False
    try:
        proc = subprocess.run(
            cmd, cwd=scratch, env=env, capture_output=True, text=True,
            timeout=task.get("timeout_s", timeout_s),
        )
        stdout, stderr, code = proc.stdout, proc.stderr, proc.returncode
    except subprocess.TimeoutExpired as exc:
        timed_out = True
        stdout = (exc.stdout or b"").decode(errors="replace") if isinstance(exc.stdout, bytes) else (exc.stdout or "")
        stderr = (exc.stderr or b"").decode(errors="replace") if isinstance(exc.stderr, bytes) else (exc.stderr or "")
        code = None
    finally:
        stop_watcher.set()
        watcher.join(timeout=15)
    wall_s = time.monotonic() - started

    # Keep the record readable: files injected as flags are recorded by path+hash, not inline.
    recorded_extra_args: list[str] = []
    index = 0
    while index < len(extra_args):
        arg = extra_args[index]
        if arg in ("--system-prompt-override", "--rules") and index + 1 < len(extra_args):
            recorded_extra_args.append(arg)
            recorded_extra_args.append(f"<{len(extra_args[index + 1])} bytes from file>")
            index += 2
            continue
        recorded_extra_args.append(arg)
        index += 1

    payload = parse_headless_json(stdout)
    error = None
    if isinstance(payload, dict) and payload.get("type") == "error":
        error = str(payload.get("message", ""))[:800]
    elif code not in (0, None):
        error = (stderr or stdout).strip().splitlines()[-1][:800] if (stderr or stdout).strip() else None

    clear_pycache(scratch)
    checks = run_checks(task, scratch, timeout_s)
    usage = extract_metrics(payload)
    fallback_turns = usage.get("num_turns")
    process: dict = {
        "process_metrics_available": False,
        "turns": None,
        "tool_calls": None,
        "tool_errors": None,
        "tool_errors_by_tool": None,
        "edit_calls": None,
        "edit_failures": None,
        "edit_retries": None,
        "first_try_edit_success_rate": None,
        "tests_run": None,
        "verification_commands": None,
        "verification_coverage": None,
        "compactions": None,
        "turns_to_first_correct_patch": None,
        "turns_after_first_correct_patch": None,
        "self_undo": None,
        "session_update_files": 0,
        "process_metrics_error": None,
    }
    events: list[dict] = []
    try:
        analyzed, events = collect_process_metrics(
            task, home, watcher.snapshots, fallback_turns,
        )
        if events:
            process.update(analyzed)
            process["process_metrics_available"] = True
        elif fallback_turns is not None:
            # No persisted stream: the payload still gives a turn count, but
            # tool-level metrics must stay null rather than look like zero.
            process["turns"] = fallback_turns
    except Exception as exc:  # noqa: BLE001 - metrics must never fail a run
        process["process_metrics_error"] = f"{type(exc).__name__}: {exc}"[:300]
    if watcher.errors:
        process["process_metrics_error"] = "; ".join(watcher.errors)[:300]

    trajectory_path = None
    if trajectory_dir is not None:
        try:
            written = write_trajectory(
                trajectory_dir, task_id, config, model, run_index, events,
            )
            trajectory_path = str(written) if written else None
        except OSError as exc:
            process["process_metrics_error"] = f"trajectory write failed: {exc}"[:300]

    diff = git_diff_size(scratch)
    gold_files = set((task.get("reference") or {}).keys())
    dirty = set(git_snapshot(scratch)["dirty_files"])
    record = {
        "ts": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "task": task_id,
        "tier": task.get("tier", "L1"),
        "split": task.get("split", "tune"),
        "kind": task.get("kind"),
        "config": config,
        "model": model,
        "run": run_index,
        "pass": all(c["pass"] for c in checks),
        "checks": checks,
        "wall_s": round(wall_s, 2),
        "exit_code": code,
        "timed_out": timed_out,
        "error": scrub(error, secrets) if error else None,
        "bin": str(bin_path),
        "bin_sha256": file_sha256(bin_path),
        "bin_mtime": datetime.fromtimestamp(
            bin_path.stat().st_mtime, timezone.utc
        ).isoformat(timespec="seconds") if bin_path.exists() else None,
        "config_file": str(config_file) if config_file else None,
        "config_file_sha256": file_sha256(config_file) if config_file else None,
        "extra_args": recorded_extra_args,
        "system_prompt_file": str(system_prompt_file) if system_prompt_file else None,
        "system_prompt_sha256": file_sha256(system_prompt_file) if system_prompt_file else None,
        "rules_file": str(rules_file) if rules_file else None,
        "rules_sha256": file_sha256(rules_file) if rules_file else None,
        **usage,
        **process,
        **diff,
        "gold_files_touched": len(gold_files & dirty) if gold_files else None,
        "trajectory_path": trajectory_path,
        "trajectory_lines": len(events) if events else None,
        "git": git_snapshot(scratch),
        "workdir": str(run_dir) if keep_work else None,
    }
    if not keep_work:
        shutil.rmtree(run_dir, ignore_errors=True)
    return record


# --------------------------------------------------------------------------
# CLI
# --------------------------------------------------------------------------
def print_summary(record: dict) -> None:
    status = "pass" if record["pass"] else "FAIL"
    cost = record.get("estimated_cost_usd")
    cost_s = f"${cost:.4f}" if isinstance(cost, (int, float)) else "n/a"
    hit = record.get("cache_hit_rate")
    hit_s = f"{hit * 100:.0f}%" if isinstance(hit, (int, float)) else "n/a"
    reason = record.get("reasoning_tokens")
    turns = record.get("num_turns")
    edits = record.get("edit_calls")
    failures = record.get("edit_failures")
    verified = record.get("verification_coverage")
    process_s = (
        f" edits={edits if edits is not None else 'n/a'}"
        f"/{failures if failures is not None else 'n/a'}f"
        f" verify={'yes' if verified else ('no' if verified is not None else 'n/a')}"
        f" compact={record.get('compactions') if record.get('compactions') is not None else 'n/a'}"
    )
    print(
        f"[{status}] {record['task']:<28} {record['model']:<17} {record['config']:<24} "
        f"{record['wall_s']:>6.1f}s {cost_s:>8} cache={hit_s:>4} "
        f"reason={reason if reason is not None else 'n/a':>6} turns={turns if turns is not None else 'n/a'}"
        f"{process_s}"
    )
    if record.get("error"):
        print(f"         error: {record['error'].splitlines()[0][:160]}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--bin", type=Path, default=DEFAULT_BIN)
    parser.add_argument("--tasks-dir", type=Path, default=DEFAULT_TASKS_DIR)
    parser.add_argument("--tasks", help="comma-separated task ids (default: all)")
    parser.add_argument("--tier", help="comma-separated tiers to include: L1,L2,L3,L4")
    parser.add_argument("--split", choices=("all", "tune", "heldout"), default="tune",
                        help="task split filter (default: tune); heldout is for the final report only")
    parser.add_argument("--model", default="deepseek-v4-pro")
    parser.add_argument("--config", default="baseline", help="label for this configuration")
    parser.add_argument("--config-file", type=Path, help="TOML copied into the scratch HOME")
    parser.add_argument("--base-url", help="override [model.<model>] base_url (mock/self-test)")
    parser.add_argument("--system-prompt-file", type=Path,
                        help="pass this file's contents as --system-prompt-override (E3a)")
    parser.add_argument("--rules-file", type=Path,
                        help="pass this file's contents as --rules (E3d; appends to the system prompt)")
    parser.add_argument("--runs", type=int, default=1, help="runs per task")
    parser.add_argument("--timeout", type=int, default=420, help="per-run timeout (s)")
    parser.add_argument("--extra-args", default="", help="extra binary args as one shell-like string")
    parser.add_argument("--out", type=Path, help="results JSONL (default: results/<ts>-<config>-<model>.jsonl)")
    parser.add_argument("--workdir", type=Path, help="scratch parent dir (default: temp dir)")
    parser.add_argument("--keep-work", action="store_true", help="keep scratch dirs")
    parser.add_argument("--trajectory-dir", type=Path, default=DEFAULT_TRAJECTORY_DIR,
                        help="per-run JSONL trajectory directory (default: results/trajectories)")
    parser.add_argument("--no-trajectory", action="store_true",
                        help="do not write trajectory files (process metrics are still recorded)")
    parser.add_argument("--dry-run", action="store_true",
                        help="validate fixtures offline: build each task and run its checks")
    parser.add_argument("--list", action="store_true", help="list tasks and exit")
    args = parser.parse_args(argv)

    try:
        tasks = load_tasks(args.tasks_dir, args.tasks, tier=args.tier, split=args.split)
    except ValueError as exc:
        parser.error(str(exc))
    if args.list:
        for task in tasks:
            print(
                f"{task['id']:<34} {task.get('tier', 'L1'):<3} {task.get('split', 'tune'):<8} "
                f"{task.get('kind') or '-':<9} {task.get('summary', '')}"
            )
        return 0
    if not tasks:
        parser.error("no tasks selected")

    if args.dry_run:
        bad = 0
        for task in tasks:
            with tempfile.TemporaryDirectory(prefix="eval-dry-") as tmp:
                scratch = Path(tmp) / "repo"
                build_fixture(task, scratch)
                clear_pycache(scratch)
                checks = run_checks(task, scratch, args.timeout)
            verdict = "checks-fail (expected for fails_before)" if task.get("fails_before", True) else "checks-pass"
            if task.get("fails_before", True) and all(c["pass"] for c in checks):
                verdict = "UNEXPECTED: checks already pass before the agent runs"
                bad += 1
            if not task.get("fails_before", True) and not all(c["pass"] for c in checks):
                verdict = "UNEXPECTED: checks fail on the pristine fixture"
                bad += 1
            failed_detail = "; ".join(
                f"{c['type']}: {c.get('detail', 'no detail')}" for c in checks if not c["pass"]
            )
            print(f"[dry] {task['id']:<30} {verdict}" + (f" ({failed_detail[:120]})" if failed_detail else ""))
        print(f"dry-run: {len(tasks)} task(s), {bad} unexpected")
        return 1 if bad else 0

    if not args.bin.exists():
        parser.error(f"binary not found: {args.bin} (build with: cargo build --release -p xai-grok-pager-bin)")
    # Runs execute with cwd set to the scratch repo, so the binary and any
    # config paths must be absolute.
    args.bin = args.bin.resolve()
    if args.config_file:
        args.config_file = args.config_file.resolve()
    if args.system_prompt_file:
        args.system_prompt_file = args.system_prompt_file.resolve()

    if args.extra_args:
        try:
            extra_args = shlex.split(args.extra_args)
        except ValueError as exc:
            parser.error(f"--extra-args: {exc}")
    else:
        extra_args = []
    if args.system_prompt_file:
        if not args.system_prompt_file.exists():
            parser.error(f"no such system prompt file: {args.system_prompt_file}")
        extra_args = ["--system-prompt-override", args.system_prompt_file.read_text(), *extra_args]
    if args.rules_file:
        if not args.rules_file.exists():
            parser.error(f"no such rules file: {args.rules_file}")
        extra_args = ["--rules", args.rules_file.read_text(), *extra_args]
    # Keep in sync with FIRST_PARTY_CREDENTIAL_ENV_VARS in
    # crates/codegen/xai-grok-env/src/registry.rs. Legacy rows stay so an old
    # deployment's exported credentials are still scrubbed.
    secrets = [
        os.environ.get(name, "")
        for name in (
            "OPEN_BUILD_API_KEY",
            "OPEN_BUILD_AUTH",
            "OPEN_BUILD_DEPLOYMENT_KEY",
            "OPEN_BUILD_TRACE_UPLOAD_CREDENTIALS_FILE",
            "DEEPSEEK_BUILD_API_KEY",  # egress-allow: legacy-branding credential-redaction-list
            "DEEPSEEK_BUILD_AUTH",  # egress-allow: legacy-branding credential-redaction-list
            "DEEPSEEK_BUILD_DEPLOYMENT_KEY",  # egress-allow: legacy-branding credential-redaction-list
            "DEEPSEEK_BUILD_TRACE_UPLOAD_CREDENTIALS_FILE",  # egress-allow: legacy-branding credential-redaction-list
            "DEEPSEEK_API_KEY",
            "XAI_API_KEY",
            "GROK_AUTH_PATH",
            "GROK_CODE_XAI_API_KEY",
            "GROK_EXTRA_AUTH_KEY",
            "OTEL_EXPORTER_OTLP_HEADERS",
        )
    ]
    workdir = args.workdir or Path(tempfile.mkdtemp(prefix="deepseek-eval-"))
    workdir.mkdir(parents=True, exist_ok=True)

    if args.out:
        out = args.out
    else:
        stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
        out = DEFAULT_RESULTS_DIR / f"{stamp}-{args.config}-{args.model}.jsonl"
    out.parent.mkdir(parents=True, exist_ok=True)
    trajectory_dir = None if args.no_trajectory else args.trajectory_dir.resolve()

    passed = 0
    total = 0
    with out.open("a") as fh:
        for run_index in range(1, args.runs + 1):
            for task in tasks:
                record = run_agent(
                    task, run_index,
                    bin_path=args.bin,
                    model=args.model,
                    config=args.config,
                    workdir=workdir,
                    timeout_s=args.timeout,
                    extra_args=extra_args,
                    config_file=args.config_file,
                    base_url=args.base_url,
                    keep_work=args.keep_work,
                    secrets=secrets,
                    system_prompt_file=args.system_prompt_file,
                    rules_file=args.rules_file,
                    trajectory_dir=trajectory_dir,
                )
                fh.write(json.dumps(record) + "\n")
                fh.flush()
                total += 1
                passed += int(record["pass"])
                print_summary(record)

    print(f"\n{passed}/{total} passed · results: {out}")
    if not args.keep_work:
        shutil.rmtree(workdir, ignore_errors=True)
    return 0 if passed == total else 1


if __name__ == "__main__":
    sys.exit(main())
