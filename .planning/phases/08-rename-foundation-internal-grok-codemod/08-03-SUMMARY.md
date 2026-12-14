---
phase: 08-rename-foundation-internal-grok-codemod
plan: 03
subsystem: distribution
tags: [rename, installer, container, homebrew, ob-alias, dsb-deprecated]

requires: [08-02]
provides:
  - "Unified install.sh with ob primary symlink and deprecated dsb symlink (no-clobber + ownership uninstall)"
  - "install.ps1 with ob.cmd and deprecated dsb.cmd shims and owner-checked uninstall"
  - "Test harnesses updated for both aliases (Unix 72/72 assertions; Windows static)"
  - "Container images and Homebrew formula expose open-build plus ob and deprecated dsb"
  - "Distribution/README/image-tag checkers updated and green"

actuals:
  tokens: 0
  tasks: 3
  commits: 2

key-files:
  created:
    - .planning/phases/08-rename-foundation-internal-grok-codemod/08-03-SUMMARY.md
  modified:
    - install.sh
    - install.ps1
    - scripts/test-install.sh
    - scripts/test-install.ps1
    - scripts/prove-install.sh
    - docker/Dockerfile
    - docker/Dockerfile.localtest
    - packaging/homebrew/open-build.rb
    - packaging/homebrew/deepseek-build.rb (renamed to open-build.rb)
    - packaging/homebrew/README.md
    - scripts/check-homebrew-formula.py
    - scripts/distribution-proof.py
    - scripts/check-readme-distribution.py
    - scripts/guard-image-tags.sh
    - scripts/test-guard-image-tags.sh
    - scripts/check-release-pipeline.sh

key-decisions:
  - "install.sh installs/removes ob and dsb through one install_shortcut helper; ownership accepts *open-build, the legacy binary name, or a dangling target."
  - "install.ps1 gained ob.cmd and dsb.cmd shims (the pre-rename file had no shim block); ownership is the 'rem open-build installer shim' marker line, never clobbering foreign files."
  - "Homebrew formula installs open-build, symlinks ob primary and dsb deprecated, tests all three; check-homebrew-formula requires both symlinks."
  - "check-release-pipeline.sh's pinned installer tally was updated 58/58 -> 72/72 in the same change as the harness."

requirements-completed: [RENAME-02, RENAME-09, RENAME-11]

metrics:
  duration: ~40min
  completed: 2026-12-14
  status: complete
---

# Phase 08 Plan 03: Installers, Container and Homebrew Summary

**The distribution surface is now `open-build` with an `ob` primary alias, a deprecated one-release `dsb` alias, no-clobber and ownership-safe uninstall, and open-build Homebrew/container surfaces.**

## Changes

- `install.sh`: installs/removes `open-build`; `install_shortcut` creates/refreshes `ob` and deprecated `dsb` symlinks only when absent or owned; uninstall removes only owned `ob`/`dsb` symlinks; help and report mark `dsb` deprecated and prefer `ob`.
- `install.ps1`: installs/removes `open-build.exe`; adds `ob.cmd` and deprecated `dsb.cmd` shims with the `rem open-build installer shim` ownership marker and no-clobber warnings; help/report updated.
- `scripts/test-install.sh`: added `ob` success/latest/update/uninstall, foreign `ob`/`dsb` symlink preservation, real `ob`/`dsb` file preservation, and deprecated-report assertions. **72/72 assertions pass.**
- `scripts/test-install.ps1`: added ob/dsb shim creation, deprecated message, owned-uninstall removal, and foreign-shim preservation assertions (static; NOT RUN on Linux).
- `scripts/prove-install.sh`: asserts both `ob` and deprecated `dsb` symlinks.
- `docker/Dockerfile` and `Dockerfile.localtest`: `/usr/local/bin/open-build` with `ob` and `dsb` links, open-build entrypoint/labels/doc dirs.
- `packaging/homebrew/open-build.rb`: `class OpenBuild`, open-build URLs, `bin.install "open-build"`, `ob` and deprecated `dsb` symlinks, tests for open-build/ob/dsb. Old formula path renamed.
- `packaging/homebrew/README.md`: documents `ob` and deprecated `dsb`.
- `scripts/check-homebrew-formula.py`: requires `REPO = "coruairc/open-build"`, `bin.install "open-build"`, and both `ob` and deprecated `dsb` symlink lines.
- `scripts/distribution-proof.py`, `scripts/check-readme-distribution.py`, `scripts/guard-image-tags.sh`, `scripts/test-guard-image-tags.sh`, `scripts/check-release-pipeline.sh`: open-build names; installer tally 72/72.

## Verification

| Command | Result |
|---|---|
| `sh scripts/test-install.sh` | **ALL PASS (72/72 assertions)** |
| `sh -n install.sh` / `bash -n scripts/test-install.sh` / `sh -n scripts/prove-install.sh` | exit 0 |
| `python3 scripts/check-release-workflow.py` | 21/21 PASS; artifact fixture 5/5 PASS |
| `python3 scripts/check-readme-distribution.py --stage install` | 12/12 PASS |
| `sh scripts/test-guard-image-tags.sh` | 20/20 assertions passed, 0 failed |
| `python3 scripts/distribution-proof.py fixtures` | 45/45 PASS |
| `python3 -m py_compile` on the three Python checkers | exit 0 |
| Formula structural greps (`class OpenBuild`, `bin.install "open-build"`, `install_symlink "open-build" => "ob"`, `coruairc/open-build`) | all present |
| `sh scripts/rename-open-build.sh --check` | exit 0, `CHECK OK` |
| `git grep 'ghcr.io/[^ ]*/deepseek-build' -- install.sh install.ps1 docker packaging .github scripts` | no matches |
| `dash -n install.sh` | NOT RUN — `dash` is not installed on this host |
| `shellcheck --shell=sh ...` | NOT RUN — `shellcheck` is not installed on this host |
| `actionlint .github/workflows/*.yml` | NOT RUN — `actionlint` is not installed on this host |
| `scripts/test-install.ps1` | NOT RUN — Windows host required (static review only) |
| Homebrew evidence-backed checker (`--formula --sums --release-json`) | NOT RUN — in-tree evidence still describes the old release; Phase 14 runs it against the first open-build assets |

## Commits

- `6a47effa` `feat(08-03): install open-build with an ob alias and a deprecated dsb alias` (5 files)
- `848b73bb` `feat(08-03): rename container and Homebrew distribution surfaces` (10 files, including formula rename)

## Deviations from plan

1. `install.ps1` had no existing `dsb.cmd` shim block; both `ob.cmd` and `dsb.cmd` were added with an explicit ownership marker.
2. `scripts/test-install.sh` has 72 assertions (was 58); `scripts/check-release-pipeline.sh` tally updated in the same change.
3. Tooling absent on this host (`dash`, `shellcheck`, `actionlint`) is recorded NOT RUN; syntax was checked with `sh -n`/`bash -n`, and the workflow with the Python checker.

## Remaining uncommitted output

1015 paths remain uncommitted (runtime/test/doc codemod categories, plus the already-dirty `.planning/` state) for 08-04/08-05. The user-guide rename `27-deepseek-build-clone.md -> 27-open-build-clone.md` is still a `D` + `??` pair for 08-05.
