<!-- generated-by: gsd-doc-writer -->

# Install and uninstall open-build

`open-build` ships as a single binary plus an `ob` shortcut; `dsb` remains as a
deprecated alias for one release. This page covers installing it from the
published release on Linux and macOS, verifying the download, upgrading,
uninstalling it completely, and what to do when a step fails. To build from
source instead, see the [README](../README.md#build-from-source).

## What you get

| Item | Detail |
|------|--------|
| Binary | `open-build` — the TUI, headless mode, and agent subcommands |
| Shortcut | `ob`, a symlink to `open-build` in the same directory; the one-release deprecated alias is `dsb` |
| Install location | `${INSTALL_DIR:-$HOME/.local/bin}` for `install.sh`; `$(brew --prefix)/bin` for Homebrew |
| Privileges | None. `install.sh` never calls `sudo`; it installs under your home directory by default |
| State directory | `~/.open-build/` (override with `OPEN_BUILD_HOME`), created on first run, not by the installer |
| Network | The installer fetches the release tarball and `SHA256SUMS` from GitHub. No telemetry and no update check |

The tarball also contains `LICENSE`, `NOTICE`, `THIRD-PARTY-NOTICES`, and
`README.txt`. `install.sh` extracts only the `open-build` binary; Homebrew
installs the documentation under `$(brew --prefix)/share/doc/open-build/`.

The last published proof pre-release is
[**`v0.1.0-proof1`**](https://github.com/coruairc/open-build/releases/tag/v0.1.0-proof1)
(published 2026-11-26); `v0.1.0-proof2` followed it with a Windows zip. Both were
issued under the previous repository name, whose URL now redirects to
`coruairc/open-build`: their assets and installers carry the previous product
name. `open-build` artifacts, including the `ob` shortcut, begin with the next
release; substitute its tag for `<tag>` in the commands below. `v0.1.0` is
**not** published. GitHub's `latest` path covers stable releases only, so
`https://github.com/coruairc/open-build/releases/latest/download/...`
returns **404** while only pre-releases exist. Pin `VERSION` in every command.

### Requirements

`install.sh` uses whichever tool it finds first:

| Needed | Used for |
|--------|----------|
| `curl` or `wget` | Downloading the tarball and `SHA256SUMS` |
| `sha256sum` or `shasum` | Checksum verification; the installer refuses to continue without one |
| `tar` | Extracting the binary |

### Supported platforms

| OS | Architectures | Published artifact |
|----|---------------|--------------------|
| Linux | `x86_64`, `aarch64` (glibc) | `.tar.gz` |
| macOS | Apple silicon (`arm64`), Intel (`x86_64`) | `.tar.gz` |
| Windows | `x86_64` | Zip on the next `open-build` release; the old-name `v0.1.0-proof2` has one (see [Windows](#windows)) |

The Linux artifacts are built for glibc (`*-unknown-linux-gnu`) on the
`ubuntu-22.04` runner, so **glibc 2.35 is the practical floor**; musl-based
distributions such as Alpine are not supported by these artifacts. No macOS
minimum is recorded in the tree, and neither floor is exercised here — treat
older systems as untested.

## Linux

### Install

```sh
curl -fsSL https://github.com/coruairc/open-build/releases/download/<tag>/install.sh \
  | VERSION=<tag> sh
```

`VERSION` accepts a `v`-prefixed tag or the bare version (for the last
old-name release, `v0.1.0-proof1` or `0.1.0-proof1`). The script:

1. Downloads `open-build-<version>-<target>.tar.gz` and the release's
   `SHA256SUMS`.
2. Verifies the tarball's SHA-256 against `SHA256SUMS` **before extracting**.
   On a mismatch, or when the tarball is not listed, it aborts and installs
   nothing.
3. Extracts the binary to `${INSTALL_DIR:-$HOME/.local/bin}` (creating the
   directory if needed) and marks it executable.
4. Creates the `ob` symlink and the deprecated `dsb` alias. A real `ob` or
   `dsb` file is never replaced, and a symlink pointing somewhere unrelated is
   left alone; a symlink whose target contains `open-build` (or is dangling) is
   repointed at the installed binary.
5. Prints the installed version, and warns if the install directory is not on
   your `PATH`.

### Custom install directory

```sh
curl -fsSL https://github.com/coruairc/open-build/releases/download/<tag>/install.sh \
  | INSTALL_DIR=/opt/bin VERSION=<tag> sh
```

`/opt/bin` must already be writable by you. The installer never elevates, so on
a typical system it stops with `not writable`; use a directory you own (for
example `INSTALL_DIR="$HOME/bin"`) or change the directory's ownership first.

### Verify

```sh
open-build --version
# open-build <version> (<12-hex commit>)

ob --version
# open-build <version> (<12-hex commit>)

dsb --version   # deprecated alias
# open-build <version> (<12-hex commit>)
```

The parenthesized value is the 12-character commit of the tagged source. The
`v0.1.0-proof1` release printed `0.1.0-proof1 (b14d28eb2bc7)` but installed the
previous-name binary; the first `open-build` release prints the new name. If a
command is not found, see [`ob: command not found`](#ob-command-not-found).

### Upgrade

There is no auto-updater and the binary makes no update check; upgrading means
rerunning the installer with a newer tag:

```sh
VER=<published-open-build-tag>
curl -fsSL "https://github.com/coruairc/open-build/releases/download/$VER/install.sh" \
  | VERSION="$VER" sh
```

The rerun overwrites `open-build` in place and leaves the `ob` and deprecated
`dsb` shortcuts working. The last old-name releases are `v0.1.0-proof1` (four
tarballs) and `v0.1.0-proof2` (which added the Windows zip); `open-build`
assets start with the next release.

### Uninstall

```sh
curl -fsSL https://github.com/coruairc/open-build/releases/download/<tag>/install.sh \
  | sh -s -- --uninstall
```

With a custom directory, pass the same `INSTALL_DIR`:

```sh
curl -fsSL https://github.com/coruairc/open-build/releases/download/<tag>/install.sh \
  | INSTALL_DIR=/opt/bin sh -s -- --uninstall
```

`--uninstall` makes no network calls of its own; the `curl` only fetches the
script. If you saved a copy, `sh install.sh --uninstall` works offline. It
removes `$INSTALL_DIR/open-build` and any `ob` or `dsb` symlink whose target
contains `open-build` (or is dangling); a real file, or a symlink to an
unrelated path, is left in place. Configuration and saved credentials are **not** removed — see
[Uninstall completely](#uninstall-completely).

## macOS

### Homebrew (Apple silicon and Intel)

```sh
brew tap coruairc/open-build
brew trust coruairc/open-build   # Homebrew's trust gate for third-party taps
brew install open-build
```

Homebrew 7 refuses to load a formula from an untrusted third-party tap; without
the `brew trust` line, `brew install` stops with
`Refusing to load formula ... from untrusted tap`. `brew trust` records the tap
as trusted for this Homebrew installation.

The formula installs the prebuilt tarball for the host architecture
(`on_arm` / `on_intel`), the `ob` shortcut and deprecated `dsb` alias, and the
license/notice files. There is no source build, no `head`, and no Xcode
dependency. The tap is **macOS only**: on Homebrew for Linux the formula has no
URL for the platform and `brew` reports `formula requires at least a URL`, so
Linux users should use `install.sh`.

The tap repository `coruairc/homebrew-open-build` carries
`Formula/open-build.rb`; its open-build release is the next tag after the
old-name `0.1.0-proof1` pin.
<!-- VERIFY: the tap coruairc/homebrew-open-build must remain public with Formula/open-build.rb; reachable 2026-11-27, but its availability is outside this repository -->

### Verify

```sh
open-build --version
# open-build <version> (<12-hex commit>)
```

### Upgrade

```sh
brew upgrade open-build
```

This replaces the binary when the formula's `version` moves. While the formula
stays pinned to the old-name `0.1.0-proof1`, the command is a no-op.

### Uninstall

```sh
brew uninstall open-build
brew untap coruairc/open-build   # optional: drop the tap as well
```

`brew uninstall` removes the binary and the `ob`/`dsb` symlinks. It leaves
`~/.open-build/` in place — see
[Uninstall completely](#uninstall-completely).

### Tarball fallback

If you prefer not to use Homebrew, the pinned `install.sh` line works unchanged:

```sh
curl -fsSL https://github.com/coruairc/open-build/releases/download/<tag>/install.sh \
  | VERSION=<tag> sh
```

Or download the darwin tarball and run the binary directly:

```sh
VER=<version>
curl -fLO "https://github.com/coruairc/open-build/releases/download/v$VER/open-build-$VER-aarch64-apple-darwin.tar.gz"
tar -xzf "open-build-$VER-aarch64-apple-darwin.tar.gz" open-build
./open-build --version
```

Use `x86_64-apple-darwin` instead of `aarch64-apple-darwin` on Intel. This
manual path skips `install.sh`'s checksum verification and its `ob`/`dsb`
shortcuts; move the binary onto your `PATH` yourself if you want it installed.

### Signing and Gatekeeper

The macOS binaries are **ad-hoc signed** and **not notarized**; they carry no
Apple Developer ID signature. That is sufficient for a Homebrew tap.

- A tarball fetched by `brew` or `curl` carries no `com.apple.quarantine`
  attribute, so no Gatekeeper prompt is expected.
- A copy downloaded through a browser may be quarantined. If macOS blocks the
  first launch, right-click the binary and choose **Open**, or clear the
  attribute:

```sh
xattr -d com.apple.quarantine /path/to/open-build
```

Notarization is not required to distribute through a Homebrew tap; it becomes
relevant only for a signed `.app` or `.pkg` distributed outside a package
manager.

## Windows

The release workflow builds and packages Windows `x86_64` artifacts:

- `v0.1.0-proof1` carried only the four Linux/macOS tarballs, `SHA256SUMS` and
  `install.sh`. **The old-name `v0.1.0-proof2` pre-release added the Windows
  `x86_64-pc-windows-msvc` zip** (published and checksum-verified); the first
  `open-build` Windows zip ships with the next release.
- `install.ps1` has not been run on a Windows host; WIN-03 (ConPTY), WIN-05
  (installer executed) and WIN-06 (acceptance record) remain open.

The zip is named `open-build-<version>-x86_64-pc-windows-msvc.zip`, with
`open-build.exe` and the license/notice files at the top level, alongside
`install.ps1`, which installs to `%LOCALAPPDATA%\open-build\bin` without
elevation. No Windows install command is documented here until the installer
has been exercised on a Windows host.

Windows has no sandbox backend: only `--sandbox off` is accepted, and the
session is not sandboxed. User configuration lives at
`%USERPROFILE%\.open-build\config.toml`.

## Uninstall completely

Removing the binary is not the same as removing your data. To leave nothing
behind:

1. **Remove the binary and shortcut.** Use the uninstall command for your
   install method:
   - `install.sh` (Linux, macOS tarball): the `--uninstall` command above, with
     the same `INSTALL_DIR` you installed to.
   - Homebrew: `brew uninstall open-build` (and optionally
     `brew untap coruairc/open-build`).
2. **Remove the state directory** if you also want configuration and saved
   credentials gone:

   ```sh
   rm -rf "${OPEN_BUILD_HOME:-$HOME/.open-build}"
   ```

   This directory holds `config.toml`, saved sessions, logs, crash reports, and
   `credentials.json` (mode `0600`, written only when you save an API key at the
   TUI prompt). It is irreversible. Delete the directory; do not `cat`,
   `less`, or otherwise print `credentials.json` — there is no reason to read
   key material to remove it.
3. **Project-scoped files are separate.** A repository may contain
   `.ob/config.toml` (with legacy `.grok/` read as a fallback). Those live
   in the repository, not the global directory, and are not touched by any
   uninstall command here.

For a container install the binary is inside the image; removing the container
or image is the uninstall, and the mounted state directory follows step 2.

## Troubleshooting

### Unpinned install fails with 404

Symptom:

```
==> Resolving the latest release
curl: (22) The requested URL returned error: 404
```

`install.sh` asked for `releases/latest/download/...`, and `latest` excludes
pre-releases. Pin the tag, including the `VERSION=` variable:

```sh
curl -fsSL https://github.com/coruairc/open-build/releases/download/<tag>/install.sh \
  | VERSION=<tag> sh
```

### `ob: command not found`

The install directory is not on `PATH`; the installer prints a warning when this
is the case. Add it to your shell profile (`~/.profile`, `~/.bashrc`, or
`~/.zshrc`):

```sh
export PATH="$HOME/.local/bin:$PATH"
```

Use your `INSTALL_DIR` instead of `$HOME/.local/bin` if you installed elsewhere,
then open a new shell and check:

```sh
command -v open-build
command -v ob
command -v dsb    # deprecated alias
```

### `Cannot write ... (not writable?)`

The chosen `INSTALL_DIR` is not writable by your user. The installer does not
use `sudo` and offers no elevation path. Pick a directory you own:

```sh
curl -fsSL https://github.com/coruairc/open-build/releases/download/<tag>/install.sh \
  | INSTALL_DIR="$HOME/bin" VERSION=<tag> sh
```

If the directory is read-only, the install fails and installs nothing.

### Checksum mismatch

Symptom:

```
!!  Checksum mismatch for open-build-<version>-<target>.tar.gz
!!  Aborting: the downloaded tarball does not match SHA256SUMS. Nothing was installed.
```

The download was truncated or altered in transit — for example by a proxy or TLS
interception. Nothing was installed, so no cleanup is needed. Retry the same
command; if it persists, inspect the network path rather than bypassing the
check. A related failure is
`<tarball> is not listed in SHA256SUMS (refusing to install an unverified tarball)`,
which means the release is missing the asset for your target.

If the script reports
`Neither sha256sum nor shasum is available to verify the checksum`, install one
of those tools; the installer will not proceed unverified.

### Homebrew refuses the tap

```
Refusing to load formula ... from untrusted tap coruairc/open-build
```

Run the trust step, then install again:

```sh
brew trust coruairc/open-build
brew install open-build
```

### macOS blocks the binary

A browser download may carry `com.apple.quarantine`, producing
"cannot be opened because the developer cannot be verified" or "is damaged".
Homebrew- and curl-installed copies should not prompt. For a browser copy,
right-click **Open**, or:

```sh
xattr -d com.apple.quarantine /path/to/open-build
```

If the prompt persists, confirm you cleared the attribute on the binary you are
actually running (`xattr -l /path/to/open-build`).

### Unsupported platform

```
Unsupported platform: <os>/<arch>. Supported: Linux x86_64/arm64, macOS x86_64/arm64.
```

`install.sh` has no artifact for that OS/architecture. Build from source
following the [README](../README.md#build-from-source), or use a supported
machine. Windows is covered above and has no published artifact yet.

## Next steps

- [README quick start](../README.md#quick-start) — API key setup and the first
  session.
- [Getting started](../crates/codegen/xai-grok-pager/docs/user-guide/01-getting-started.md)
  — first launch, headless mode, and the TUI.
- [TESTING.md](../TESTING.md) — test plan and safe local runs.
- [KNOWN-ISSUES.md](../KNOWN-ISSUES.md) — known gaps and unexercised surfaces.
