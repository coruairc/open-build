# Internal `GROK_*` names — retirement note

The internal `GROK_*` environment names were retired in the `open-build` rename
(v0.2.0, branch `open-build`). New code uses the `OPEN_BUILD_*` prefix. This page
is a pointer, **not** a live inventory: the old 2026-10-12 snapshot (435 names,
1,529 occurrences across 284 files) is preserved in the pre-rename revision of
this file in git history and is deliberately not reproduced here.

## What replaced them

- User-facing prefix: `OPEN_BUILD_*` (`OPEN_BUILD_HOME`, `OPEN_BUILD_CONFIG`,
  `OPEN_BUILD_API_KEY`, and the rest). The canonical constants live in
  `xai-grok-brand`; the user-facing key precedence is `OPEN_BUILD_API_KEY`,
  legacy `DEEPSEEK_BUILD_API_KEY`, vendor `DEEPSEEK_API_KEY`, then the saved
  `~/.open-build/credentials.json`.
- Internal crate and package names stay `xai-grok-*` (decision D2). Only the
  environment names, ACP namespace, binary and docs were renamed.
- `GROK_VERSION` is read for one release as a fallback to `OPEN_BUILD_VERSION`.
  New writes and the release workflow stamp only the new name.
- Persisted session method strings are dual-read for one release:
  `_open-build/session/update` is written, while
  `_deepseek-build/session/update` and `deepseek-build/session/close` remain
  read-only inbound aliases for old sessions and clients.
- Legacy config and project directories (`~/.deepseek-build`, `.deepseek`) are
  read in place with a warning; there is no automatic migration.

## Deliberate legacy/security exceptions

Eight `GROK_*` names remain in source as negative-test or redaction proof that
the old names are ignored: `GROK_HOME`, `GROK_SANDBOX`, `GROK_API_KEY`,
`GROK_CODE_XAI_API_KEY`, `GROK_AUTH_PATH`, `GROK_EXTRA_AUTH_KEY`,
`GROK_MANAGED_CONFIG`, and `GROK_TRACE_UPLOAD`. They are allowlisted by
`scripts/rename-open-build.sh` (`PROTECT_RE`) and by the SOFT filter in
`scripts/check-egress.sh`; they are not live configuration knobs.

## Audited mapping

`scripts/rename-open-build.sh` is the single deterministic mapping (M1–M10).
`sh scripts/rename-open-build.sh --check` must exit 0 on a renamed tree with
only the documented allowlist remaining; `--self-test` checks the script
itself. The codemod was run once by plan 08-02 and must not be re-run.

The old snapshot listed each name on a line beginning `- `, so
`grep -c '^GROK_' docs/INTERNAL-GROK-ENV-NAMES.md` is 0 here too — the absence
is intentional, not a lost inventory.
