---
schema_version: 1
open_count: 4
waived_count: 0
fixed_count: 0
total_count: 4
last_updated: 2026-12-11T21:26:50.392Z
---

# Broken Windows Ledger

> Cross-phase defect register. With `workflow.windows_enforce` enabled, `/gsd-ship` blocks while `open_count > 0`.
> Waive with `gsd-tools windows waive <id> "<reason>"` (reason required).
> Mark fixed with `gsd-tools windows fixed <id>`.

| id | phase | kind | file | line | description | status | reason | recorded_at | resolved_at |
|----|-------|------|------|------|-------------|--------|--------|-------------|-------------|
| 1 | 02 | deviation | KNOWN-ISSUES.md | 143 | evidence.py replaces every /tmp substring, so mktemp /tmp/tmp.* renders as <TMP><TMP>. | open |  | 2026-11-25T19:57:37.846Z |  |
| 2 | 7 | stub | crates/codegen/xai-grok-sampler/src/client.rs | 1263 | Responses/Messages arms in conversation_collect_with_idle_timeout fail closed until 07-02 Task 3 wires the real dispatch | open |  | 2026-12-11T21:26:50.211Z |  |
| 3 | 7 | stub | crates/codegen/xai-grok-sampler/src/actor/request_task.rs | 565 | Responses/Messages arms in run_one_attempt fail closed until 07-02 Task 3 wires the real dispatch | open |  | 2026-12-11T21:26:50.303Z |  |
| 4 | 7 | stub | crates/codegen/xai-grok-shell/src/session/helpers/session_compact_reasoning_effort_tests.rs | 45 | Messages/Responses compaction_request_body arms panic until 07-05 Task 2 restores the per-backend scripts | open |  | 2026-12-11T21:26:50.392Z |  |

````json
[
  {
    "id": 1,
    "kind": "deviation",
    "phase": "02",
    "file": "KNOWN-ISSUES.md",
    "line": 143,
    "description": "evidence.py replaces every /tmp substring, so mktemp /tmp/tmp.* renders as <TMP><TMP>.",
    "status": "open",
    "reason": "",
    "recorded_at": "2026-11-25T19:57:37.846Z",
    "resolved_at": null,
    "milestone": "v0.1.0"
  },
  {
    "id": 2,
    "kind": "stub",
    "phase": "7",
    "file": "crates/codegen/xai-grok-sampler/src/client.rs",
    "line": 1263,
    "description": "Responses/Messages arms in conversation_collect_with_idle_timeout fail closed until 07-02 Task 3 wires the real dispatch",
    "status": "open",
    "reason": "",
    "recorded_at": "2026-12-11T21:26:50.211Z",
    "resolved_at": null,
    "milestone": "v0.2.0"
  },
  {
    "id": 3,
    "kind": "stub",
    "phase": "7",
    "file": "crates/codegen/xai-grok-sampler/src/actor/request_task.rs",
    "line": 565,
    "description": "Responses/Messages arms in run_one_attempt fail closed until 07-02 Task 3 wires the real dispatch",
    "status": "open",
    "reason": "",
    "recorded_at": "2026-12-11T21:26:50.303Z",
    "resolved_at": null,
    "milestone": "v0.2.0"
  },
  {
    "id": 4,
    "kind": "stub",
    "phase": "7",
    "file": "crates/codegen/xai-grok-shell/src/session/helpers/session_compact_reasoning_effort_tests.rs",
    "line": 45,
    "description": "Messages/Responses compaction_request_body arms panic until 07-05 Task 2 restores the per-backend scripts",
    "status": "open",
    "reason": "",
    "recorded_at": "2026-12-11T21:26:50.392Z",
    "resolved_at": null,
    "milestone": "v0.2.0"
  }
]
````
