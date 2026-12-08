use crate::agent::{
    AgentEvent, AgentTurnInput, ProviderConfig, ProviderKind, default_provider_path,
    load_provider_config, run_agent_turn, save_provider_config, sync_models_and_limits,
    test_provider_connection,
};
use crate::atom::{
    AtomAlign, AtomSkinId, AtomState, SwarmMiniAtom, TintMode, detect_user_mood,
};
use crate::model::*;
use crate::persistence::{SavedUiState, load_state, save_state};
use crate::theme::{
    MONOCHROME_THEME, Theme, ThemeEntry, create_theme_template, discover_themes,
    install_theme_file, parse_theme_file,
};
use crate::workspace::{
    build_mention_candidates, discover_customizations, execute_shell_command, find_agy_binary,
    inspect_git_review, scan_workspace_files,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

#[derive(Debug, Clone)]
pub enum ClickAction {
    // Top bar
    ToggleSidebar,
    ToggleAux,
    ToggleSplit,
    ToggleLiveBackend,
    OpenProviderConfig,
    SelectProviderKind(ProviderKind),
    SelectProviderField(usize),
    TestProviderConnection,
    SaveProviderConfig,
    OpenModelPicker,
    OpenThemePicker,
    CycleTheme,
    CycleMode,
    OpenAtomLab,
    OpenCommandPalette,
    OpenHelp,
    FocusPane(FocusPane),

    // Sidebar
    NewConversation,
    SelectSidebarSection(SidebarSection),
    SelectConversation(usize),
    PinConversation(usize),
    SelectProject(usize),
    OpenNewProjectModal,
    ToggleAutomation(usize),
    RunAutomationNow(usize),
    OpenNewAutomationModal,
    ToggleSkill(usize),
    ToggleSettingsScope(bool), // false = Global, true = Project
    CycleToolPolicy,
    ToggleSandbox,
    CycleNonWorkspaceAccess,
    CycleInternetAccess,
    ToggleNotifications,
    ToggleWideConv,
    ToggleKeepAwake,
    ToggleProjectOverride,
    CycleProjectFileAccess,
    CycleProjectInternetAccess,
    ToggleProjectSandbox,
    CycleProjectAutoExec,

    // Chat Canvas
    ToggleOverview,
    ToggleToolExpand(usize), // message index
    ApproveAction(usize, bool), // message index, approved
    ScrollChat(isize),

    // Composer & Atom
    AtomClick {
        right: bool,
        alt: bool,
        shift: bool,
        col: u16,
        row: u16,
    },
    SendOrStop,
    AttachDemoFile,
    SelectPopupItem(usize),
    ToggleComposerSlash,
    ToggleComposerMention,

    // Auxiliary Pane
    SelectAuxTab(AuxTab),
    SelectArtifact(usize),
    SelectChangedFile(usize),
    KillSubagent(usize),
    KillTask(usize),
    SelectTerminal(usize),
    FocusTerminalInput,
    MoveKanbanCard(usize),

    // Modals & Context Menu
    CloseModal,
    EquipSkin(AtomSkinId),
    SelectModel(usize),
    RefreshModels,
    SelectTheme(usize),
    InstallThemeFromInput,
    CreateThemeTemplate,
    ExecutePaletteItem(usize),
    AtomCtxDance,
    AtomCtxOpenLab,
    AtomCtxFlipSide,
    AtomCtxCycleSkin,
    AtomCtxToggleSleep,
    SubmitModal,
    SelectModalField(usize),
}

#[derive(Debug, Clone)]
pub struct HitRegion {
    pub rect: Rect,
    pub action: ClickAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalKind {
    None,
    AtomLab,
    CommandPalette,
    ModelPicker,
    ThemePicker,
    ProviderConfig,
    Help,
    AtomContextMenu { x: u16, y: u16 },
    NewProject,
    NewAutomation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComposerPopup {
    None,
    Slash,
    Mention,
}

pub enum AsyncEvent {
    ShellDone {
        term_idx: usize,
        cmd: String,
        code: i32,
        output: String,
        task_id: Option<String>,
    },
    ModelsSynced {
        models: Vec<ModelSpec>,
        status: String,
    },
    Agent(AgentEvent),
}

#[derive(Debug, Clone)]
pub struct PaletteCommand {
    pub title: &'static str,
    pub shortcut: &'static str,
    pub category: &'static str,
    pub kind: PaletteActionKind,
}

#[derive(Debug, Clone, Copy)]
pub enum PaletteActionKind {
    NewConversation,
    ToggleSidebar,
    ToggleAux,
    ToggleSplit,
    OpenAtomLab,
    OpenModelPicker,
    OpenThemePicker,
    OpenProviderConfig,
    CycleMode,
    FlipAtomSide,
    CycleAtomSkin,
    DanceAtom,
    TriggerQuotaSleep,
    SwitchAux(AuxTab),
    SwitchSidebar(SidebarSection),
    OpenHelp,
    ToggleLive,
    Quit,
}

pub const PALETTE_COMMANDS: &[PaletteCommand] = &[
    PaletteCommand {
        title: "New Conversation",
        shortcut: "Ctrl+N",
        category: "Chat",
        kind: PaletteActionKind::NewConversation,
    },
    PaletteCommand {
        title: "Open Atom Lab (Skin Studio)",
        shortcut: "Ctrl+L",
        category: "Atom",
        kind: PaletteActionKind::OpenAtomLab,
    },
    PaletteCommand {
        title: "Make Atom Dance!",
        shortcut: "Click Atom",
        category: "Atom",
        kind: PaletteActionKind::DanceAtom,
    },
    PaletteCommand {
        title: "Flip Atom Left / Right",
        shortcut: "Alt+A",
        category: "Atom",
        kind: PaletteActionKind::FlipAtomSide,
    },
    PaletteCommand {
        title: "Cycle Atom Skin",
        shortcut: "Alt+S",
        category: "Atom",
        kind: PaletteActionKind::CycleAtomSkin,
    },
    PaletteCommand {
        title: "Toggle Quota Sleep Demo (Zzz)",
        shortcut: "/sleep",
        category: "Atom",
        kind: PaletteActionKind::TriggerQuotaSleep,
    },
    PaletteCommand {
        title: "Model Selection & Quota",
        shortcut: "Ctrl+M",
        category: "Agent",
        kind: PaletteActionKind::OpenModelPicker,
    },
    PaletteCommand {
        title: "Provider & API Backend (llama-server / Gemini / OpenAI)",
        shortcut: "Ctrl+P",
        category: "Agent",
        kind: PaletteActionKind::OpenProviderConfig,
    },
    PaletteCommand {
        title: "Theme Picker & Install Custom Theme",
        shortcut: "Ctrl+T",
        category: "Theme",
        kind: PaletteActionKind::OpenThemePicker,
    },
    PaletteCommand {
        title: "Cycle Agent Mode (Planning / Fast / Ask / Swarm)",
        shortcut: "Ctrl+O",
        category: "Agent",
        kind: PaletteActionKind::CycleMode,
    },
    PaletteCommand {
        title: "Toggle Left Sidebar",
        shortcut: "Ctrl+B / F2",
        category: "Layout",
        kind: PaletteActionKind::ToggleSidebar,
    },
    PaletteCommand {
        title: "Toggle Right Auxiliary Pane",
        shortcut: "Ctrl+E / F3",
        category: "Layout",
        kind: PaletteActionKind::ToggleAux,
    },
    PaletteCommand {
        title: "Toggle Side-by-Side Split Chat",
        shortcut: "/split",
        category: "Layout",
        kind: PaletteActionKind::ToggleSplit,
    },
    PaletteCommand {
        title: "Auxiliary: Subagents",
        shortcut: "Alt+1",
        category: "Aux",
        kind: PaletteActionKind::SwitchAux(AuxTab::Subagents),
    },
    PaletteCommand {
        title: "Auxiliary: Background Tasks",
        shortcut: "Alt+2",
        category: "Aux",
        kind: PaletteActionKind::SwitchAux(AuxTab::Tasks),
    },
    PaletteCommand {
        title: "Auxiliary: Artifacts",
        shortcut: "Alt+3",
        category: "Aux",
        kind: PaletteActionKind::SwitchAux(AuxTab::Artifacts),
    },
    PaletteCommand {
        title: "Auxiliary: Review (Git Diff)",
        shortcut: "Alt+4",
        category: "Aux",
        kind: PaletteActionKind::SwitchAux(AuxTab::Review),
    },
    PaletteCommand {
        title: "Auxiliary: Terminals",
        shortcut: "Alt+5",
        category: "Aux",
        kind: PaletteActionKind::SwitchAux(AuxTab::Terminals),
    },
    PaletteCommand {
        title: "Auxiliary: Swarm & Sidecar Kanban",
        shortcut: "Alt+6",
        category: "Aux",
        kind: PaletteActionKind::SwitchAux(AuxTab::Swarm),
    },
    PaletteCommand {
        title: "Sidebar: Projects",
        shortcut: "Sidebar",
        category: "Nav",
        kind: PaletteActionKind::SwitchSidebar(SidebarSection::Projects),
    },
    PaletteCommand {
        title: "Sidebar: Scheduled Tasks / Automations",
        shortcut: "Sidebar",
        category: "Nav",
        kind: PaletteActionKind::SwitchSidebar(SidebarSection::Automations),
    },
    PaletteCommand {
        title: "Sidebar: Skills, Plugins & MCP",
        shortcut: "Sidebar",
        category: "Nav",
        kind: PaletteActionKind::SwitchSidebar(SidebarSection::Skills),
    },
    PaletteCommand {
        title: "Sidebar: Settings & Permissions",
        shortcut: "Sidebar",
        category: "Nav",
        kind: PaletteActionKind::SwitchSidebar(SidebarSection::Settings),
    },
    PaletteCommand {
        title: "Toggle Live `agy -p` CLI Backend",
        shortcut: "/live",
        category: "Agent",
        kind: PaletteActionKind::ToggleLive,
    },
    PaletteCommand {
        title: "Keyboard & Mouse Shortcuts Help",
        shortcut: "F1",
        category: "Help",
        kind: PaletteActionKind::OpenHelp,
    },
    PaletteCommand {
        title: "Quit Graviton",
        shortcut: "Ctrl+Q",
        category: "App",
        kind: PaletteActionKind::Quit,
    },
];

pub struct App {
    pub should_quit: bool,
    pub tick: u64,
    pub focus: FocusPane,
    pub show_sidebar: bool,
    pub show_aux: bool,
    pub split_chat: bool,
    pub show_overview: bool,

    pub sidebar_section: SidebarSection,
    pub aux_tab: AuxTab,
    pub settings_project_scope: bool,
    pub global_settings: GlobalSettings,

    pub models: Vec<ModelSpec>,
    pub active_model: usize,
    pub agy_binary: Option<PathBuf>,

    pub projects: Vec<ProjectItem>,
    pub active_project: usize,
    pub workspace_files: Vec<String>,

    pub conversations: Vec<Conversation>,
    pub active_conv: usize,
    pub secondary_conv: usize,
    pub next_msg_id: usize,

    pub automations: Vec<ScheduledTaskItem>,
    pub skills: Vec<SkillItem>,

    pub subagents: Vec<SubagentItem>,
    pub tasks: Vec<BackgroundTaskItem>,
    pub artifacts: Vec<ArtifactItem>,
    pub selected_artifact: usize,
    pub changed_files: Vec<ChangedFileItem>,
    pub selected_file: usize,
    pub git_branch: String,
    pub is_git_repo: bool,
    pub terminals: Vec<TerminalSession>,
    pub active_terminal: usize,
    pub terminal_input: String,
    pub swarm_board: Vec<SwarmBoardMessage>,
    pub kanban: Vec<KanbanCard>,

    // Composer
    pub input: String,
    pub cursor_pos: usize, // byte offset (always on char boundary)
    pub pending_attachments: Vec<String>,
    pub popup: ComposerPopup,
    pub popup_idx: usize,

    // Atom Mascot
    pub skin: AtomSkinId,
    pub atom_align: AtomAlign,
    pub atom_state: AtomState,
    pub atom_mood_override: Option<AtomState>,
    pub atom_speech: String,
    pub atom_speech_ticks: u64,
    pub atom_dance_ticks: u64,
    pub swarm_crew: Vec<SwarmMiniAtom>,

    // Modals
    pub modal: ModalKind,
    pub atom_lab_filter: String,
    pub atom_lab_selected: usize,
    pub palette_query: String,
    pub palette_selected: usize,
    pub modal_field_a: String,
    pub modal_field_b: String,
    pub modal_focus_field: usize,

    // Themes
    pub themes: Vec<ThemeEntry>,
    pub active_theme_idx: usize,
    pub theme: Theme,
    pub themes_dir: Option<PathBuf>,
    pub theme_input: String,
    pub theme_input_focused: bool,

    // Native Rust Agent Backend & Provider
    pub provider: ProviderConfig,
    pub provider_path: Option<PathBuf>,
    pub provider_field: usize,
    pub provider_test_status: String,
    pub model_sync_status: String,
    pub agent_busy: bool,
    pub pending_approvals: HashMap<usize, Sender<bool>>,

    // Runtime & mouse hit-testing
    pub hit_regions: Vec<HitRegion>,
    pub sidebar_rect: Rect,
    pub chat_rect: Rect,
    pub aux_rect: Rect,
    pub status_toast: String,
    pub status_toast_ticks: u64,

    pub state_path: Option<PathBuf>,
    pub tx: Sender<AsyncEvent>,
    pub rx: Receiver<AsyncEvent>,
}

impl App {
    pub fn new(
        initial_dir: PathBuf,
        skin_override: Option<AtomSkinId>,
        theme_override: Option<String>,
        live_override: bool,
        state_path: Option<PathBuf>,
        themes_dir: Option<PathBuf>,
    ) -> Self {
        let saved = state_path
            .as_deref()
            .map(load_state)
            .unwrap_or_default();
        let skin = skin_override.unwrap_or(saved.skin);
        let live_backend = if live_override {
            true
        } else {
            saved.live_agy_backend
        };
        let mut themes = discover_themes(themes_dir.as_deref());
        let target_theme = theme_override.unwrap_or(saved.theme_id);
        let mut active_theme_idx = themes
            .iter()
            .position(|t| t.id == target_theme || t.name.eq_ignore_ascii_case(&target_theme))
            .unwrap_or(0);
        if active_theme_idx == 0 && target_theme != "monochrome" {
            let p = PathBuf::from(&target_theme);
            if p.is_file()
                && let Some(parsed) = parse_theme_file(&p)
            {
                themes.push(parsed);
                active_theme_idx = themes.len() - 1;
            }
        }
        let active_theme = themes
            .get(active_theme_idx)
            .map(|t| t.theme)
            .unwrap_or(MONOCHROME_THEME);
        let (tx, rx) = mpsc::channel();
        let agy_binary = find_agy_binary();
        let skills = discover_customizations();
        let workspace_files = scan_workspace_files(&initial_dir, 120);
        let (git_branch, changed_files, is_git_repo) = inspect_git_review(&initial_dir);

        let project_name = initial_dir
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "workspace".into());

        let mut projects = vec![ProjectItem {
            id: "proj-1".into(),
            name: project_name.clone(),
            path: initial_dir.clone(),
            branch: git_branch.clone(),
            file_count: workspace_files.len(),
            active: true,
            settings: ProjectSettings::default(),
        }];

        let atom_cli_dir = initial_dir.join("antigravity-cli");
        if atom_cli_dir.is_dir() && atom_cli_dir != initial_dir {
            projects.push(ProjectItem {
                id: "proj-2".into(),
                name: "antigravity-cli".into(),
                path: atom_cli_dir,
                branch: "main".into(),
                file_count: 14,
                active: false,
                settings: ProjectSettings::default(),
            });
        }

        let conv1 = Conversation {
            id: "conv-graviton".into(),
            title: "Graviton Workspace".into(),
            project_name: project_name.clone(),
            status_badge: AtomState::Idle,
            pinned: true,
            mode: AgentMode::Planning,
            steps: vec![
                OverviewStep {
                    title: "Render Left Sidebar & Nav".into(),
                    status: StepStatus::Done,
                },
                OverviewStep {
                    title: "Mount Atom Mascot on Prompt Bar".into(),
                    status: StepStatus::Done,
                },
                OverviewStep {
                    title: "Wire Mouse Clicks & Shortcuts".into(),
                    status: StepStatus::InProgress,
                },
                OverviewStep {
                    title: "Connect Auxiliary Pane Tabs".into(),
                    status: StepStatus::Pending,
                },
            ],
            messages: vec![
                ChatMessage {
                    id: 1,
                    kind: MessageKind::System,
                    timestamp: "23:41".into(),
                    text: "Welcome to Graviton (Atom Edition). Click any panel, tab, tool card, or Atom mascot directly with your mouse, or use Ctrl+K for the Command Palette.".into(),
                    attachments: vec![],
                },
                ChatMessage {
                    id: 2,
                    kind: MessageKind::User,
                    timestamp: "23:42".into(),
                    text: "Покажи все элементы Antigravity 2.0 в стиле маскота Atom с кликами мышью и шорткатами!".into(),
                    attachments: vec!["@src/atom.rs".into(), "@skills:antigravity-guide".into()],
                },
                ChatMessage {
                    id: 3,
                    kind: MessageKind::ToolCall {
                        tool_name: "read_file".into(),
                        target: "references/app.md + atom_status.py".into(),
                        status: "done · 14ms".into(),
                        expanded: false,
                        output: "Loaded Unified Interface Surfaces (Sidebar, Chat Canvas, Auxiliary Pane) & 5 Atom pixel skins (v2, atom, chibi, base-qt, neon-cat).".into(),
                    },
                    timestamp: "23:42".into(),
                    text: String::new(),
                    attachments: vec![],
                },
                ChatMessage {
                    id: 4,
                    kind: MessageKind::Assistant,
                    timestamp: "23:42".into(),
                    text: "Готово! Весь интерфейс Antigravity 2.0 воссоздан в TUI:\n• Слева: New Conversation, Chats, Projects, Scheduled Tasks, Skills/MCP и Settings (Global + Project Overrides).\n• В центре: Chat Canvas с Overview-чеклистом, сворачиваемыми tool-карточками, `/`-командами, `@`-упоминаниями и живым пиксельным маскотом Atom на панели ввода.\n• Справа (Auxiliary Pane): Subagents, Background Tasks, Artifacts, Review (Git Diff), интерактивные Terminals и Swarm/Sidecar.\n\nПопробуй кликнуть по Атому (танец!), Right-Click / Ctrl+L (Atom Lab), Alt+Click (переместить Атома влево/вправо), или введи `/swarm` или `/sleep`!".into(),
                    attachments: vec![],
                },
            ],
            scroll_from_bottom: 0,
        };

        let conv2 = Conversation {
            id: "conv-swarm-ops".into(),
            title: "Swarm Security Audit".into(),
            project_name,
            status_badge: AtomState::Watching,
            pinned: false,
            mode: AgentMode::Swarm,
            steps: vec![
                OverviewStep {
                    title: "Dispatch Hydrogen & Neon Workers".into(),
                    status: StepStatus::Done,
                },
                OverviewStep {
                    title: "Audit Sandbox Policies".into(),
                    status: StepStatus::Done,
                },
            ],
            messages: vec![
                ChatMessage {
                    id: 5,
                    kind: MessageKind::Assistant,
                    timestamp: "23:10".into(),
                    text: "Swarm crew completed sandbox review. Switch to the Swarm tab in the Auxiliary Pane (`Alt+6`) to inspect the shared message board and Kanban sidecar.".into(),
                    attachments: vec![],
                },
            ],
            scroll_from_bottom: 0,
        };

        let mut global_settings = GlobalSettings::default();
        global_settings.live_agy_backend = live_backend;
        let provider_path = if state_path.is_some() {
            default_provider_path()
        } else {
            None
        };
        let mut provider = provider_path
            .as_deref()
            .map(load_provider_config)
            .unwrap_or_default();
        if live_override {
            provider.kind = ProviderKind::AgyCli;
        }

        let models = ModelSpec::defaults();
        let active_model = saved.active_model.min(models.len().saturating_sub(1));

        let mut app = Self {
            should_quit: false,
            tick: 0,
            focus: FocusPane::Composer,
            show_sidebar: saved.show_sidebar,
            show_aux: saved.show_aux,
            split_chat: saved.split_chat,
            show_overview: saved.show_overview,

            sidebar_section: saved.sidebar_section,
            aux_tab: saved.aux_tab,
            settings_project_scope: false,
            global_settings,

            models,
            active_model,
            agy_binary,

            projects,
            active_project: 0,
            workspace_files,

            conversations: vec![conv1, conv2],
            active_conv: 0,
            secondary_conv: 1,
            next_msg_id: 100,

            automations: vec![
                ScheduledTaskItem {
                    id: "auto-1".into(),
                    name: "Nightly Cargo Test Digest".into(),
                    schedule: "0 2 * * *".into(),
                    tz: "Europe/Moscow".into(),
                    prompt: "Run cargo test and summarize regressions".into(),
                    enabled: true,
                    last_run: "today 02:00".into(),
                    next_run: "tomorrow 02:00".into(),
                    is_oneshot: false,
                },
                ScheduledTaskItem {
                    id: "auto-2".into(),
                    name: "PR & Diff Review Pulse".into(),
                    schedule: "*/30 * * * *".into(),
                    tz: "Europe/Moscow".into(),
                    prompt: "Check git diff and update Review tab".into(),
                    enabled: false,
                    last_run: "never".into(),
                    next_run: "paused".into(),
                    is_oneshot: false,
                },
            ],
            skills,

            subagents: vec![
                SubagentItem {
                    id: "sub-1".into(),
                    role: "UI Pixel Renderer".into(),
                    type_name: "research".into(),
                    model: "Gemini 4 Hydrogen".into(),
                    variant: TintMode::Hydrogen,
                    status: "completed".into(),
                    summary: "Ported 5 Atom pixel skins & half-block shader".into(),
                },
                SubagentItem {
                    id: "sub-2".into(),
                    role: "Diff & Sandbox Auditor".into(),
                    type_name: "self".into(),
                    model: "Gemini 4 Neon".into(),
                    variant: TintMode::Neon,
                    status: "waiting".into(),
                    summary: "Monitoring git status and approval policies".into(),
                },
            ],
            tasks: vec![
                BackgroundTaskItem {
                    id: "task-1".into(),
                    name: "Atom Lifecycle Hook Watcher".into(),
                    status: "running".into(),
                    elapsed: "01:42".into(),
                    logs: vec![
                        "[atom_hook] listening for thinking/typing/running events".into(),
                        "[atom_status] skin=v2 truecolor=enabled".into(),
                    ],
                },
                BackgroundTaskItem {
                    id: "task-2".into(),
                    name: "Workspace File Indexer".into(),
                    status: "done".into(),
                    elapsed: "0.2s".into(),
                    logs: vec!["Indexed workspace paths for @ mention popup".into()],
                },
            ],
            artifacts: vec![
                ArtifactItem {
                    id: "art-1".into(),
                    title: "Implementation Plan: Graviton".into(),
                    kind: "Plan".into(),
                    path: "brain/implementation_plan.md".into(),
                    content: "# Graviton\n\n## Architecture\n- Top Command Bar: Mode, Model, Quota, Panel Toggles\n- Left Sidebar: Chats, Projects, Automations, Skills, Settings\n- Center Chat Canvas: Overview, Stream, Approvals, Prompt Bar + Atom\n- Right Auxiliary Pane: Subagents, Tasks, Artifacts, Review, Terminals, Swarm\n\n## Mouse & Keyboard Parity\nEvery interactive widget registers a HitRegion for direct mouse click & scroll, plus full Ctrl/Alt/F1 shortcuts.".into(),
                },
                ArtifactItem {
                    id: "art-2".into(),
                    title: "Atom Mascot State Matrix".into(),
                    kind: "Spec".into(),
                    path: "brain/atom_states.md".into(),
                    content: "# Atom Mascot States & Controls\n\n- Click Atom -> Dance + sparkle groove\n- Right-click Atom / Ctrl+L -> Atom Lab Skin Studio\n- Alt+Click Atom / Alt+A -> Flip Left <-> Right\n- Shift+Click Atom / Alt+S -> Cycle Skin\n- Quota 0% / `/sleep` -> Quota Nap (Zzz)\n- `/swarm` -> Orchestrator Atom + Hydrogen/Neon/Carbon mini-Atoms\n- Thanks / Praise -> Happy blush (`^ ^`)\n- Frustration -> Angry red tint (`╲ ╱`)".into(),
                },
            ],
            selected_artifact: 0,
            changed_files,
            selected_file: 0,
            git_branch,
            is_git_repo,
            terminals: vec![TerminalSession {
                id: "term-1".into(),
                title: "bash · workspace".into(),
                cwd: initial_dir,
                running: false,
                lines: vec![
                    "Antigravity Terminal Session ready. Type a command below and press Enter (e.g. `ls`, `git status`, `uname -a`).".into(),
                ],
            }],
            active_terminal: 0,
            terminal_input: String::new(),
            swarm_board: vec![
                SwarmBoardMessage {
                    sender: "coordinator".into(),
                    target: "@all".into(),
                    body: "Swarm board initialized. Type `/swarm <goal>` to launch mini-Atom workers.".into(),
                    time: "23:40".into(),
                },
                SwarmBoardMessage {
                    sender: "hydrogen-1".into(),
                    target: "coordinator".into(),
                    body: "Pixel grid verified for v2, atom, chibi, base-qt, neon-cat.".into(),
                    time: "23:41".into(),
                },
            ],
            kanban: vec![
                KanbanCard {
                    title: "Half-block Atom renderer".into(),
                    owner: "hydrogen".into(),
                    column: "Done",
                },
                KanbanCard {
                    title: "Mouse HitRegion engine".into(),
                    owner: "neon".into(),
                    column: "In Progress",
                },
                KanbanCard {
                    title: "Live agy stream-json".into(),
                    owner: "carbon".into(),
                    column: "Queued",
                },
            ],

            input: String::new(),
            cursor_pos: 0,
            pending_attachments: vec![],
            popup: ComposerPopup::None,
            popup_idx: 0,

            skin,
            atom_align: saved.atom_align,
            atom_state: AtomState::Idle,
            atom_mood_override: None,
            atom_speech: "Ready! Click me to dance ~".into(),
            atom_speech_ticks: 55,
            atom_dance_ticks: 0,
            swarm_crew: vec![],

            modal: ModalKind::None,
            atom_lab_filter: String::new(),
            atom_lab_selected: AtomSkinId::ALL.iter().position(|&s| s == skin).unwrap_or(0),
            palette_query: String::new(),
            palette_selected: 0,
            modal_field_a: String::new(),
            modal_field_b: String::new(),
            modal_focus_field: 0,

            themes,
            active_theme_idx,
            theme: active_theme,
            themes_dir,
            theme_input: String::new(),
            theme_input_focused: false,

            provider,
            provider_path,
            provider_field: 0,
            provider_test_status: String::new(),
            model_sync_status: "Press Refresh or r to sync models & limits".into(),
            agent_busy: false,
            pending_approvals: HashMap::new(),

            hit_regions: Vec::with_capacity(128),
            sidebar_rect: Rect::default(),
            chat_rect: Rect::default(),
            aux_rect: Rect::default(),
            status_toast: String::new(),
            status_toast_ticks: 0,

            state_path,
            tx,
            rx,
        };
        if app.state_path.is_some() {
            app.trigger_model_sync();
        }
        app
    }

    pub fn trigger_model_sync(&mut self) {
        self.model_sync_status = "Syncing models & limits…".into();
        let cfg = self.provider.clone();
        let agy_bin = self.agy_binary.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let (models, status) = sync_models_and_limits(&cfg, agy_bin.as_deref());
            let _ = tx.send(AsyncEvent::ModelsSynced { models, status });
        });
    }

    pub fn active_theme_entry(&self) -> &ThemeEntry {
        &self.themes[self.active_theme_idx]
    }

    pub fn reload_themes(&mut self) {
        let cur_id = self
            .themes
            .get(self.active_theme_idx)
            .map(|t| t.id.clone())
            .unwrap_or_else(|| "monochrome".into());
        self.themes = discover_themes(self.themes_dir.as_deref());
        self.active_theme_idx = self
            .themes
            .iter()
            .position(|t| t.id == cur_id)
            .unwrap_or(0);
        self.theme = self.themes[self.active_theme_idx].theme;
    }

    pub fn equip_theme_idx(&mut self, idx: usize) {
        if let Some(entry) = self.themes.get(idx) {
            self.active_theme_idx = idx;
            self.theme = entry.theme;
            let name = entry.name.clone();
            self.set_toast(format!("Theme: {}", name));
            self.save_ui_state();
        }
    }

    pub fn install_theme_from_path(&mut self, raw_path: &str) -> bool {
        let expanded = if let Some(rest) = raw_path.strip_prefix("~/")
            && let Ok(home) = std::env::var("HOME")
        {
            PathBuf::from(home).join(rest)
        } else {
            PathBuf::from(raw_path)
        };
        let Some(dir) = self.themes_dir.clone() else {
            self.set_toast("No config directory available for theme installation");
            return false;
        };
        match install_theme_file(&expanded, &dir) {
            Ok(entry) => {
                let id = entry.id.clone();
                let name = entry.name.clone();
                self.themes = discover_themes(Some(&dir));
                self.active_theme_idx = self.themes.iter().position(|t| t.id == id).unwrap_or(0);
                self.theme = self.themes[self.active_theme_idx].theme;
                self.save_ui_state();
                self.set_toast(format!("Installed & equipped theme: {}", name));
                true
            }
            Err(e) => {
                self.set_toast(e);
                false
            }
        }
    }

    pub fn create_custom_theme_template(&mut self, name: &str) -> bool {
        let Some(dir) = self.themes_dir.clone() else {
            self.set_toast("No config directory available for themes");
            return false;
        };
        match create_theme_template(name, &dir) {
            Ok(entry) => {
                let id = entry.id.clone();
                let src = entry.source.clone();
                self.themes = discover_themes(Some(&dir));
                self.active_theme_idx = self.themes.iter().position(|t| t.id == id).unwrap_or(0);
                self.theme = self.themes[self.active_theme_idx].theme;
                self.save_ui_state();
                self.set_toast(format!("Created template: {}", src));
                true
            }
            Err(e) => {
                self.set_toast(e);
                false
            }
        }
    }

    pub fn save_ui_state(&self) {
        let Some(path) = &self.state_path else {
            return;
        };
        let theme_id = self
            .themes
            .get(self.active_theme_idx)
            .map(|t| t.id.clone())
            .unwrap_or_else(|| "monochrome".into());
        let st = SavedUiState {
            show_sidebar: self.show_sidebar,
            show_aux: self.show_aux,
            split_chat: self.split_chat,
            show_overview: self.show_overview,
            sidebar_section: self.sidebar_section,
            aux_tab: self.aux_tab,
            skin: self.skin,
            atom_align: self.atom_align,
            live_agy_backend: self.global_settings.live_agy_backend,
            active_model: self.active_model,
            theme_id,
        };
        save_state(path, &st);
    }

    pub fn active_project(&self) -> &ProjectItem {
        &self.projects[self.active_project]
    }

    pub fn active_project_mut(&mut self) -> &mut ProjectItem {
        &mut self.projects[self.active_project]
    }

    pub fn active_conv(&self) -> &Conversation {
        &self.conversations[self.active_conv]
    }

    pub fn active_conv_mut(&mut self) -> &mut Conversation {
        &mut self.conversations[self.active_conv]
    }

    pub fn active_model(&self) -> &ModelSpec {
        &self.models[self.active_model]
    }

    pub fn set_toast(&mut self, msg: impl Into<String>) {
        self.status_toast = msg.into();
        self.status_toast_ticks = 45;
    }

    pub fn set_atom_speech(&mut self, msg: impl Into<String>, ticks: u64) {
        self.atom_speech = msg.into();
        self.atom_speech_ticks = ticks;
    }

    pub fn current_atom_visual_state(&self) -> AtomState {
        if self.active_model().is_exhausted() {
            return AtomState::Sleeping;
        }
        if self.atom_dance_ticks > 0 {
            return AtomState::Dance;
        }
        if let Some(mood) = self.atom_mood_override {
            if self.agent_busy {
                return mood;
            }
        }
        self.atom_state
    }

    pub fn current_atom_tint(&self) -> Option<TintMode> {
        if self.active_model().is_exhausted() {
            return Some(TintMode::Sleep);
        }
        if !self.swarm_crew.is_empty() || self.atom_state == AtomState::Delegating {
            return Some(TintMode::Orchestrator);
        }
        None
    }

    pub fn filtered_slash_commands(&self) -> Vec<&'static SlashCommandDef> {
        let q = self.current_token_prefix('/').unwrap_or("");
        SLASH_COMMANDS
            .iter()
            .filter(|c| c.cmd.contains(q) || c.desc.to_lowercase().contains(&q.to_lowercase()))
            .collect()
    }

    pub fn filtered_mentions(&self) -> Vec<MentionCandidate> {
        let q = self.current_token_prefix('@').unwrap_or("").to_lowercase();
        let conv_titles: Vec<String> = self.conversations.iter().map(|c| c.title.clone()).collect();
        let term_titles: Vec<String> = self.terminals.iter().map(|t| t.title.clone()).collect();
        build_mention_candidates(&self.workspace_files, &conv_titles, &term_titles, &self.skills)
            .into_iter()
            .filter(|m| m.token.to_lowercase().contains(&q) || m.category.contains(&q))
            .take(12)
            .collect()
    }

    fn current_token_prefix(&self, sigil: char) -> Option<&str> {
        let before = &self.input[..self.cursor_pos.min(self.input.len())];
        let last_ws = before
            .rfind(|c: char| c.is_whitespace())
            .map(|i| i + 1)
            .unwrap_or(0);
        let tok = &before[last_ws..];
        if tok.starts_with(sigil) {
            Some(tok)
        } else {
            None
        }
    }

    fn update_composer_popup(&mut self) {
        if self.current_token_prefix('/').is_some() && !self.input[..self.cursor_pos].contains(' ') {
            self.popup = ComposerPopup::Slash;
            self.popup_idx = 0;
        } else if self.current_token_prefix('@').is_some() {
            self.popup = ComposerPopup::Mention;
            self.popup_idx = 0;
        } else {
            self.popup = ComposerPopup::None;
        }
    }

    pub fn apply_popup_selection(&mut self, idx: usize) {
        match self.popup {
            ComposerPopup::Slash => {
                let list = self.filtered_slash_commands();
                if let Some(item) = list.get(idx) {
                    self.input = format!("{} ", item.cmd);
                    self.cursor_pos = self.input.len();
                    self.popup = ComposerPopup::None;
                }
            }
            ComposerPopup::Mention => {
                let list = self.filtered_mentions();
                if let Some(item) = list.get(idx) {
                    let before = &self.input[..self.cursor_pos];
                    let after = &self.input[self.cursor_pos..];
                    let start = before
                        .rfind(|c: char| c.is_whitespace())
                        .map(|i| i + 1)
                        .unwrap_or(0);
                    let inserted = format!("{} ", item.token);
                    let new_str = format!("{}{}{}", &self.input[..start], inserted, after);
                    self.cursor_pos = start + inserted.len();
                    self.input = new_str;
                    if !self.pending_attachments.contains(&item.token) {
                        self.pending_attachments.push(item.token.clone());
                    }
                    self.popup = ComposerPopup::None;
                }
            }
            ComposerPopup::None => {}
        }
    }

    pub fn filtered_palette(&self) -> Vec<(usize, &'static PaletteCommand)> {
        let q = self.palette_query.trim().to_lowercase();
        PALETTE_COMMANDS
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                q.is_empty()
                    || c.title.to_lowercase().contains(&q)
                    || c.category.to_lowercase().contains(&q)
                    || c.shortcut.to_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn filtered_atom_skins(&self) -> Vec<AtomSkinId> {
        let q = self.atom_lab_filter.trim().to_lowercase();
        AtomSkinId::ALL
            .iter()
            .copied()
            .filter(|s| {
                q.is_empty()
                    || s.name().to_lowercase().contains(&q)
                    || s.id().contains(&q)
                    || s.tagline().to_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn on_tick(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        if self.atom_speech_ticks > 0 {
            self.atom_speech_ticks -= 1;
        }
        if self.atom_dance_ticks > 0 {
            self.atom_dance_ticks -= 1;
            if self.atom_dance_ticks == 0 && !self.agent_busy {
                self.atom_state = AtomState::Idle;
            }
        }
        if self.status_toast_ticks > 0 {
            self.status_toast_ticks -= 1;
        }

        // Poll async events (shell commands & native Rust agent backend)
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                AsyncEvent::ShellDone {
                    term_idx,
                    cmd,
                    code,
                    output,
                    task_id,
                } => {
                    if let Some(term) = self.terminals.get_mut(term_idx) {
                        term.running = false;
                        term.lines.push(format!("$ {}", cmd));
                        for line in output.lines().take(60) {
                            term.lines.push(line.to_string());
                        }
                        if term.lines.len() > 300 {
                            let drain = term.lines.len() - 300;
                            term.lines.drain(0..drain);
                        }
                    }
                    if let Some(tid) = task_id
                        && let Some(task) = self.tasks.iter_mut().find(|t| t.id == tid)
                    {
                        task.status = if code == 0 { "done".into() } else { "error".into() };
                        task.logs.push(format!("Exit code: {}", code));
                    }
                    let msg_id = self.alloc_msg_id();
                    self.active_conv_mut().messages.push(ChatMessage {
                        id: msg_id,
                        kind: MessageKind::ToolCall {
                            tool_name: "run_command".into(),
                            target: cmd,
                            status: format!("exit {}", code),
                            expanded: true,
                            output,
                        },
                        timestamp: "now".into(),
                        text: String::new(),
                        attachments: vec![],
                    });
                    self.atom_state = if code == 0 {
                        AtomState::Done
                    } else {
                        AtomState::Error
                    };
                    self.set_atom_speech(
                        if code == 0 {
                            "Command finished!"
                        } else {
                            "Command returned non-zero!"
                        },
                        45,
                    );
                }
                AsyncEvent::ModelsSynced { models, status } => {
                    let prev_id = self.active_model().id.clone();
                    if !models.is_empty() {
                        self.models = models;
                        self.active_model = self
                            .models
                            .iter()
                            .position(|m| m.id == prev_id)
                            .unwrap_or(0);
                    }
                    self.model_sync_status = status;
                }
                AsyncEvent::Agent(aev) => match aev {
                    AgentEvent::Status {
                        conv_idx,
                        atom_state,
                        speech,
                    } => {
                        self.atom_state = atom_state;
                        self.set_atom_speech(speech, 45);
                        if let Some(c) = self.conversations.get_mut(conv_idx) {
                            c.status_badge = atom_state;
                        }
                    }
                    AgentEvent::ToolExecuted {
                        conv_idx,
                        tool_name,
                        target,
                        status,
                        output,
                    } => {
                        let msg_id = self.alloc_msg_id();
                        if let Some(c) = self.conversations.get_mut(conv_idx) {
                            c.messages.push(ChatMessage {
                                id: msg_id,
                                kind: MessageKind::ToolCall {
                                    tool_name,
                                    target,
                                    status,
                                    expanded: false,
                                    output,
                                },
                                timestamp: "now".into(),
                                text: String::new(),
                                attachments: vec![],
                            });
                        }
                    }
                    AgentEvent::StepsUpdated { conv_idx, steps } => {
                        if let Some(c) = self.conversations.get_mut(conv_idx) {
                            c.steps = steps;
                        }
                    }
                    AgentEvent::ArtifactCreated {
                        title,
                        kind,
                        content,
                    } => {
                        let id = format!("art-{}", self.artifacts.len() + 1);
                        let path = format!(
                            "artifacts/{}.md",
                            title.to_lowercase().replace(' ', "_")
                        );
                        self.artifacts.insert(
                            0,
                            ArtifactItem {
                                id,
                                title,
                                kind,
                                path,
                                content,
                            },
                        );
                        self.selected_artifact = 0;
                        self.aux_tab = AuxTab::Artifacts;
                    }
                    AgentEvent::SubagentStarted { id, role, model } => {
                        self.subagents.insert(
                            0,
                            SubagentItem {
                                id,
                                role: role.clone(),
                                type_name: "native-agent".into(),
                                model,
                                variant: TintMode::Hydrogen,
                                status: "running".into(),
                                summary: format!("Working on {}", role),
                            },
                        );
                        self.swarm_crew.push(SwarmMiniAtom {
                            name: role,
                            model_variant: match self.swarm_crew.len() % 3 {
                                0 => TintMode::Hydrogen,
                                1 => TintMode::Neon,
                                _ => TintMode::Carbon,
                            },
                            state: AtomState::Working,
                            progress: 0.3,
                        });
                    }
                    AgentEvent::SubagentFinished { id, summary } => {
                        if let Some(s) = self.subagents.iter_mut().find(|s| s.id == id) {
                            s.status = "completed".into();
                            s.summary = summary;
                        }
                    }
                    AgentEvent::FilesMutated => {
                        let cwd = self.active_project().path.clone();
                        self.workspace_files = scan_workspace_files(&cwd, 120);
                        let (br, diffs, is_git) = inspect_git_review(&cwd);
                        self.git_branch = br;
                        self.changed_files = diffs;
                        self.is_git_repo = is_git;
                    }
                    AgentEvent::ApprovalRequired {
                        conv_idx,
                        command,
                        reason,
                        reply_tx,
                    } => {
                        let msg_id = self.alloc_msg_id();
                        self.pending_approvals.insert(msg_id, reply_tx);
                        if let Some(c) = self.conversations.get_mut(conv_idx) {
                            c.messages.push(ChatMessage {
                                id: msg_id,
                                kind: MessageKind::Approval {
                                    command,
                                    reason,
                                    state: ApprovalState::Pending,
                                },
                                timestamp: "now".into(),
                                text: String::new(),
                                attachments: vec![],
                            });
                            c.status_badge = AtomState::Approval;
                        }
                        self.atom_state = AtomState::Approval;
                        self.set_atom_speech("Needs your OK!", 80);
                    }
                    AgentEvent::FinalReply { conv_idx, text, ok } => {
                        self.agent_busy = false;
                        self.swarm_crew.clear();
                        let id = self.alloc_msg_id();
                        if let Some(c) = self.conversations.get_mut(conv_idx) {
                            c.messages.push(ChatMessage {
                                id,
                                kind: MessageKind::Assistant,
                                timestamp: "now".into(),
                                text,
                                attachments: vec![],
                            });
                            c.status_badge = if ok {
                                AtomState::Done
                            } else {
                                AtomState::Error
                            };
                        }
                        if let Some(mood) = self.atom_mood_override.take() {
                            self.atom_state = mood;
                            self.set_atom_speech(mood.label(self.skin), 45);
                        } else {
                            self.atom_state = if ok {
                                AtomState::Done
                            } else {
                                AtomState::Error
                            };
                            self.set_atom_speech(
                                if ok {
                                    "Done! Click me to celebrate!"
                                } else {
                                    "Check message / Ctrl+P Provider"
                                },
                                45,
                            );
                        }
                    }
                },
            }
        }
    }

    fn alloc_msg_id(&mut self) -> usize {
        let id = self.next_msg_id;
        self.next_msg_id += 1;
        id
    }

    pub fn submit_composer(&mut self) {
        let raw = self.input.trim().to_string();
        if raw.is_empty() {
            return;
        }
        self.input.clear();
        self.cursor_pos = 0;
        self.popup = ComposerPopup::None;

        if raw.starts_with('/') {
            self.handle_slash_command(&raw);
            return;
        }

        if self.active_model().is_exhausted() {
            let id = self.alloc_msg_id();
            self.active_conv_mut().messages.push(ChatMessage {
                id,
                kind: MessageKind::System,
                timestamp: "now".into(),
                text: "Active model is at 0% quota! Atom fell asleep (Zzz). Switch models in the Top Bar (`Ctrl+M`) to wake Atom up immediately.".into(),
                attachments: vec![],
            });
            self.atom_state = AtomState::Sleeping;
            self.set_atom_speech("Zzz… out of quota!", 60);
            return;
        }

        let attachments = std::mem::take(&mut self.pending_attachments);
        let id = self.alloc_msg_id();
        self.active_conv_mut().messages.push(ChatMessage {
            id,
            kind: MessageKind::User,
            timestamp: "now".into(),
            text: raw.clone(),
            attachments: attachments.clone(),
        });
        self.active_conv_mut().scroll_from_bottom = 0;

        if let Some(mood) = detect_user_mood(&raw) {
            self.atom_mood_override = Some(mood);
        }

        let conv_idx = self.active_conv;
        let conv = &self.conversations[conv_idx];
        let history: Vec<(String, String)> = conv
            .messages
            .iter()
            .filter_map(|m| match m.kind {
                MessageKind::User => Some(("user".into(), m.text.clone())),
                MessageKind::Assistant => Some(("assistant".into(), m.text.clone())),
                _ => None,
            })
            .collect();

        let proj = self.active_project();
        let policy = if proj.settings.override_enabled {
            proj.settings.auto_exec
        } else {
            self.global_settings.tool_policy
        };
        let sandbox = if proj.settings.override_enabled {
            proj.settings.sandbox_mode
        } else {
            self.global_settings.terminal_sandbox
        };
        let non_ws_access = if proj.settings.override_enabled {
            proj.settings.file_access
        } else {
            self.global_settings.non_workspace_access
        };
        let enabled_skills: Vec<String> = self
            .skills
            .iter()
            .filter(|s| s.enabled)
            .map(|s| s.name.clone())
            .collect();

        let req = AgentTurnInput {
            conv_idx,
            cwd: proj.path.clone(),
            mode: conv.mode,
            model_id: self.active_model().id.clone(),
            model_display: self.active_model().display_name.clone(),
            history,
            user_prompt: raw,
            attachments,
            enabled_skills,
            tool_policy: policy,
            sandbox,
            non_ws_access,
            allowlist: self.global_settings.command_allowlist.clone(),
            denylist: self.global_settings.command_denylist.clone(),
            provider: self.provider.clone(),
            agy_bin: self.agy_binary.clone(),
        };

        self.agent_busy = true;
        self.conversations[conv_idx].status_badge = AtomState::Thinking;
        self.atom_state = AtomState::Thinking;
        self.set_atom_speech("Thinking…", 45);

        let outer_tx = self.tx.clone();
        let (agent_tx, agent_rx) = mpsc::channel();
        thread::spawn(move || {
            for ev in agent_rx {
                if outer_tx.send(AsyncEvent::Agent(ev)).is_err() {
                    break;
                }
            }
        });
        thread::spawn(move || {
            run_agent_turn(req, agent_tx);
        });
    }

    fn handle_slash_command(&mut self, raw: &str) {
        let mut parts = raw.splitn(2, ' ');
        let cmd = parts.next().unwrap_or("");
        let arg = parts.next().unwrap_or("").trim();

        match cmd {
            "/help" => {
                self.modal = ModalKind::Help;
            }
            "/atom" => {
                self.modal = ModalKind::AtomLab;
            }
            "/skin" => {
                if let Some(sk) = AtomSkinId::from_str(arg) {
                    self.skin = sk;
                    self.set_toast(format!("Equipped skin: {}", sk.name()));
                    self.set_atom_speech(format!("New look: {}!", sk.name()), 45);
                } else {
                    self.skin = self.skin.next();
                    self.set_toast(format!("Cycled skin: {}", self.skin.name()));
                }
            }
            "/theme" => {
                if arg.is_empty() {
                    self.dispatch_action(ClickAction::OpenThemePicker);
                } else if let Some(path_str) = arg.strip_prefix("install ") {
                    self.install_theme_from_path(path_str.trim());
                } else if let Some(name_str) = arg.strip_prefix("new ") {
                    self.create_custom_theme_template(name_str.trim());
                } else if let Some(idx) = self
                    .themes
                    .iter()
                    .position(|t| t.id.eq_ignore_ascii_case(arg) || t.name.eq_ignore_ascii_case(arg))
                {
                    self.equip_theme_idx(idx);
                } else {
                    self.install_theme_from_path(arg);
                }
            }
            "/provider" => {
                self.dispatch_action(ClickAction::OpenProviderConfig);
            }
            "/sleep" => {
                if let Some(idx) = self.models.iter().position(|m| m.is_exhausted()) {
                    self.active_model = idx;
                    self.atom_state = AtomState::Sleeping;
                    self.set_atom_speech("Out of quota · Zzz…", 70);
                    self.set_toast("Switched to 0% quota model — Atom is sleeping");
                }
            }
            "/split" => {
                self.split_chat = !self.split_chat;
                self.set_toast(if self.split_chat {
                    "Split Chat Canvas enabled"
                } else {
                    "Single Chat Canvas"
                });
            }
            "/live" => {
                self.toggle_live_backend();
            }
            "/clear" => {
                self.active_conv_mut().messages.clear();
                self.set_toast("Cleared active conversation");
            }
            "/plan" => {
                self.active_conv_mut().mode = AgentMode::Planning;
                self.set_toast("Switched mode to Planning");
                if !arg.is_empty() {
                    self.input = arg.to_string();
                    self.cursor_pos = self.input.len();
                    self.submit_composer();
                }
            }
            "/swarm" | "/teamwork" => {
                self.active_conv_mut().mode = AgentMode::Swarm;
                self.aux_tab = AuxTab::Swarm;
                self.show_aux = true;
                let goal = if arg.is_empty() {
                    "Run parallel Swarm diagnostics across workspace"
                } else {
                    arg
                };
                self.input = goal.to_string();
                self.cursor_pos = self.input.len();
                self.submit_composer();
            }
            "/schedule" | "/automation" => {
                self.sidebar_section = SidebarSection::Automations;
                self.show_sidebar = true;
                if arg.is_empty() {
                    self.open_new_automation_modal();
                } else {
                    self.automations.push(ScheduledTaskItem {
                        id: format!("auto-{}", self.automations.len() + 1),
                        name: format!("Task: {}", arg),
                        schedule: "*/15 * * * *".into(),
                        tz: "Europe/Moscow".into(),
                        prompt: arg.to_string(),
                        enabled: true,
                        last_run: "never".into(),
                        next_run: "in 15m".into(),
                        is_oneshot: false,
                    });
                    self.set_toast("Scheduled new automation");
                }
            }
            "/run" => {
                if arg.is_empty() {
                    self.set_toast("Usage: /run <shell command>");
                } else {
                    self.run_command_with_policy(arg.to_string());
                }
            }
            "/compact" => {
                let count = self.active_conv().messages.len();
                let id = self.alloc_msg_id();
                self.active_conv_mut().messages.push(ChatMessage {
                    id,
                    kind: MessageKind::System,
                    timestamp: "now".into(),
                    text: format!("Compacted {} messages into conversation summary checkpoint.", count),
                    attachments: vec![],
                });
                self.atom_state = AtomState::Done;
                self.set_atom_speech("Context compacted!", 40);
            }
            "/boost" | "/grill-me" | "/learn" => {
                let id = self.alloc_msg_id();
                self.active_conv_mut().messages.push(ChatMessage {
                    id,
                    kind: MessageKind::System,
                    timestamp: "now".into(),
                    text: format!("Activated workflow `{}` {}", cmd, arg),
                    attachments: vec![],
                });
                self.atom_state = AtomState::Thinking;
                self.set_atom_speech(format!("Running {}", cmd), 40);
            }
            _ => {
                self.set_toast(format!("Unknown command: {} (try /help)", cmd));
            }
        }
        self.save_ui_state();
    }

    pub fn run_command_with_policy(&mut self, cmd: String) {
        let policy = if self.active_project().settings.override_enabled {
            self.active_project().settings.auto_exec
        } else {
            self.global_settings.tool_policy
        };

        let is_denied = self
            .global_settings
            .command_denylist
            .iter()
            .any(|d| cmd.contains(d));
        if is_denied {
            let id = self.alloc_msg_id();
            self.active_conv_mut().messages.push(ChatMessage {
                id,
                kind: MessageKind::System,
                timestamp: "now".into(),
                text: format!("Blocked by Command Denylist: `{}`", cmd),
                attachments: vec![],
            });
            self.atom_state = AtomState::Error;
            self.set_atom_speech("Blocked by denylist!", 45);
            return;
        }

        let is_allowed = self
            .global_settings
            .command_allowlist
            .iter()
            .any(|a| cmd.starts_with(a));

        if !is_allowed && matches!(policy, ToolExecutionPolicy::RequestReview | ToolExecutionPolicy::Strict)
        {
            let id = self.alloc_msg_id();
            self.active_conv_mut().messages.push(ChatMessage {
                id,
                kind: MessageKind::Approval {
                    command: cmd,
                    reason: format!("Policy `{}` requires explicit user approval.", policy.label()),
                    state: ApprovalState::Pending,
                },
                timestamp: "now".into(),
                text: String::new(),
                attachments: vec![],
            });
            self.atom_state = AtomState::Approval;
            self.set_atom_speech("Needs your OK!", 75);
            return;
        }

        self.spawn_shell_command(cmd);
    }

    pub fn spawn_shell_command(&mut self, cmd: String) {
        let term_idx = self.active_terminal;
        let cwd = self.active_project().path.clone();
        let sandbox = if self.active_project().settings.override_enabled {
            self.active_project().settings.sandbox_mode
        } else {
            self.global_settings.terminal_sandbox
        };
        if let Some(term) = self.terminals.get_mut(term_idx) {
            term.running = true;
        }
        let task_id = format!("task-{}", self.tasks.len() + 1);
        self.tasks.insert(
            0,
            BackgroundTaskItem {
                id: task_id.clone(),
                name: format!("$ {}", cmd),
                status: "running".into(),
                elapsed: "0.0s".into(),
                logs: vec![format!("cwd: {} (sandbox={})", cwd.display(), sandbox)],
            },
        );
        self.atom_state = AtomState::Running;
        self.set_atom_speech("Running command…", 50);

        let tx = self.tx.clone();
        thread::spawn(move || {
            let (code, output) = execute_shell_command(&cmd, &cwd, sandbox);
            let _ = tx.send(AsyncEvent::ShellDone {
                term_idx,
                cmd,
                code,
                output,
                task_id: Some(task_id),
            });
        });
    }

    pub fn toggle_live_backend(&mut self) {
        if self.provider.kind == ProviderKind::AgyCli {
            self.provider.kind = ProviderKind::Auto;
            self.set_toast("Provider switched to Auto (llama-server / Gemini / OpenAI)");
        } else {
            self.provider.kind = ProviderKind::AgyCli;
            self.set_toast("Provider switched to agy CLI");
        }
        if let Some(p) = &self.provider_path {
            save_provider_config(p, &self.provider);
        }
    }

    fn open_new_automation_modal(&mut self) {
        self.modal_field_a = "Hourly Workspace Health Check".into();
        self.modal_field_b = "0 * * * *".into();
        self.modal_focus_field = 0;
        self.modal = ModalKind::NewAutomation;
    }

    fn open_new_project_modal(&mut self) {
        self.modal_field_a = self.active_project().path.display().to_string();
        self.modal_field_b.clear();
        self.modal_focus_field = 0;
        self.modal = ModalKind::NewProject;
    }

    pub fn dispatch_action(&mut self, action: ClickAction) {
        match action {
            ClickAction::ToggleSidebar => {
                self.show_sidebar = !self.show_sidebar;
            }
            ClickAction::ToggleAux => {
                self.show_aux = !self.show_aux;
            }
            ClickAction::ToggleSplit => {
                self.split_chat = !self.split_chat;
            }
            ClickAction::ToggleLiveBackend => {
                self.dispatch_action(ClickAction::OpenProviderConfig);
            }
            ClickAction::OpenProviderConfig => {
                self.provider_test_status.clear();
                self.modal = ModalKind::ProviderConfig;
            }
            ClickAction::SelectProviderKind(kind) => {
                self.provider.kind = kind;
                if kind == ProviderKind::LlamaServer && self.provider.base_url.contains("openai") {
                    self.provider.base_url = "http://127.0.0.1:8080/v1".into();
                } else if kind == ProviderKind::OpenAi && self.provider.base_url.contains("127.0.0.1:8080") {
                    self.provider.base_url = "https://api.openai.com/v1".into();
                    if self.provider.model == "gemini-2.5-flash" {
                        self.provider.model = "gpt-4o-mini".into();
                    }
                } else if kind == ProviderKind::Gemini && self.provider.model == "gpt-4o-mini" {
                    self.provider.model = "gemini-2.5-flash".into();
                }
            }
            ClickAction::SelectProviderField(f) => {
                self.provider_field = f;
            }
            ClickAction::TestProviderConnection => {
                self.provider_test_status =
                    test_provider_connection(&self.provider, self.agy_binary.as_deref());
            }
            ClickAction::SaveProviderConfig => {
                if let Some(p) = &self.provider_path {
                    save_provider_config(p, &self.provider);
                }
                self.trigger_model_sync();
                self.modal = ModalKind::None;
                self.set_toast(format!("Provider saved: {}", self.provider.kind.label()));
            }
            ClickAction::OpenModelPicker => {
                self.modal = ModalKind::ModelPicker;
            }
            ClickAction::OpenThemePicker => {
                self.reload_themes();
                self.theme_input_focused = false;
                self.modal = ModalKind::ThemePicker;
            }
            ClickAction::CycleTheme => {
                let next = (self.active_theme_idx + 1) % self.themes.len().max(1);
                self.equip_theme_idx(next);
            }
            ClickAction::CycleMode => {
                let next = self.active_conv().mode.next();
                self.active_conv_mut().mode = next;
                self.set_toast(format!("Agent mode: {}", next.label()));
            }
            ClickAction::OpenAtomLab => {
                self.atom_lab_selected = AtomSkinId::ALL
                    .iter()
                    .position(|&s| s == self.skin)
                    .unwrap_or(0);
                self.modal = ModalKind::AtomLab;
            }
            ClickAction::OpenCommandPalette => {
                self.palette_query.clear();
                self.palette_selected = 0;
                self.modal = ModalKind::CommandPalette;
            }
            ClickAction::OpenHelp => {
                self.modal = ModalKind::Help;
            }
            ClickAction::FocusPane(p) => {
                self.focus = p;
            }
            ClickAction::NewConversation => {
                let n = self.conversations.len() + 1;
                let proj = self.active_project().name.clone();
                let msg_id = self.alloc_msg_id();
                self.conversations.insert(
                    0,
                    Conversation {
                        id: format!("conv-{}", n),
                        title: format!("New Session #{}", n),
                        project_name: proj,
                        status_badge: AtomState::Idle,
                        pinned: false,
                        mode: AgentMode::Planning,
                        steps: vec![],
                        messages: vec![ChatMessage {
                            id: msg_id,
                            kind: MessageKind::System,
                            timestamp: "now".into(),
                            text: "Started a fresh Antigravity 2.0 conversation. Type `/` for commands or `@` to attach files.".into(),
                            attachments: vec![],
                        }],
                        scroll_from_bottom: 0,
                    },
                );
                self.active_conv = 0;
                self.focus = FocusPane::Composer;
                self.atom_state = AtomState::Idle;
                self.set_atom_speech("Fresh chat! What shall we build?", 45);
            }
            ClickAction::SelectSidebarSection(s) => {
                self.sidebar_section = s;
                self.focus = FocusPane::Sidebar;
            }
            ClickAction::SelectConversation(idx) => {
                if idx < self.conversations.len() {
                    self.active_conv = idx;
                    self.focus = FocusPane::Chat;
                }
            }
            ClickAction::PinConversation(idx) => {
                if let Some(c) = self.conversations.get_mut(idx) {
                    c.pinned = !c.pinned;
                }
            }
            ClickAction::SelectProject(idx) => {
                if idx < self.projects.len() {
                    for (i, p) in self.projects.iter_mut().enumerate() {
                        p.active = i == idx;
                    }
                    self.active_project = idx;
                    let path = self.projects[idx].path.clone();
                    self.workspace_files = scan_workspace_files(&path, 120);
                    let (br, diffs, is_git) = inspect_git_review(&path);
                    self.git_branch = br;
                    self.changed_files = diffs;
                    self.is_git_repo = is_git;
                    self.set_toast(format!("Switched project: {}", self.projects[idx].name));
                }
            }
            ClickAction::OpenNewProjectModal => {
                self.open_new_project_modal();
            }
            ClickAction::ToggleAutomation(idx) => {
                if let Some(a) = self.automations.get_mut(idx) {
                    a.enabled = !a.enabled;
                    a.next_run = if a.enabled { "scheduled".into() } else { "paused".into() };
                }
            }
            ClickAction::RunAutomationNow(idx) => {
                let triggered = if let Some(a) = self.automations.get_mut(idx) {
                    a.last_run = "just now".into();
                    Some((a.name.clone(), a.prompt.clone()))
                } else {
                    None
                };
                if let Some((name, prompt)) = triggered {
                    self.set_toast(format!("Triggered automation: {}", name));
                    self.input = prompt;
                    self.cursor_pos = self.input.len();
                    self.submit_composer();
                }
            }
            ClickAction::OpenNewAutomationModal => {
                self.open_new_automation_modal();
            }
            ClickAction::ToggleSkill(idx) => {
                if let Some(s) = self.skills.get_mut(idx) {
                    s.enabled = !s.enabled;
                }
            }
            ClickAction::ToggleSettingsScope(is_proj) => {
                self.settings_project_scope = is_proj;
            }
            ClickAction::CycleToolPolicy => {
                self.global_settings.tool_policy = self.global_settings.tool_policy.next();
            }
            ClickAction::ToggleSandbox => {
                self.global_settings.terminal_sandbox = !self.global_settings.terminal_sandbox;
            }
            ClickAction::CycleNonWorkspaceAccess => {
                self.global_settings.non_workspace_access =
                    self.global_settings.non_workspace_access.next();
            }
            ClickAction::CycleInternetAccess => {
                self.global_settings.internet_access = self.global_settings.internet_access.next();
            }
            ClickAction::ToggleNotifications => {
                self.global_settings.notifications = !self.global_settings.notifications;
            }
            ClickAction::ToggleWideConv => {
                self.global_settings.wide_conversation = !self.global_settings.wide_conversation;
            }
            ClickAction::ToggleKeepAwake => {
                self.global_settings.keep_awake = !self.global_settings.keep_awake;
            }
            ClickAction::ToggleProjectOverride => {
                let p = self.active_project_mut();
                p.settings.override_enabled = !p.settings.override_enabled;
            }
            ClickAction::CycleProjectFileAccess => {
                let p = self.active_project_mut();
                p.settings.file_access = p.settings.file_access.next();
            }
            ClickAction::CycleProjectInternetAccess => {
                let p = self.active_project_mut();
                p.settings.internet_access = p.settings.internet_access.next();
            }
            ClickAction::ToggleProjectSandbox => {
                let p = self.active_project_mut();
                p.settings.sandbox_mode = !p.settings.sandbox_mode;
            }
            ClickAction::CycleProjectAutoExec => {
                let p = self.active_project_mut();
                p.settings.auto_exec = p.settings.auto_exec.next();
            }
            ClickAction::ToggleOverview => {
                self.show_overview = !self.show_overview;
            }
            ClickAction::ToggleToolExpand(msg_idx) => {
                if let Some(msg) = self.active_conv_mut().messages.get_mut(msg_idx)
                    && let MessageKind::ToolCall { expanded, .. } = &mut msg.kind
                {
                    *expanded = !*expanded;
                }
            }
            ClickAction::ApproveAction(msg_idx, approved) => {
                let mut cmd_to_run = None;
                let mut msg_id = None;
                if let Some(msg) = self.active_conv_mut().messages.get_mut(msg_idx)
                    && let MessageKind::Approval { command, state, .. } = &mut msg.kind
                    && *state == ApprovalState::Pending
                {
                    msg_id = Some(msg.id);
                    *state = if approved {
                        cmd_to_run = Some(command.clone());
                        ApprovalState::Approved
                    } else {
                        ApprovalState::Denied
                    };
                }
                if let Some(id) = msg_id
                    && let Some(reply_tx) = self.pending_approvals.remove(&id)
                {
                    let _ = reply_tx.send(approved);
                    if !approved {
                        self.atom_state = AtomState::Canceled;
                        self.set_atom_speech("Denied command execution.", 40);
                    }
                } else if let Some(cmd) = cmd_to_run {
                    self.spawn_shell_command(cmd);
                } else {
                    self.atom_state = AtomState::Canceled;
                    self.set_atom_speech("Denied command execution.", 40);
                }
            }
            ClickAction::ScrollChat(delta) => {
                let conv = self.active_conv_mut();
                if delta > 0 {
                    conv.scroll_from_bottom = conv.scroll_from_bottom.saturating_add(delta as usize);
                } else {
                    conv.scroll_from_bottom =
                        conv.scroll_from_bottom.saturating_sub((-delta) as usize);
                }
            }
            ClickAction::AtomClick {
                right,
                alt,
                shift,
                col,
                row,
            } => {
                if right {
                    self.modal = ModalKind::AtomContextMenu { x: col, y: row };
                } else if alt {
                    self.atom_align = self.atom_align.toggle();
                    self.set_toast("Moved Atom to the other side of the prompt bar");
                } else if shift {
                    self.skin = self.skin.next();
                    self.set_toast(format!("Switched Atom skin -> {}", self.skin.name()));
                    self.set_atom_speech(format!("{}!", self.skin.name()), 40);
                } else if self.active_model().is_exhausted() {
                    self.set_atom_speech("Zzz… switch models to wake me!", 45);
                } else {
                    self.atom_dance_ticks = 36;
                    self.set_atom_speech("Grooving! ♪┏(°.°)┛♪", 40);
                }
            }
            ClickAction::SendOrStop => {
                if self.agent_busy {
                    self.agent_busy = false;
                    self.pending_approvals.clear();
                    self.swarm_crew.clear();
                    self.atom_state = AtomState::Canceled;
                    self.set_atom_speech("Stopped turn.", 40);
                } else {
                    self.submit_composer();
                }
            }
            ClickAction::AttachDemoFile => {
                if let Some(first) = self.workspace_files.first() {
                    let tok = format!("@{}", first);
                    if !self.pending_attachments.contains(&tok) {
                        self.pending_attachments.push(tok);
                    }
                    self.set_toast("Attached workspace file to prompt");
                }
            }
            ClickAction::SelectPopupItem(i) => {
                self.apply_popup_selection(i);
            }
            ClickAction::ToggleComposerSlash => {
                self.focus = FocusPane::Composer;
                self.input = "/".into();
                self.cursor_pos = 1;
                self.update_composer_popup();
            }
            ClickAction::ToggleComposerMention => {
                self.focus = FocusPane::Composer;
                if !self.input.ends_with(' ') && !self.input.is_empty() {
                    self.input.push(' ');
                }
                self.input.push('@');
                self.cursor_pos = self.input.len();
                self.update_composer_popup();
            }
            ClickAction::SelectAuxTab(t) => {
                self.aux_tab = t;
                self.focus = FocusPane::AuxPane;
            }
            ClickAction::SelectArtifact(i) => {
                if i < self.artifacts.len() {
                    self.selected_artifact = i;
                }
            }
            ClickAction::SelectChangedFile(i) => {
                if i < self.changed_files.len() {
                    self.selected_file = i;
                }
            }
            ClickAction::KillSubagent(i) => {
                if let Some(s) = self.subagents.get_mut(i) {
                    s.status = "killed".into();
                }
            }
            ClickAction::KillTask(i) => {
                if let Some(t) = self.tasks.get_mut(i) {
                    t.status = "stopped".into();
                }
            }
            ClickAction::SelectTerminal(i) => {
                if i < self.terminals.len() {
                    self.active_terminal = i;
                }
            }
            ClickAction::FocusTerminalInput => {
                self.aux_tab = AuxTab::Terminals;
                self.focus = FocusPane::AuxPane;
            }
            ClickAction::MoveKanbanCard(i) => {
                if let Some(card) = self.kanban.get_mut(i) {
                    card.column = match card.column {
                        "Queued" => "In Progress",
                        "In Progress" => "Done",
                        _ => "Queued",
                    };
                }
            }
            ClickAction::CloseModal => {
                self.modal = ModalKind::None;
            }
            ClickAction::EquipSkin(skin) => {
                self.skin = skin;
                self.modal = ModalKind::None;
                self.atom_dance_ticks = 28;
                self.set_toast(format!("Equipped Atom skin: {}", skin.name()));
                self.set_atom_speech(format!("Equipped {}!", skin.name()), 45);
            }
            ClickAction::SelectModel(i) => {
                if i < self.models.len() {
                    let was_sleep = self.active_model().is_exhausted();
                    self.active_model = i;
                    self.modal = ModalKind::None;
                    if self.models[i].is_exhausted() {
                        self.atom_state = AtomState::Sleeping;
                        self.set_atom_speech("Quota 0% · Zzz…", 60);
                    } else if was_sleep {
                        self.atom_state = AtomState::Waking;
                        self.set_atom_speech("Wide awake! Ready!", 45);
                    } else {
                        self.set_toast(format!("Model: {}", self.models[i].display_name));
                    }
                }
            }
            ClickAction::RefreshModels => {
                self.trigger_model_sync();
            }
            ClickAction::SelectTheme(i) => {
                self.equip_theme_idx(i);
                self.modal = ModalKind::None;
            }
            ClickAction::InstallThemeFromInput => {
                let p = self.theme_input.trim().to_string();
                if p.is_empty() {
                    self.theme_input_focused = true;
                    self.set_toast("Enter path to .conf theme file");
                } else if self.install_theme_from_path(&p) {
                    self.theme_input.clear();
                    self.theme_input_focused = false;
                }
            }
            ClickAction::CreateThemeTemplate => {
                let name = if self.theme_input.trim().is_empty() {
                    "custom-mono"
                } else {
                    self.theme_input.trim()
                }
                .to_string();
                if self.create_custom_theme_template(&name) {
                    self.theme_input.clear();
                    self.theme_input_focused = false;
                }
            }
            ClickAction::ExecutePaletteItem(i) => {
                let list = self.filtered_palette();
                if let Some((_, cmd)) = list.get(i) {
                    let kind = cmd.kind;
                    self.modal = ModalKind::None;
                    self.run_palette_action(kind);
                }
            }
            ClickAction::AtomCtxDance => {
                self.modal = ModalKind::None;
                self.atom_dance_ticks = 36;
                self.set_atom_speech("Dancing! ♪", 40);
            }
            ClickAction::AtomCtxOpenLab => {
                self.modal = ModalKind::AtomLab;
            }
            ClickAction::AtomCtxFlipSide => {
                self.modal = ModalKind::None;
                self.atom_align = self.atom_align.toggle();
            }
            ClickAction::AtomCtxCycleSkin => {
                self.modal = ModalKind::None;
                self.skin = self.skin.next();
                self.set_toast(format!("Skin: {}", self.skin.name()));
            }
            ClickAction::AtomCtxToggleSleep => {
                self.modal = ModalKind::None;
                if self.active_model().is_exhausted() {
                    self.active_model = 0;
                    self.atom_state = AtomState::Idle;
                    self.set_atom_speech("Woke up!", 40);
                } else if let Some(idx) = self.models.iter().position(|m| m.is_exhausted()) {
                    self.active_model = idx;
                    self.atom_state = AtomState::Sleeping;
                    self.set_atom_speech("Zzz…", 60);
                }
            }
            ClickAction::SelectModalField(f) => {
                self.modal_focus_field = f;
            }
            ClickAction::SubmitModal => {
                match self.modal {
                    ModalKind::NewProject => {
                        let path = PathBuf::from(self.modal_field_a.trim());
                        if path.is_dir() {
                            let name = path
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| "project".into());
                            let files = scan_workspace_files(&path, 120);
                            let (branch, _, _) = inspect_git_review(&path);
                            self.projects.push(ProjectItem {
                                id: format!("proj-{}", self.projects.len() + 1),
                                name,
                                path,
                                branch,
                                file_count: files.len(),
                                active: false,
                                settings: ProjectSettings::default(),
                            });
                            let idx = self.projects.len() - 1;
                            self.dispatch_action(ClickAction::SelectProject(idx));
                            self.modal = ModalKind::None;
                        } else {
                            self.set_toast("Directory does not exist!");
                        }
                    }
                    ModalKind::NewAutomation => {
                        let name = if self.modal_field_a.trim().is_empty() {
                            "Custom Cron Task".into()
                        } else {
                            self.modal_field_a.trim().to_string()
                        };
                        let sched = if self.modal_field_b.trim().is_empty() {
                            "0 * * * *".into()
                        } else {
                            self.modal_field_b.trim().to_string()
                        };
                        self.automations.push(ScheduledTaskItem {
                            id: format!("auto-{}", self.automations.len() + 1),
                            name: name.clone(),
                            schedule: sched,
                            tz: "Europe/Moscow".into(),
                            prompt: name,
                            enabled: true,
                            last_run: "never".into(),
                            next_run: "scheduled".into(),
                            is_oneshot: false,
                        });
                        self.modal = ModalKind::None;
                        self.set_toast("Created scheduled task");
                    }
                    _ => {
                        self.modal = ModalKind::None;
                    }
                }
            }
        }
        self.save_ui_state();
    }

    fn run_palette_action(&mut self, kind: PaletteActionKind) {
        match kind {
            PaletteActionKind::NewConversation => self.dispatch_action(ClickAction::NewConversation),
            PaletteActionKind::ToggleSidebar => self.dispatch_action(ClickAction::ToggleSidebar),
            PaletteActionKind::ToggleAux => self.dispatch_action(ClickAction::ToggleAux),
            PaletteActionKind::ToggleSplit => self.dispatch_action(ClickAction::ToggleSplit),
            PaletteActionKind::OpenAtomLab => self.dispatch_action(ClickAction::OpenAtomLab),
            PaletteActionKind::OpenModelPicker => self.dispatch_action(ClickAction::OpenModelPicker),
            PaletteActionKind::OpenThemePicker => self.dispatch_action(ClickAction::OpenThemePicker),
            PaletteActionKind::OpenProviderConfig => self.dispatch_action(ClickAction::OpenProviderConfig),
            PaletteActionKind::CycleMode => self.dispatch_action(ClickAction::CycleMode),
            PaletteActionKind::FlipAtomSide => self.atom_align = self.atom_align.toggle(),
            PaletteActionKind::CycleAtomSkin => {
                self.skin = self.skin.next();
                self.set_toast(format!("Atom skin: {}", self.skin.name()));
            }
            PaletteActionKind::DanceAtom => {
                self.atom_dance_ticks = 36;
                self.set_atom_speech("Dancing! ♪", 40);
            }
            PaletteActionKind::TriggerQuotaSleep => {
                self.dispatch_action(ClickAction::AtomCtxToggleSleep);
            }
            PaletteActionKind::SwitchAux(tab) => {
                self.show_aux = true;
                self.aux_tab = tab;
            }
            PaletteActionKind::SwitchSidebar(sec) => {
                self.show_sidebar = true;
                self.sidebar_section = sec;
            }
            PaletteActionKind::OpenHelp => self.modal = ModalKind::Help,
            PaletteActionKind::ToggleLive => self.toggle_live_backend(),
            PaletteActionKind::Quit => self.should_quit = true,
        }
        self.save_ui_state();
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);

        // Global shortcuts (with VT escape equivalents & Russian layout aliases)
        if ctrl {
            match key.code {
                KeyCode::Char('q' | 'й' | 'c' | 'с') => {
                    self.should_quit = true;
                    return;
                }
                KeyCode::Char('k' | 'л') => {
                    if self.modal == ModalKind::CommandPalette {
                        self.modal = ModalKind::None;
                    } else {
                        self.dispatch_action(ClickAction::OpenCommandPalette);
                    }
                    return;
                }
                KeyCode::Char('l' | 'д') => {
                    if self.modal == ModalKind::AtomLab {
                        self.modal = ModalKind::None;
                    } else {
                        self.dispatch_action(ClickAction::OpenAtomLab);
                    }
                    return;
                }
                KeyCode::Char('b' | 'и') => {
                    self.dispatch_action(ClickAction::ToggleSidebar);
                    return;
                }
                KeyCode::Char('\\' | ']' | 'ъ' | 'e' | 'у' | '4' | '\x1c') => {
                    self.dispatch_action(ClickAction::ToggleAux);
                    return;
                }
                KeyCode::Char('n' | 'т') => {
                    self.dispatch_action(ClickAction::NewConversation);
                    return;
                }
                KeyCode::Char('m' | 'ь') => {
                    self.dispatch_action(ClickAction::OpenModelPicker);
                    return;
                }
                KeyCode::Char('t' | 'е') => {
                    if self.modal == ModalKind::ThemePicker {
                        self.modal = ModalKind::None;
                    } else {
                        self.dispatch_action(ClickAction::OpenThemePicker);
                    }
                    return;
                }
                KeyCode::Char('p' | 'з') => {
                    if self.modal == ModalKind::ProviderConfig {
                        self.modal = ModalKind::None;
                    } else {
                        self.dispatch_action(ClickAction::OpenProviderConfig);
                    }
                    return;
                }
                KeyCode::Char('o' | 'щ') => {
                    self.dispatch_action(ClickAction::CycleMode);
                    return;
                }
                _ => {}
            }
        }

        if alt {
            match key.code {
                KeyCode::Char('a' | 'ф') => {
                    self.atom_align = self.atom_align.toggle();
                    self.save_ui_state();
                    return;
                }
                KeyCode::Char('s' | 'ы') => {
                    self.skin = self.skin.next();
                    self.set_toast(format!("Skin: {}", self.skin.name()));
                    self.save_ui_state();
                    return;
                }
                KeyCode::Char('1') => {
                    self.show_aux = true;
                    self.aux_tab = AuxTab::Subagents;
                    self.save_ui_state();
                    return;
                }
                KeyCode::Char('2') => {
                    self.show_aux = true;
                    self.aux_tab = AuxTab::Tasks;
                    self.save_ui_state();
                    return;
                }
                KeyCode::Char('3') => {
                    self.show_aux = true;
                    self.aux_tab = AuxTab::Artifacts;
                    self.save_ui_state();
                    return;
                }
                KeyCode::Char('4') => {
                    self.show_aux = true;
                    self.aux_tab = AuxTab::Review;
                    self.save_ui_state();
                    return;
                }
                KeyCode::Char('5') => {
                    self.show_aux = true;
                    self.aux_tab = AuxTab::Terminals;
                    self.save_ui_state();
                    return;
                }
                KeyCode::Char('6') => {
                    self.show_aux = true;
                    self.aux_tab = AuxTab::Swarm;
                    self.save_ui_state();
                    return;
                }
                _ => {}
            }
        }

        match key.code {
            KeyCode::F(1) => {
                self.modal = if self.modal == ModalKind::Help {
                    ModalKind::None
                } else {
                    ModalKind::Help
                };
                return;
            }
            KeyCode::F(2) => {
                self.dispatch_action(ClickAction::ToggleSidebar);
                return;
            }
            KeyCode::F(3) => {
                self.dispatch_action(ClickAction::ToggleAux);
                return;
            }
            KeyCode::F(4) => {
                self.dispatch_action(ClickAction::ToggleSplit);
                return;
            }
            _ => {}
        }

        // Modal key routing
        if self.modal != ModalKind::None {
            self.handle_modal_key(key);
            return;
        }

        // Tab cycles focus across visible panes
        if key.code == KeyCode::Tab && self.popup == ComposerPopup::None {
            self.focus = match self.focus {
                FocusPane::Sidebar => FocusPane::Chat,
                FocusPane::Chat => FocusPane::Composer,
                FocusPane::Composer => {
                    if self.show_aux {
                        FocusPane::AuxPane
                    } else if self.show_sidebar {
                        FocusPane::Sidebar
                    } else {
                        FocusPane::Chat
                    }
                }
                FocusPane::AuxPane => {
                    if self.show_sidebar {
                        FocusPane::Sidebar
                    } else {
                        FocusPane::Chat
                    }
                }
            };
            return;
        }

        match self.focus {
            FocusPane::Composer => self.handle_composer_key(key),
            FocusPane::AuxPane if self.aux_tab == AuxTab::Terminals => {
                self.handle_terminal_key(key);
            }
            FocusPane::Chat => match key.code {
                KeyCode::Up | KeyCode::Char('k') => self.dispatch_action(ClickAction::ScrollChat(2)),
                KeyCode::Down | KeyCode::Char('j') => {
                    self.dispatch_action(ClickAction::ScrollChat(-2))
                }
                KeyCode::PageUp => self.dispatch_action(ClickAction::ScrollChat(8)),
                KeyCode::PageDown => self.dispatch_action(ClickAction::ScrollChat(-8)),
                KeyCode::Char('i') => self.focus = FocusPane::Composer,
                _ => {}
            },
            FocusPane::Sidebar => match key.code {
                KeyCode::Left => {
                    let i = SidebarSection::ALL
                        .iter()
                        .position(|&s| s == self.sidebar_section)
                        .unwrap_or(0);
                    self.sidebar_section = SidebarSection::ALL
                        [(i + SidebarSection::ALL.len() - 1) % SidebarSection::ALL.len()];
                }
                KeyCode::Right => {
                    let i = SidebarSection::ALL
                        .iter()
                        .position(|&s| s == self.sidebar_section)
                        .unwrap_or(0);
                    self.sidebar_section = SidebarSection::ALL[(i + 1) % SidebarSection::ALL.len()];
                }
                KeyCode::Up => {
                    if self.sidebar_section == SidebarSection::Conversations && self.active_conv > 0
                    {
                        self.active_conv -= 1;
                    }
                }
                KeyCode::Down => {
                    if self.sidebar_section == SidebarSection::Conversations
                        && self.active_conv + 1 < self.conversations.len()
                    {
                        self.active_conv += 1;
                    }
                }
                _ => {}
            },
            FocusPane::AuxPane => match key.code {
                KeyCode::Left => {
                    let i = AuxTab::ALL
                        .iter()
                        .position(|&t| t == self.aux_tab)
                        .unwrap_or(0);
                    self.aux_tab = AuxTab::ALL[(i + AuxTab::ALL.len() - 1) % AuxTab::ALL.len()];
                }
                KeyCode::Right => {
                    let i = AuxTab::ALL
                        .iter()
                        .position(|&t| t == self.aux_tab)
                        .unwrap_or(0);
                    self.aux_tab = AuxTab::ALL[(i + 1) % AuxTab::ALL.len()];
                }
                _ => {}
            },
        }
    }

    fn handle_modal_key(&mut self, key: KeyEvent) {
        if key.code == KeyCode::Esc {
            self.modal = ModalKind::None;
            return;
        }
        match self.modal {
            ModalKind::AtomLab => {
                let skins = self.filtered_atom_skins();
                match key.code {
                    KeyCode::Left | KeyCode::Up => {
                        if !skins.is_empty() {
                            self.atom_lab_selected =
                                (self.atom_lab_selected + skins.len() - 1) % skins.len();
                        }
                    }
                    KeyCode::Right | KeyCode::Down => {
                        if !skins.is_empty() {
                            self.atom_lab_selected = (self.atom_lab_selected + 1) % skins.len();
                        }
                    }
                    KeyCode::Enter => {
                        if let Some(&sk) = skins.get(self.atom_lab_selected) {
                            self.dispatch_action(ClickAction::EquipSkin(sk));
                        }
                    }
                    KeyCode::Backspace => {
                        self.atom_lab_filter.pop();
                        self.atom_lab_selected = 0;
                    }
                    KeyCode::Char(c) => {
                        self.atom_lab_filter.push(c);
                        self.atom_lab_selected = 0;
                    }
                    _ => {}
                }
            }
            ModalKind::CommandPalette => {
                let items = self.filtered_palette();
                match key.code {
                    KeyCode::Up => {
                        if !items.is_empty() {
                            self.palette_selected =
                                (self.palette_selected + items.len() - 1) % items.len();
                        }
                    }
                    KeyCode::Down => {
                        if !items.is_empty() {
                            self.palette_selected = (self.palette_selected + 1) % items.len();
                        }
                    }
                    KeyCode::Enter => {
                        self.dispatch_action(ClickAction::ExecutePaletteItem(self.palette_selected));
                    }
                    KeyCode::Backspace => {
                        self.palette_query.pop();
                        self.palette_selected = 0;
                    }
                    KeyCode::Char(c) => {
                        self.palette_query.push(c);
                        self.palette_selected = 0;
                    }
                    _ => {}
                }
            }
            ModalKind::ModelPicker => match key.code {
                KeyCode::Up => {
                    if self.active_model > 0 {
                        self.active_model -= 1;
                    }
                }
                KeyCode::Down => {
                    if self.active_model + 1 < self.models.len() {
                        self.active_model += 1;
                    }
                }
                KeyCode::Enter => {
                    self.dispatch_action(ClickAction::SelectModel(self.active_model));
                }
                KeyCode::Char('r') => {
                    self.dispatch_action(ClickAction::RefreshModels);
                }
                _ => {}
            },
            ModalKind::ThemePicker => {
                if self.theme_input_focused {
                    match key.code {
                        KeyCode::Tab => self.theme_input_focused = false,
                        KeyCode::Enter => self.dispatch_action(ClickAction::InstallThemeFromInput),
                        KeyCode::Backspace => {
                            self.theme_input.pop();
                        }
                        KeyCode::Char(c) => {
                            self.theme_input.push(c);
                        }
                        _ => {}
                    }
                } else {
                    match key.code {
                        KeyCode::Tab => self.theme_input_focused = true,
                        KeyCode::Up => {
                            if self.active_theme_idx > 0 {
                                self.active_theme_idx -= 1;
                                self.theme = self.themes[self.active_theme_idx].theme;
                            }
                        }
                        KeyCode::Down => {
                            if self.active_theme_idx + 1 < self.themes.len() {
                                self.active_theme_idx += 1;
                                self.theme = self.themes[self.active_theme_idx].theme;
                            }
                        }
                        KeyCode::Enter => {
                            self.dispatch_action(ClickAction::SelectTheme(self.active_theme_idx));
                        }
                        KeyCode::Char('c') => {
                            self.dispatch_action(ClickAction::CreateThemeTemplate);
                        }
                        _ => {}
                    }
                }
            }
            ModalKind::NewProject | ModalKind::NewAutomation => match key.code {
                KeyCode::Tab => {
                    if self.modal == ModalKind::NewAutomation {
                        self.modal_focus_field = 1 - self.modal_focus_field;
                    }
                }
                KeyCode::Enter => self.dispatch_action(ClickAction::SubmitModal),
                KeyCode::Backspace => {
                    if self.modal_focus_field == 0 {
                        self.modal_field_a.pop();
                    } else {
                        self.modal_field_b.pop();
                    }
                }
                KeyCode::Char(c) => {
                    if self.modal_focus_field == 0 {
                        self.modal_field_a.push(c);
                    } else {
                        self.modal_field_b.push(c);
                    }
                }
                _ => {}
            },
            ModalKind::ProviderConfig => match key.code {
                KeyCode::Tab => {
                    self.provider_field = (self.provider_field + 1) % 3;
                }
                KeyCode::Left => {
                    let i = ProviderKind::ALL
                        .iter()
                        .position(|&k| k == self.provider.kind)
                        .unwrap_or(0);
                    let next = ProviderKind::ALL[(i + ProviderKind::ALL.len() - 1) % ProviderKind::ALL.len()];
                    self.dispatch_action(ClickAction::SelectProviderKind(next));
                }
                KeyCode::Right => {
                    let i = ProviderKind::ALL
                        .iter()
                        .position(|&k| k == self.provider.kind)
                        .unwrap_or(0);
                    let next = ProviderKind::ALL[(i + 1) % ProviderKind::ALL.len()];
                    self.dispatch_action(ClickAction::SelectProviderKind(next));
                }
                KeyCode::Enter => {
                    self.dispatch_action(ClickAction::SaveProviderConfig);
                }
                KeyCode::Backspace => {
                    match self.provider_field {
                        0 => { self.provider.base_url.pop(); }
                        1 => { self.provider.model.pop(); }
                        _ => { self.provider.api_key.pop(); }
                    }
                }
                KeyCode::Char(c) => {
                    match self.provider_field {
                        0 => self.provider.base_url.push(c),
                        1 => self.provider.model.push(c),
                        _ => self.provider.api_key.push(c),
                    }
                }
                _ => {}
            },
            _ => {
                if key.code == KeyCode::Enter {
                    self.modal = ModalKind::None;
                }
            }
        }
    }

    fn handle_composer_key(&mut self, key: KeyEvent) {
        if self.popup != ComposerPopup::None {
            let count = match self.popup {
                ComposerPopup::Slash => self.filtered_slash_commands().len(),
                ComposerPopup::Mention => self.filtered_mentions().len(),
                ComposerPopup::None => 0,
            };
            match key.code {
                KeyCode::Esc => {
                    self.popup = ComposerPopup::None;
                    return;
                }
                KeyCode::Up => {
                    if count > 0 {
                        self.popup_idx = (self.popup_idx + count - 1) % count;
                    }
                    return;
                }
                KeyCode::Down => {
                    if count > 0 {
                        self.popup_idx = (self.popup_idx + 1) % count;
                    }
                    return;
                }
                KeyCode::Tab | KeyCode::Enter if count > 0 => {
                    self.apply_popup_selection(self.popup_idx);
                    return;
                }
                _ => {}
            }
        }

        match key.code {
            KeyCode::Esc => {
                if self.agent_busy {
                    self.dispatch_action(ClickAction::SendOrStop);
                }
            }
            KeyCode::Enter => {
                if key.modifiers.contains(KeyModifiers::SHIFT)
                    || key.modifiers.contains(KeyModifiers::ALT)
                {
                    self.insert_char('\n');
                } else {
                    self.submit_composer();
                }
            }
            KeyCode::Backspace => {
                if self.cursor_pos > 0 {
                    let prev = self.input[..self.cursor_pos]
                        .char_indices()
                        .last()
                        .map(|(i, _)| i)
                        .unwrap_or(0);
                    self.input.remove(prev);
                    self.cursor_pos = prev;
                    self.update_composer_popup();
                }
            }
            KeyCode::Left => {
                if self.cursor_pos > 0 {
                    self.cursor_pos = self.input[..self.cursor_pos]
                        .char_indices()
                        .last()
                        .map(|(i, _)| i)
                        .unwrap_or(0);
                }
            }
            KeyCode::Right => {
                if self.cursor_pos < self.input.len() {
                    if let Some(ch) = self.input[self.cursor_pos..].chars().next() {
                        self.cursor_pos += ch.len_utf8();
                    }
                }
            }
            KeyCode::Home => self.cursor_pos = 0,
            KeyCode::End => self.cursor_pos = self.input.len(),
            KeyCode::Char(c) => {
                self.insert_char(c);
            }
            _ => {}
        }
    }

    fn insert_char(&mut self, c: char) {
        self.input.insert(self.cursor_pos, c);
        self.cursor_pos += c.len_utf8();
        self.update_composer_popup();
    }

    fn handle_terminal_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Enter => {
                let cmd = self.terminal_input.trim().to_string();
                if !cmd.is_empty() {
                    self.terminal_input.clear();
                    self.run_command_with_policy(cmd);
                }
            }
            KeyCode::Backspace => {
                self.terminal_input.pop();
            }
            KeyCode::Char(c) => {
                self.terminal_input.push(c);
            }
            _ => {}
        }
    }

    pub fn handle_mouse(&mut self, mouse: MouseEvent) {
        let col = mouse.column;
        let row = mouse.row;

        match mouse.kind {
            MouseEventKind::ScrollUp => {
                if contains(self.chat_rect, col, row) {
                    self.dispatch_action(ClickAction::ScrollChat(3));
                }
            }
            MouseEventKind::ScrollDown => {
                if contains(self.chat_rect, col, row) {
                    self.dispatch_action(ClickAction::ScrollChat(-3));
                }
            }
            MouseEventKind::Down(btn) => {
                let is_right = btn == MouseButton::Right;
                let alt = mouse.modifiers.contains(KeyModifiers::ALT);
                let shift = mouse.modifiers.contains(KeyModifiers::SHIFT);

                // Search hit regions top-most (later drawn = higher z-order, modals drawn last)
                for region in self.hit_regions.iter().rev() {
                    if contains(region.rect, col, row) {
                        let mut act = region.action.clone();
                        if let ClickAction::AtomClick {
                            right: ref mut r,
                            alt: ref mut a,
                            shift: ref mut s,
                            col: ref mut c,
                            row: ref mut rw,
                        } = act
                        {
                            *r = is_right;
                            *a = alt;
                            *s = shift;
                            *c = col;
                            *rw = row;
                        }
                        self.dispatch_action(act);
                        return;
                    }
                }

                // Clicked outside modal closes modal
                if self.modal != ModalKind::None {
                    self.modal = ModalKind::None;
                    return;
                }

                // Fallback pane focus
                if contains(self.sidebar_rect, col, row) {
                    self.focus = FocusPane::Sidebar;
                } else if contains(self.chat_rect, col, row) {
                    self.focus = FocusPane::Chat;
                } else if contains(self.aux_rect, col, row) {
                    self.focus = FocusPane::AuxPane;
                }
            }
            _ => {}
        }
    }
}

