# Graviton

A standalone Rust TUI workspace inspired by **Antigravity 2.0**, styled around the **Atom** pixel mascot with a native Rust agentic tool-calling backend, full mouse interaction, keyboard shortcuts, and custom themes.

---

## Layout Overview

```text
+-----------------------------------------------------------------------------------+
| [•••• GRAVITON [Atom]]  [Mode:Planning] [Hydrogen 4 · —] [API:Auto] [Split] [Lab]  |
+-------------------+---------------------------------------+-----------------------+
| + New Conversation| Chat: Graviton Workspace              | Auxiliary Pane        |
| Chats Projects .. | v Overview (2/4 steps done)           | Agents Tasks Artifacts|
|                   |                                       | Review Term  Swarm    |
| * Graviton        | > You: ...                            |                       |
|   Swarm Audit     | * Atom Agent: ...                     | [Plan] Implementation |
|                   |   > read_file ... [done]              | ...                   |
|                   +---------------------------------------+                       |
|                   | Prompt Composer        [Atom Sprite]  |                       |
|                   | / Cmds  @ Mention  + Attach  [Send]   |                       |
+-------------------+---------------------------------------+-----------------------+
```

## Features

- **Full Antigravity 2.0 Surfaces**
  - **Top Command Bar**: Switch agent modes (`Planning`, `Fast`, `Ask`, `Swarm`), select models and inspect quota (`Ctrl+M`), configure LLM provider (`Ctrl+P`), toggle Split Chat, and toggle side panels.
  - **Left Sidebar**: Manage Conversations (with pinning), Projects & Workspaces, Scheduled Tasks / Cron Automations, Skills / Plugins / Rules / Hooks / MCPs (auto-discovered from `~/.gemini`), and Global / Project-Override Settings (`Tool Execution Policy`, `Terminal Sandbox`, `File Access`, `Internet Access`).
  - **Chat Canvas**: Collapsible Overview step checklist, Split Chat mode (`F4` / `/split`), expandable Tool Call blocks, interactive `[Approve]` / `[Deny]` command gates, `/` slash-command menu, and `@` workspace/skill/conversation mention menu.
  - **Right Auxiliary Pane**: Six tabs — `Agents` (Subagents), `Tasks` (Background Tasks), `Artifacts`, `Review` (live `git status` / `git diff`), `Term` (interactive shell runner), and `Swarm` (message board + clickable Sidecar Kanban).
- **Atom Mascot Engine**
  - Truecolor half-block (`▀` / `▄`) pixel rendering in the prompt bar with 5 skins: **Atom V2**, **Atom Classic**, **Cozy Chibi**, **base qt.**, and **Atomic Neon Cat**.
  - Reacts to agent lifecycle (`idle`, `thinking`, `typing`, `running`, `exploring`, `approval`, `done`, `error`), user sentiment (`happy`, `angry`, `sad`), quota exhaustion (`sleeping` at `0%`), and Swarm execution (`Orchestrator` + `Hydrogen` / `Neon` / `Carbon` mini-Atoms).
  - **Atom Lab** modal (`Ctrl+L` or right-click on Atom) to preview and equip skins.
- **Mouse & Keyboard Parity**
  - Every tab, sidebar item, tool card, approval button, Kanban card, modal, and Atom sprite is directly clickable.
  - Global `Ctrl` / `Alt` shortcuts include Russian keyboard layout fallbacks.
- **Native Rust Agent Backend, Live Models & Quotas**
  - **Built-in Tool-Calling Loop**: Executes `run_command`, `read_file`, `write_file`, `edit_file`, `list_dir`, `grep_search`, `create_artifact`, `update_steps`, and `invoke_subagent` directly in Rust, honoring sandbox policies, allowlists/denylists, and interactive `[Approve]` / `[Deny]` gates.
  - **Multi-Provider (`Ctrl+P` / `/provider`)**: Auto-detects or configures local `llama-server` (`127.0.0.1:8080`, reading `~/.config/llama-server/api-key`), `GEMINI_API_KEY` (Gemini REST API), OpenAI-compatible endpoints, local Ollama (`11434`), or `agy` CLI.
  - **Antigravity Backend Note**: Because the desktop Antigravity 2.0 Electron app does not expose a public standalone API for third-party Rust binaries, Google Antigravity account models and quotas are accessed via the documented `agy` CLI (`agy models`, `agy usage --json`, `agy -p`), while local/API models run directly through Graviton's native Rust engine without `agy`.
  - **Live Model & Quota Sync (`Ctrl+M`, press `r` to sync)**: Fetches real models and quota percentages from `agy models` / `agy usage --json`, `~/.antigravity-atom/limits.json`, `/v1/models` (`llama-server` / Ollama / OpenAI), or `/v1beta/models` (Gemini API).
  - **Persistent Layout & Themes**: Panel visibility, active tabs, split view, active theme (`monochrome` by default, `atom-slate`, or custom `~/.config/graviton/themes/*.conf`), Atom skin, alignment, and provider settings persist in `~/.config/graviton/`.

