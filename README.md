# Graviton

A Rust TUI workspace inspired by **Antigravity 2.0**, styled around the **Atom** pixel mascot with full mouse interaction, keyboard shortcuts, and optional live `agy` CLI integration.

---

## Layout Overview

```text
+-----------------------------------------------------------------------------------+
| [•••• GRAVITON [Atom]]  [Mode:Planning] [Hydrogen 4 94%] [agy:Sim] [Split] [Lab]  |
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
  - **Top Command Bar**: Switch agent modes (`Planning`, `Fast`, `Ask`, `Swarm`), select models and inspect quota (`Ctrl+M`), toggle `agy:Sim` / `agy:LIVE`, toggle Split Chat, and toggle side panels.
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
- **Themes & Session Memory**
  - **Built-in Themes**: `monochrome` (default low-glare graphite/zinc theme) and `atom-slate`.
  - **Custom Themes**: Install `.conf` themes via `Ctrl+T` (Theme Studio), `/theme install <path>`, `/theme new <name>`, `--install-theme <path>`, or drop files directly into `~/.config/graviton/themes/*.conf`.
  - **Simulator (`agy:Sim`, default)**: Instant local simulation paired with real workspace indexing, real `git diff`, real `~/.gemini` skill discovery, and real terminal command execution.
  - **Live Antigravity CLI (`--live` / `/live`)**: Streams responses line-by-line from `agy -p` with active `--mode` and `--sandbox` flags.
  - **Persistent Layout**: Panel visibility, active tabs, split view, active theme, Atom skin, alignment, and active model are saved to `~/.config/graviton/state.conf` across sessions.

## Installation & Usage

### Prerequisites

- Rust toolchain (`cargo`, `rustc`)
- Optional: `agy` CLI in `$PATH` or `~/.local/bin/agy` for `--live` mode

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
      --live                   Start with live `agy -p` CLI backend enabled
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
| `Ctrl+M` | Model Selection & Quota |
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

`/plan`, `/swarm`, `/schedule`, `/automation`, `/run <cmd>`, `/atom`, `/skin <id>`, `/theme`, `/sleep`, `/boost`, `/grill-me`, `/compact`, `/teamwork`, `/learn`, `/split`, `/live`, `/clear`, `/help`

## Development

```bash
cargo test
```

## License

[MIT](LICENSE)
