use crate::atom::{AtomState, TintMode};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusPane {
    Sidebar,
    Chat,
    Composer,
    AuxPane,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarSection {
    Conversations,
    Projects,
    Automations,
    Skills,
    Settings,
}

impl SidebarSection {
    pub const ALL: [SidebarSection; 5] = [
        SidebarSection::Conversations,
        SidebarSection::Projects,
        SidebarSection::Automations,
        SidebarSection::Skills,
        SidebarSection::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Conversations => "Chats",
            Self::Projects => "Projects",
            Self::Automations => "Cron",
            Self::Skills => "Skills",
            Self::Settings => "Config",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Conversations => "Conversations",
            Self::Projects => "Projects & Workspaces",
            Self::Automations => "Scheduled Tasks / Automations",
            Self::Skills => "Skills, Plugins & MCP",
            Self::Settings => "Agent Settings & Permissions",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuxTab {
    Subagents,
    Tasks,
    Artifacts,
    Review,
    Terminals,
    Swarm,
}

impl AuxTab {
    pub const ALL: [AuxTab; 6] = [
        AuxTab::Subagents,
        AuxTab::Tasks,
        AuxTab::Artifacts,
        AuxTab::Review,
        AuxTab::Terminals,
        AuxTab::Swarm,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Subagents => "Agents",
            Self::Tasks => "Tasks",
            Self::Artifacts => "Artifacts",
            Self::Review => "Review",
            Self::Terminals => "Term",
            Self::Swarm => "Swarm",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentMode {
    Planning,
    Fast,
    Ask,
    Swarm,
}

impl AgentMode {
    pub const ALL: [AgentMode; 4] = [
        AgentMode::Planning,
        AgentMode::Fast,
        AgentMode::Ask,
        AgentMode::Swarm,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Planning => "Planning",
            Self::Fast => "Fast",
            Self::Ask => "Ask",
            Self::Swarm => "Swarm",
        }
    }

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|&m| m == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

#[derive(Debug, Clone)]
pub struct ModelSpec {
    pub id: String,
    pub display_name: String,
    pub short_name: String,
    pub quota_pct: Option<u8>,
    pub quota_detail: String,
    pub tier: String,
    pub variant: TintMode,
}

impl ModelSpec {
    pub fn is_exhausted(&self) -> bool {
        self.quota_pct == Some(0)
    }

    pub fn quota_badge(&self) -> String {
        match self.quota_pct {
            Some(p) => format!("{}%", p),
            None => self.quota_detail.clone(),
        }
    }

    pub fn defaults() -> Vec<Self> {
        vec![
            Self {
                id: "gemini-4-hydrogen-high".into(),
                display_name: "Gemini 4 Hydrogen (High)".into(),
                short_name: "Hydrogen 4".into(),
                quota_pct: None,
                quota_detail: "—".into(),
                tier: "Default fallback · press Ctrl+M -> Sync".into(),
                variant: TintMode::Hydrogen,
            },
            Self {
                id: "gemini-4-neon".into(),
                display_name: "Gemini 4 Neon".into(),
                short_name: "Neon 4".into(),
                quota_pct: None,
                quota_detail: "—".into(),
                tier: "Default fallback · press Ctrl+M -> Sync".into(),
                variant: TintMode::Neon,
            },
            Self {
                id: "gemini-4-carbon".into(),
                display_name: "Gemini 4 Carbon".into(),
                short_name: "Carbon 4".into(),
                quota_pct: None,
                quota_detail: "—".into(),
                tier: "Default fallback · press Ctrl+M -> Sync".into(),
                variant: TintMode::Carbon,
            },
            Self {
                id: "quota-exhausted-demo".into(),
                display_name: "Quota Sleep Test (0% Demo)".into(),
                short_name: "Sleep 0%".into(),
                quota_pct: Some(0),
                quota_detail: "0%".into(),
                tier: "Quota Sleep Demo (Atom Zzz)".into(),
                variant: TintMode::Sleep,
            },
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolExecutionPolicy {
    AlwaysProceed,
    RequestReview,
    Strict,
    ProceedInSandbox,
}

impl ToolExecutionPolicy {
    pub fn label(self) -> &'static str {
        match self {
            Self::AlwaysProceed => "always-proceed",
            Self::RequestReview => "request-review",
            Self::Strict => "strict",
            Self::ProceedInSandbox => "proceed-in-sandbox",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::AlwaysProceed => Self::RequestReview,
            Self::RequestReview => Self::Strict,
            Self::Strict => Self::ProceedInSandbox,
            Self::ProceedInSandbox => Self::AlwaysProceed,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessPolicy {
    Allow,
    Ask,
    Deny,
}

impl AccessPolicy {
    pub fn label(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Ask => "ask",
            Self::Deny => "deny",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Allow => Self::Ask,
            Self::Ask => Self::Deny,
            Self::Deny => Self::Allow,
        }
    }
}

#[derive(Debug, Clone)]
pub struct GlobalSettings {
    pub tool_policy: ToolExecutionPolicy,
    pub terminal_sandbox: bool,
    pub non_workspace_access: AccessPolicy,
    pub internet_access: AccessPolicy,
    pub notifications: bool,
    pub wide_conversation: bool,
    pub keep_awake: bool,
    pub run_in_background: bool,
    pub auto_update_check: bool,
    pub live_agy_backend: bool,
    pub command_allowlist: Vec<String>,
    pub command_denylist: Vec<String>,
    pub browser_allowlist: Vec<String>,
}

impl Default for GlobalSettings {
    fn default() -> Self {
        Self {
            tool_policy: ToolExecutionPolicy::RequestReview,
            terminal_sandbox: true,
            non_workspace_access: AccessPolicy::Ask,
            internet_access: AccessPolicy::Ask,
            notifications: true,
            wide_conversation: true,
            keep_awake: true,
            run_in_background: true,
            auto_update_check: true,
            live_agy_backend: false,
            command_allowlist: vec![
                "git status".into(),
                "git diff".into(),
                "cargo test".into(),
                "cargo check".into(),
            ],
            command_denylist: vec!["rm -rf /".into(), "sudo".into()],
            browser_allowlist: vec![
                "antigravity.google".into(),
                "docs.rs".into(),
                "github.com".into(),
            ],
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProjectSettings {
    pub override_enabled: bool,
    pub file_access: AccessPolicy,
    pub internet_access: AccessPolicy,
    pub sandbox_mode: bool,
    pub auto_exec: ToolExecutionPolicy,
    pub grants: Vec<String>,
}

impl Default for ProjectSettings {
    fn default() -> Self {
        Self {
            override_enabled: false,
            file_access: AccessPolicy::Ask,
            internet_access: AccessPolicy::Deny,
            sandbox_mode: true,
            auto_exec: ToolExecutionPolicy::ProceedInSandbox,
            grants: vec!["./src/** (rw)".into(), "./Cargo.toml (rw)".into()],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepStatus {
    Pending,
    InProgress,
    Done,
    Failed,
}

#[derive(Debug, Clone)]
pub struct OverviewStep {
    pub title: String,
    pub status: StepStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalState {
    Pending,
    Approved,
    Denied,
}

#[derive(Debug, Clone)]
pub enum MessageKind {
    User,
    Assistant,
    System,
    ToolCall {
        tool_name: String,
        target: String,
        status: String,
        expanded: bool,
        output: String,
    },
    Approval {
        command: String,
        reason: String,
        state: ApprovalState,
    },
}

#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub id: usize,
    pub kind: MessageKind,
    pub timestamp: String,
    pub text: String,
    pub attachments: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub project_name: String,
    pub status_badge: AtomState,
    pub pinned: bool,
    pub mode: AgentMode,
    pub steps: Vec<OverviewStep>,
    pub messages: Vec<ChatMessage>,
    pub scroll_from_bottom: usize,
}

#[derive(Debug, Clone)]
pub struct ProjectItem {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub branch: String,
    pub file_count: usize,
    pub active: bool,
    pub settings: ProjectSettings,
}

#[derive(Debug, Clone)]
pub struct ScheduledTaskItem {
    pub id: String,
    pub name: String,
    pub schedule: String,
    pub tz: String,
    pub prompt: String,
    pub enabled: bool,
    pub last_run: String,
    pub next_run: String,
    pub is_oneshot: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillKind {
    Skill,
    Plugin,
    Rule,
    Hook,
    Mcp,
}

impl SkillKind {
    pub fn tag(self) -> &'static str {
        match self {
            Self::Skill => "SKILL",
            Self::Plugin => "PLUGIN",
            Self::Rule => "RULE",
            Self::Hook => "HOOK",
            Self::Mcp => "MCP",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SkillItem {
    pub name: String,
    pub kind: SkillKind,
    pub source: String,
    pub description: String,
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub struct SubagentItem {
    pub id: String,
    pub role: String,
    pub type_name: String,
    pub model: String,
    pub variant: TintMode,
    pub status: String,
    pub summary: String,
}

#[derive(Debug, Clone)]
pub struct BackgroundTaskItem {
    pub id: String,
    pub name: String,
    pub status: String,
    pub elapsed: String,
    pub logs: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ArtifactItem {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub path: String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct ChangedFileItem {
    pub path: String,
    pub status: String,
    pub added: usize,
    pub removed: usize,
    pub diff: String,
}

#[derive(Debug, Clone)]
pub struct TerminalSession {
    pub id: String,
    pub title: String,
    pub cwd: PathBuf,
    pub running: bool,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SwarmBoardMessage {
    pub sender: String,
    pub target: String,
    pub body: String,
    pub time: String,
}

#[derive(Debug, Clone)]
pub struct KanbanCard {
    pub title: String,
    pub owner: String,
    pub column: &'static str,
}

#[derive(Debug, Clone)]
pub struct SlashCommandDef {
    pub cmd: &'static str,
    pub args_hint: &'static str,
    pub desc: &'static str,
}

pub const SLASH_COMMANDS: &[SlashCommandDef] = &[
    SlashCommandDef {
        cmd: "/plan",
        args_hint: "[goal]",
        desc: "Switch to Planning mode & draft an implementation plan",
    },
    SlashCommandDef {
        cmd: "/swarm",
        args_hint: "[task]",
        desc: "Launch Orchestrator Atom & mini-Atom worker crew",
    },
    SlashCommandDef {
        cmd: "/schedule",
        args_hint: "<cron|60s> <task>",
        desc: "Create a recurring cron or one-shot timer task",
    },
    SlashCommandDef {
        cmd: "/automation",
        args_hint: "[name]",
        desc: "Configure a Background Automation sidecar",
    },
    SlashCommandDef {
        cmd: "/run",
        args_hint: "<shell cmd>",
        desc: "Execute shell command (honors Tool Execution Policy)",
    },
    SlashCommandDef {
        cmd: "/atom",
        args_hint: "",
        desc: "Open Atom Lab skin selector & mascot studio",
    },
    SlashCommandDef {
        cmd: "/skin",
        args_hint: "[v2|atom|chibi|base-qt|neon-cat]",
        desc: "Switch Atom mascot skin immediately",
    },
    SlashCommandDef {
        cmd: "/theme",
        args_hint: "[name|install <path>|new <name>]",
        desc: "Switch UI theme or install custom .conf theme",
    },
    SlashCommandDef {
        cmd: "/provider",
        args_hint: "",
        desc: "Configure LLM provider (llama-server, Gemini, OpenAI, agy)",
    },
    SlashCommandDef {
        cmd: "/sleep",
        args_hint: "",
        desc: "Simulate 0% quota so Atom takes a nap (Zzz)",
    },
    SlashCommandDef {
        cmd: "/boost",
        args_hint: "[prompt]",
        desc: "Deep reasoning & multi-perspective verification",
    },
    SlashCommandDef {
        cmd: "/grill-me",
        args_hint: "",
        desc: "Interactive design interview before execution",
    },
    SlashCommandDef {
        cmd: "/compact",
        args_hint: "",
        desc: "Summarize & compact conversation context",
    },
    SlashCommandDef {
        cmd: "/teamwork",
        args_hint: "[goal]",
        desc: "Spawn collaborative parallel subagent team",
    },
    SlashCommandDef {
        cmd: "/learn",
        args_hint: "",
        desc: "Persist learned rule/skill customization",
    },
    SlashCommandDef {
        cmd: "/split",
        args_hint: "",
        desc: "Toggle side-by-side Split Chat Canvas",
    },
    SlashCommandDef {
        cmd: "/live",
        args_hint: "",
        desc: "Toggle live `agy -p` CLI backend vs local simulator",
    },
    SlashCommandDef {
        cmd: "/clear",
        args_hint: "",
        desc: "Clear messages in the active conversation",
    },
    SlashCommandDef {
        cmd: "/help",
        args_hint: "",
        desc: "Show keyboard shortcuts & mouse controls",
    },
];

#[derive(Debug, Clone)]
pub struct MentionCandidate {
    pub token: String,
    pub category: &'static str,
    pub detail: String,
}