## Installation & Usage

### Prerequisites

- Rust toolchain (`cargo`, `rustc`)
- At least one model provider: local `llama-server` / Ollama, `GEMINI_API_KEY`, `OPENAI_API_KEY`, or `agy` CLI (`~/.local/bin/agy`) for Google Antigravity account access

### Build & Run

```bash
git clone https://github.com/Nihoru/graviton.git
cd graviton
cargo build --release
./target/release/graviton
```

CLI options:

```text
graviton [OPTIONS]
  -p, --project <PROJECT>      Initial workspace / project directory
  -s, --skin <SKIN>            Initial Atom mascot skin (v2, atom, chibi, base-qt, neon-cat)
  -t, --theme <THEME>          Theme name (monochrome, atom-slate, or custom theme)
      --install-theme <PATH>   Install a custom .conf theme into ~/.config/graviton/themes/
      --live                   Pin backend provider to `agy` CLI
  -h, --help                   Print help
```

## Controls

### Mouse

| Target | Action |
| --- | --- |
| **Atom Sprite** | Left-click: Dance / Right-click: Context menu / `Alt+Click`: Flip side / `Shift+Click`: Cycle skin |
| **Sidebar / Aux Tabs** | Click to switch sections or toggle settings |
| **Chat Canvas** | Scroll wheel to scroll history; click tool cards to expand; click `[Approve]` / `[Deny]` |
| **Sidecar Kanban** | Click any card to advance its column (`Queued` -> `In Progress` -> `Done`) |

### Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+K` | Open Command Palette |
| `Ctrl+L` | Open Atom Lab (Skin Studio) |
| `Ctrl+N` | New Conversation |
| `Ctrl+M` | Model Selection & Quota (`r` to Sync) |
| `Ctrl+P` | Provider Studio (`llama-server` / Gemini / OpenAI / `agy`) |
| `Ctrl+T` | Theme Studio & Custom `.conf` Installer |
| `Ctrl+O` | Cycle Agent Mode |
| `Ctrl+B` / `F2` | Toggle Left Sidebar |
| `Ctrl+E` / `Ctrl+]` / `Ctrl+\` / `F3` | Toggle Right Auxiliary Pane |
| `F4` | Toggle Split Chat Canvas |
| `Alt+1` .. `Alt+6` | Switch Auxiliary Pane Tab |
| `Alt+A` | Flip Atom Left / Right |
| `Alt+S` | Cycle Atom Skin |
| `Tab` | Cycle Focus Between Panes |
| `F1` | Toggle Shortcuts Help |
| `Ctrl+Q` | Quit |

### Slash Commands

`/plan`, `/swarm`, `/provider`, `/schedule`, `/automation`, `/run <cmd>`, `/atom`, `/skin <id>`, `/theme`, `/sleep`, `/boost`, `/grill-me`, `/compact`, `/teamwork`, `/learn`, `/split`, `/live`, `/clear`, `/help`

### Custom Themes

Create or install `.conf` themes in `~/.config/graviton/themes/` (or press `Ctrl+T` / run `/theme new <name>`):

```ini
name=My Monochrome
bg_deep=#0b0d10
bg_panel=#101318
bg_card=#15191f
bg_elevated=#1d222a
border_subtle=#2c323c
border_focus=#9ca6b6
text_primary=#e0e4eb
text_secondary=#a6aebc
atom_cyan=#c0c8d4
```

Any omitted color keys fall back to the built-in `monochrome` palette.

## Development

```bash
cargo test
```

## License

[MIT](LICENSE)