pub fn contains(r: Rect, x: u16, y: u16) -> bool {
    x >= r.x && x < r.x.saturating_add(r.width) && y >= r.y && y < r.y.saturating_add(r.height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn test_app() -> App {
        App::new(PathBuf::from("."), Some(AtomSkinId::V2), None, false, None, None)
    }

    #[test]
    fn panel_state_persists_across_sessions() {
        let tmp = std::env::temp_dir().join("graviton_test_state.conf");
        let _ = std::fs::remove_file(&tmp);

        {
            let mut app = App::new(PathBuf::from("."), None, None, false, Some(tmp.clone()), None);
            app.dispatch_action(ClickAction::ToggleSidebar);
            app.dispatch_action(ClickAction::ToggleAux);
            app.dispatch_action(ClickAction::ToggleSplit);
            app.dispatch_action(ClickAction::SelectAuxTab(AuxTab::Review));
            app.dispatch_action(ClickAction::SelectSidebarSection(SidebarSection::Skills));
            app.dispatch_action(ClickAction::EquipSkin(AtomSkinId::NeonCat));
            app.dispatch_action(ClickAction::SelectTheme(1));
            app.save_ui_state();
        }

        let restored = App::new(PathBuf::from("."), None, None, false, Some(tmp.clone()), None);
        assert!(!restored.show_sidebar);
        assert!(!restored.show_aux);
        assert!(restored.split_chat);
        assert_eq!(restored.aux_tab, AuxTab::Review);
        assert_eq!(restored.sidebar_section, SidebarSection::Skills);
        assert_eq!(restored.skin, AtomSkinId::NeonCat);
        assert_eq!(restored.active_theme_entry().id, "atom-slate");

        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn custom_theme_install_and_monochrome_work() {
        let base = std::env::temp_dir().join("graviton_test_themes_dir");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();

        let src_file = base.join("source_nord.conf");
        std::fs::write(
            &src_file,
            "name=Nord Mono\nbg_deep=#0a0c10\nborder_focus=#d8dee9\n",
        )
        .unwrap();

        let themes_dir = base.join("installed");
        let mut app = App::new(
            PathBuf::from("."),
            None,
            None,
            false,
            None,
            Some(themes_dir.clone()),
        );
        assert_eq!(app.active_theme_entry().id, "monochrome");

        assert!(app.install_theme_from_path(&src_file.display().to_string()));
        assert_eq!(app.active_theme_entry().name, "Nord Mono");
        assert!(themes_dir.join("source_nord.conf").is_file());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn atom_sprites_render_for_all_skins_and_states() {
        for skin in AtomSkinId::ALL {
            for state in [
                AtomState::Idle,
                AtomState::Thinking,
                AtomState::Typing,
                AtomState::Sleeping,
                AtomState::Angry,
                AtomState::Happy,
                AtomState::Sad,
                AtomState::Dance,
                AtomState::Error,
                AtomState::Approval,
            ] {
                let lines = crate::atom::sprite_lines(skin, state, 12, None, None);
                assert!(!lines.is_empty());
            }
        }
    }

    #[test]
    fn shortcuts_toggle_panels_and_modals() {
        let mut app = test_app();
        assert!(app.show_sidebar);
        assert!(app.show_aux);

        app.handle_key(KeyEvent::new(KeyCode::Char('b'), KeyModifiers::CONTROL));
        assert!(!app.show_sidebar);

        app.handle_key(KeyEvent::new(KeyCode::Char('\\'), KeyModifiers::CONTROL));
        assert!(!app.show_aux);

        app.handle_key(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::CONTROL));
        assert!(app.show_aux);

        app.handle_key(KeyEvent::new(KeyCode::Char('4'), KeyModifiers::CONTROL));
        assert!(!app.show_aux);

        app.handle_key(KeyEvent::new(KeyCode::F(3), KeyModifiers::NONE));
        assert!(app.show_aux);

        app.handle_key(KeyEvent::new(KeyCode::Char('l'), KeyModifiers::CONTROL));
        assert_eq!(app.modal, ModalKind::AtomLab);

        app.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(app.modal, ModalKind::None);

        app.handle_key(KeyEvent::new(KeyCode::Char('3'), KeyModifiers::ALT));
        assert!(app.show_aux);
        assert_eq!(app.aux_tab, AuxTab::Artifacts);
    }

    #[test]
    fn headless_render_and_mouse_click_regions_work() {
        let mut app = test_app();
        let backend = TestBackend::new(140, 42);
        let mut terminal = Terminal::new(backend).unwrap();

        // Render main UI and verify hit regions were registered
        terminal.draw(|f| ui::render(f, &mut app)).unwrap();
        assert!(!app.hit_regions.is_empty());

        // Find Atom hit region and left-click it -> triggers dance!
        let atom_region = app
            .hit_regions
            .iter()
            .find(|h| matches!(h.action, ClickAction::AtomClick { .. }))
            .expect("Atom sprite should be clickable")
            .clone();

        app.handle_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: atom_region.rect.x + 1,
            row: atom_region.rect.y + 1,
            modifiers: KeyModifiers::NONE,
        });
        assert!(app.atom_dance_ticks > 0);
        assert_eq!(app.current_atom_visual_state(), AtomState::Dance);

        // Alt+Click Atom -> flips Left/Right alignment
        let before_align = app.atom_align;
        app.handle_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: atom_region.rect.x + 1,
            row: atom_region.rect.y + 1,
            modifiers: KeyModifiers::ALT,
        });
        assert_ne!(app.atom_align, before_align);

        // Render every Sidebar section, Aux tab, and Modal cleanly
        for sec in SidebarSection::ALL {
            app.sidebar_section = sec;
            terminal.draw(|f| ui::render(f, &mut app)).unwrap();
        }
        for tab in AuxTab::ALL {
            app.aux_tab = tab;
            terminal.draw(|f| ui::render(f, &mut app)).unwrap();
        }
        for modal in [
            ModalKind::AtomLab,
            ModalKind::CommandPalette,
            ModalKind::ModelPicker,
            ModalKind::ThemePicker,
            ModalKind::ProviderConfig,
            ModalKind::Help,
            ModalKind::NewProject,
            ModalKind::NewAutomation,
            ModalKind::AtomContextMenu { x: 40, y: 20 },
        ] {
            app.modal = modal;
            terminal.draw(|f| ui::render(f, &mut app)).unwrap();
        }
    }

    #[test]
    fn slash_commands_swarm_and_sleep_work() {
        let mut app = test_app();
        app.input = "/sleep".into();
        app.cursor_pos = app.input.len();
        app.submit_composer();
        assert_eq!(app.current_atom_visual_state(), AtomState::Sleeping);

        app.dispatch_action(ClickAction::SelectModel(0));
        assert_ne!(app.current_atom_visual_state(), AtomState::Sleeping);

        app.input = "/swarm audit crate".into();
        app.cursor_pos = app.input.len();
        app.submit_composer();
        assert_eq!(app.active_conv().mode, AgentMode::Swarm);
        assert!(app.agent_busy);
    }

    #[test]
    fn provider_config_persists_cleanly() {
        let tmp = std::env::temp_dir().join("graviton_test_provider.conf");
        let _ = std::fs::remove_file(&tmp);

        let cfg = ProviderConfig {
            kind: ProviderKind::LlamaServer,
            base_url: "http://127.0.0.1:8080/v1".into(),
            model: "qwen4-35b".into(),
            api_key: "secret-key".into(),
        };
        save_provider_config(&tmp, &cfg);
        let loaded = load_provider_config(&tmp);
        assert_eq!(loaded.kind, ProviderKind::LlamaServer);
        assert_eq!(loaded.base_url, "http://127.0.0.1:8080/v1");
        assert_eq!(loaded.model, "qwen4-35b");
        assert_eq!(loaded.api_key, "secret-key");

        let _ = std::fs::remove_file(&tmp);
    }
}
