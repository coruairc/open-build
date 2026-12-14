# open-build clone (not available)

The upstream Grok Build `clone` command (a Grove content-store clone with a
projected working tree) is **not part of open-build**. The binary has no
`clone` subcommand, and `open-build worktree` has no `redirect`
subcommands (`open-build --help` and `open-build worktree --help`
list what exists).

To work in a separate checkout, use a normal `git clone`, or a session
worktree with `open-build -w [NAME]` / `open-build worktree create`
(see [Sessions](17-sessions.md)).
