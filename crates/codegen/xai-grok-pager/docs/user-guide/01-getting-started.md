# Getting Started

open-build is a terminal-based AI coding assistant from DeepSeek. It runs as a TUI (Terminal User Interface) that understands your codebase, executes shell commands, edits files, searches the web, and manages tasks.

You can use it interactively as a full-screen TUI, run it headlessly for scripting and CI/CD, or integrate it into editors via the Agent Client Protocol (ACP).

---

## Installation

Prebuilt releases are packaged per platform:

- **Linux** (x86_64, arm64) and **macOS** (x86_64, arm64): a tarball plus
  [`install.sh`](https://github.com/coruairc/open-build/blob/main/install.sh).
- **Windows x86_64**: a `.zip` (`open-build-<version>-x86_64-pc-windows-msvc.zip`,
  with `open-build.exe` at the top level) plus
  [`install.ps1`](https://github.com/coruairc/open-build/blob/main/install.ps1).
  The Windows artifacts are wired into the release workflow but have not been
  published or executed on a Windows host yet.

You can also build the binary from source in this repository and place it on
your `PATH`. The auto-updater was removed.

On Windows there is no sandbox backend: only `--sandbox off` is accepted, and
the session is not sandboxed (see [Sandbox](18-sandbox.md#platform-support)).

Verify the installation:

```bash
open-build --version
```

---

## First Launch

Start open-build by running:

```bash
open-build
```

open-build needs a DeepSeek API key. Get one from [platform.deepseek.com](https://platform.deepseek.com). Set the `OPEN_BUILD_API_KEY` environment variable:

```bash
export OPEN_BUILD_API_KEY="sk-..."
open-build
```

The legacy `DEEPSEEK_BUILD_API_KEY` and the DeepSeek vendor `DEEPSEEK_API_KEY`
are also read, in that order, when the primary name is unset. Or just launch
`open-build`: when no key variable is set and no saved key exists, the TUI opens
a masked `DeepSeek API key` prompt. Enter saves it to
`~/.open-build/credentials.json` (mode `0600`, written atomically) and continues
without restarting; Esc quits. The environment wins over the saved file, which
is used only when no variable is set. Headless runs never prompt.

---

## Basic Interaction

Once authenticated, open-build presents a full-screen TUI with two main areas:

- **Scrollback** -- the conversation history showing your prompts, open-build's responses, tool calls, file edits, and more.
- **Prompt** -- the input area at the bottom where you type messages.

Type a message and press `Enter` to send it. open-build reads files, runs commands, and edits code as needed. Each tool run streams into the scrollback in real time.

Press `Tab` to move focus between the prompt and the scrollback. While a turn is running, `Ctrl+C` cancels it once the composer is empty — with a draft, the first press only clears it. `Esc` never cancels a turn; mid-turn it shows a reminder to use `Ctrl+C`. Idle, press `Esc` twice within 800ms to clear a non-empty prompt, or (with an empty prompt and conversation messages) to open rewind — see [Keyboard Shortcuts](03-keyboard-shortcuts.md#escape). With the scrollback focused, use the arrow keys to select entries and to collapse or expand them. To navigate with `j`/`k` and fold with `h`/`l` instead, enable Vim mode.

### File References

Use `@` in your prompt to attach files:

```
@src/main.rs              # Attach a file
@src/main.rs:10-50        # Attach lines 10-50
@src/                     # Browse a directory
```

The `@` operator opens a fuzzy file picker. By default it respects `.gitignore` and hides dotfiles. Prefix with `!` to search hidden files:

```
@!.github                 # Search hidden files
@!.env                    # Attach a .env file
```

### Permissions

By default, open-build asks for permission before executing shell commands or editing files. You can approve individually or toggle always-approve mode:

- Press `Ctrl+O` to toggle always-approve mode
- Use the `--yolo` flag at launch: `open-build --yolo`
- Type `/always-approve` in the prompt to toggle the mode

---

## Key Concepts

### Sessions

Every conversation is a **session**. Sessions are automatically saved to `~/.open-build/sessions/` and can be resumed later. Each session tracks the full conversation history, tool calls, file edits, and task state.

- Start a new session: `Ctrl+N` or `/new`
- Resume a previous session: `/resume` in the TUI, or `--resume <ID>` from the CLI
- Continue the most recent session: `open-build -c`

### Scrollback

The scrollback is the main display area. It shows:

- **User prompts** -- your messages, rendered as sticky headers
- **Agent messages** -- open-build's responses with full markdown rendering and syntax highlighting
- **Thinking blocks** -- open-build's reasoning process (collapsible)
- **Tool calls** -- file edits (with inline diffs), command executions, search results, and more
- **Task lists** -- TODO items tracking progress

Collapse or expand the selected entry with the `Left`/`Right` arrow keys (or `h`/`l` and `e` in Vim mode). In Vim mode, press `y` to copy its content and `Y` to copy its metadata (for example, the command that ran). Press `Enter` to open it in the fullscreen viewer (in any mode).

### Tools

open-build has built-in tools for:

| Tool | Description |
|------|-------------|
| `read_file` / `search_replace` | Read and edit files with line-precise changes |
| `grep` | Regex search across your codebase (powered by ripgrep) |
| `list_dir` | List directory contents |
| `run_terminal_command` | Execute shell commands |
| `web_search` / `web_fetch` | Search the web and fetch URLs |
| `todo_write` | Create and manage task lists |
| `spawn_subagent` | Spawn parallel subagent sessions |
| `memory_search` | Search cross-session memory |

Tools can be extended with [MCP servers](05-configuration.md#mcp-servers) for integrations like GitHub, databases, and more.

### Slash Commands

Type `/` in the prompt to access commands. These provide quick actions without writing a full prompt:

```
/model deepseek-v4-pro                 # Switch model
/compact                          # Compress conversation history
/always-approve                   # Toggle always-approve mode
/new                              # Start a new session
```

See [Slash Commands](04-slash-commands.md) for the complete reference.

---

## Common Launch Options

```bash
# Launch the interactive TUI and submit an initial prompt as the first turn
open-build "fix the failing auth test and run it"

# Initial prompt in a new git worktree. Use --worktree=<name> (with `=`) so the
# prompt isn't swallowed as the worktree name — `open-build -w "refactor module X"`
# would treat "refactor module X" as the worktree label, not the prompt.
open-build --worktree=feat "refactor module X"

# Base the worktree on a specific branch (e.g. main) instead of the current HEAD:
open-build -w --ref main "implement feature from main"


# Start in a specific project directory
open-build --cwd ~/projects/my-app

# Add project-specific rules
open-build --rules "Always use TypeScript. Prefer functional components."

# Auto-approve all tool executions
open-build --yolo

# Use a specific model
open-build -m deepseek-v4-pro

# Resume a previous session
open-build --resume <session-id>

# Continue the most recent session
open-build -c

# Experimental scrollback-native render mode. Sticky: plain `open-build` reopens in
# the mode last chosen via --minimal/--fullscreen (or /minimal//fullscreen).
open-build --minimal

# Back to the standard fullscreen TUI (and make it sticky again)
open-build --fullscreen

# Headless mode (for scripts)
open-build -p "Explain this codebase"
```

---

## Headless Mode

Run open-build non-interactively for scripting, CI/CD, and automation:

```bash
open-build -p "Your prompt here"
```

Output formats:

| Format | Flag | Description |
|--------|------|-------------|
| `plain` | (default) | Human-readable text |
| `json` | `--output-format json` | Single JSON object with `text`, `stopReason`, `sessionId`, and `requestId` |
| `streaming-json` | `--output-format streaming-json` | NDJSON event stream for real-time processing |

Example CI/CD usage:

```bash
open-build -p "Review changes for bugs" --output-format json --yolo | jq -r '.text'
```

---

## Project Rules (AGENTS.md)

Add per-project instructions by creating an `AGENTS.md` file in your repository. open-build reads these files and injects their contents as a project-instructions message at the start of the conversation:

```
~/.open-build/AGENTS.md           # Global rules (apply to all projects)
<repo-root>/AGENTS.md       # Repository-level rules
<cwd>/AGENTS.md             # Directory-level rules (highest priority)
```

Deeper files take precedence. open-build also reads `CLAUDE.md` files for compatibility.

---

## Where to Go Next

| Document | What You Will Learn |
|----------|-------------------|
| [Keyboard Shortcuts](03-keyboard-shortcuts.md) | Complete reference for all key bindings |
| [Slash Commands](04-slash-commands.md) | All available `/` commands |
| [Configuration](05-configuration.md) | config.toml, pager.toml, environment variables |
