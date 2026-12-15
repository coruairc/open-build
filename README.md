# open-build

An independent, DeepSeek-first terminal coding agent — a full-screen TUI plus
headless mode for code edits, shell commands, and multi-step tasks.

Independent project, not affiliated with DeepSeek, xAI/grok-build (the upstream
Apache-2.0 fork source), the Open Build Service (OBS), or OpenBuild.
Apache-2.0, forked from [xai-org/grok-build](https://github.com/xai-org/grok-build).

## Install

`open-build` binaries begin with the next release. `v0.1.0-proof1` is the last
published pre-release under the previous repository name: its assets and its
installer carry the previous product name, and the old repository URL now
redirects to `coruairc/open-build`. For that historical release the pinned
arguments were `VERSION=v0.1.0-proof1` and
`https://github.com/coruairc/open-build/releases/download/v0.1.0-proof1/install.sh`;
it is a pre-release, so GitHub's `latest` path 404s and the `VERSION` tag must
be pinned. Substitute the next release's tag for `<tag>` below once its
`open-build` assets are attached.

**Linux**

```sh
curl -fsSL https://github.com/coruairc/open-build/releases/download/<tag>/install.sh \
  | VERSION=<tag> sh
```

Verifies the tarball's SHA-256 before extracting, installs to `${INSTALL_DIR:-$HOME/.local/bin}` (no sudo), and creates an `ob` shortcut; `dsb` remains as a deprecated alias for one release.

**macOS** (the last published pre-release binaries were ad-hoc signed and not
notarized; `open-build` releases follow the same policy)

```sh
brew tap coruairc/open-build
brew trust coruairc/open-build
brew install open-build
```

The tap is not published yet: `brew install open-build` becomes available after the first
`open-build` release and the formula is repinned from its `SHA256SUMS` (see
[packaging/homebrew/README.md](packaging/homebrew/README.md)).

**Windows** — the `.zip` was published on the previous-name
[`v0.1.0-proof2`](https://github.com/coruairc/open-build/releases/tag/v0.1.0-proof2)
pre-release; the first `open-build` Windows zip ships with the next release. The
sandbox accepts only `off` on Windows, and the Windows host checks (ConPTY, the
installer executed, the acceptance record) are still open.

Details: [docs/install.md](docs/install.md).

## Uninstall

- **Linux:** `curl -fsSL https://github.com/coruairc/open-build/releases/download/<tag>/install.sh | sh -s -- --uninstall` (add the same `INSTALL_DIR` if you used one). For the historical `v0.1.0-proof1` release, pin that tag instead; its installer removes the previous-name binary.
- **macOS:** `brew uninstall open-build`, then optionally `brew untap coruairc/open-build`.
- **Windows:** run `install.ps1 -Uninstall` (the installer has not been executed on Windows yet).

This does not delete `~/.open-build` (config and saved key). Remove it with `rm -rf ~/.open-build`. Details: [docs/install.md](docs/install.md).

## Quick start

```sh
export OPEN_BUILD_API_KEY=<your-key>
cd your-repo && ob
```

This migration note: the legacy `DEEPSEEK_BUILD_API_KEY`, the DeepSeek vendor
`DEEPSEEK_API_KEY`, and a saved key are still accepted in that order after
`OPEN_BUILD_API_KEY`; `dsb` is the deprecated one-release shortcut. No key? The
TUI prompts once (masked) and saves it to `~/.open-build/credentials.json`
(0600); the environment wins. `/model` switches models; `/effort low` is the measured cost lever.

## What it does

- Reads and edits files, runs shell commands, searches the repo, and runs background tasks.
- Asks before edits and non-read-only shell commands by default; supports permission
  modes, allow/deny rules, and plan mode.
- Persists sessions (`/resume`, `-c`, or `-r <id>`), connects user-configured MCP servers
  over stdio or HTTP, and loads `AGENTS.md` rules, skills, hooks, and custom agents.
- Sandbox is opt-in (`--sandbox workspace`, `read-only`, or `strict`), kernel-enforced on
  Linux (Landlock) and macOS (Seatbelt); off by default. No telemetry or auto-update; the
  only egress is the model provider, configured MCP servers, and opt-in `web_fetch` hosts.
- `/usage` reports token usage, the cached input share, and a local cost estimate; the
  optional status line can show `cache` and `cost`.

## Container

A public multi-arch image (linux/amd64, linux/arm64) is published under the
previous product name; `open-build` images begin with the next release. The
image is **headless only** — one `-p` prompt per invocation. It ships no sandbox
(no `bubblewrap`), so do not pass `--sandbox`; the container boundary is the
isolation. The digest shown is the proof image's index digest, recorded under the previous
package name in `docs/evidence/04-distribution-proof/image-registry/`; substitute the next
release's image reference and digest. Mount the repo at `/work` and state at
`/home/app/.open-build`:

```sh
docker run --rm --user "$(id -u):$(id -g)" -e OPEN_BUILD_API_KEY \
  -e OPEN_BUILD_HOME=/home/app/.open-build \
  -v "$PWD":/work -w /work -v "$HOME/.open-build":/home/app/.open-build \
  ghcr.io/coruairc/open-build@sha256:8f5c484ed067143aab93aa90b1441101fd643a37924f1868eeaaa103d1f199be \
  -p "..." --output-format json --permission-mode auto
```

Details: [docs/container.md](docs/container.md).

## Build from source

Rust 1.94.0 is pinned by `rust-toolchain.toml`; see [docs/development.md](docs/development.md) for the toolchain and build commands.

## Documentation

- [`docs/README.md`](docs/README.md) — index of [install](docs/install.md), [configuration](docs/configuration.md), [container](docs/container.md), and [development](docs/development.md) notes.
- [User guide](crates/codegen/xai-grok-pager/docs/user-guide/README.md) — commands, configuration, sandbox, MCP, and headless mode.
- [`KNOWN-ISSUES.md`](KNOWN-ISSUES.md) — known gaps and unexercised surfaces.
- [`TESTING.md`](TESTING.md) — test plan and safe local runs.
- [`docs/planning.md`](docs/planning.md) — milestone plan, roadmap, requirements, and evidence.
- [`docs/evidence/`](docs/evidence/README.md) — committed proof of distribution and runtime checks.

## License

Apache-2.0. See [`LICENSE`](LICENSE), [`NOTICE`](NOTICE), and [`THIRD-PARTY-NOTICES`](THIRD-PARTY-NOTICES).
Upstream is [xai-org/grok-build](https://github.com/xai-org/grok-build). "DeepSeek" is a
trademark of its respective owner; this project merely uses DeepSeek's public API.
