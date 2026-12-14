# Security Policy

Please report security vulnerabilities via our HackerOne program:

https://hackerone.com/x

Do not open public GitHub issues for security reports.

> Note (fork): the HackerOne program above is inherited from upstream
> [xai-org/grok-build](https://github.com/xai-org/grok-build). This personal
> `open-build` fork has no separate disclosure program; the contact above
> applies to the upstream codebase.

## Network & privacy

`open-build` is a local terminal agent. It has no telemetry, no analytics,
and no auto-update. The **only** network destinations are:

1. the configured model provider — default `https://api.deepseek.com`
   (`/chat/completions` and `/models`),
2. any MCP servers **you** configure (`[mcp_servers.<name>]` in
   `~/.open-build/config.toml`), plus loopback / local `AF_UNIX` sockets, and
3. when the off-by-default `web_fetch` tool is enabled
   (`[features] web_fetch = true`), the hosts it fetches — restricted to a
   built-in documentation allowlist unless `[toolset.web_fetch]
   allowed_domains` overrides it, and gated by a permission prompt for hosts
   outside that allowlist.

Your prompt, files, and tool output are sent to the configured provider so it
can answer; nothing is sent anywhere else. The API key is read from
`OPEN_BUILD_API_KEY`, then legacy `DEEPSEEK_BUILD_API_KEY`, then the DeepSeek
vendor `DEEPSEEK_API_KEY`, then `~/.open-build/credentials.json`; it is never
logged.

### Verifying the egress boundary

Two scripts in `scripts/` let you confirm this:

```sh
scripts/check-egress.sh          # static guard: forbidden hosts must be absent; prints a SOFT branding report
scripts/check-egress.sh --strict # also fails on remaining branding/ACP-namespace strings
```

`check-egress.sh` scans `crates`, `prod`, and `third_party` for legacy xAI,
telemetry, and upload destinations (`api.mixpanel.com`, `sentry.io`, `auth.x.ai`,
`gs://`, `s3://`, …). It must print `HARD egress gate: OK` and exit 0.

```sh
scripts/sandbox-run.sh [open-build args...]   # e.g. --version, -p "hi"
```

`sandbox-run.sh` runs the binary under an `LD_PRELOAD` shim that permits
`connect()` only to loopback, `AF_UNIX`, and the resolved addresses of
`$OPEN_BUILD_EGRESS_HOST` (default `api.deepseek.com`). Any other attempt is
refused with `ECONNREFUSED` and printed as
`sandbox-run: BLOCKED connect to <ip>`. Set `BIN=` to point at a different
binary.

Where available, `strace -f -e trace=connect ./target/release/open-build -p "hi"`
gives the same picture at the syscall level. Observed destinations for
`--version`/`--help` are none; a single prompt contacts only `api.deepseek.com:443`
plus one local `AF_UNIX` socket. See [`TESTING.md`](TESTING.md) for the procedure.
