use crate::atom::{AtomState, TintMode};
use crate::model::{AccessPolicy, AgentMode, ModelSpec, OverviewStep, StepStatus, ToolExecutionPolicy};
use crate::workspace::execute_shell_command;
use serde_json::{Value, json};
use std::fs;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::time::Duration;
use walkdir::WalkDir;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderKind {
    Auto,
    LlamaServer,
    Gemini,
    OpenAi,
    AgyCli,
}

impl ProviderKind {
    pub const ALL: [ProviderKind; 5] = [
        ProviderKind::Auto,
        ProviderKind::LlamaServer,
        ProviderKind::Gemini,
        ProviderKind::OpenAi,
        ProviderKind::AgyCli,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::LlamaServer => "llama-server",
            Self::Gemini => "gemini",
            Self::OpenAi => "openai",
            Self::AgyCli => "agy-cli",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto (Local/Cloud)",
            Self::LlamaServer => "llama-server (8080)",
            Self::Gemini => "Gemini REST API",
            Self::OpenAi => "OpenAI-Compatible",
            Self::AgyCli => "agy CLI",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::LlamaServer => "llama.cpp",
            Self::Gemini => "Gemini",
            Self::OpenAi => "OpenAI",
            Self::AgyCli => "agy",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "llama-server" | "llama" | "llamacpp" => Self::LlamaServer,
            "gemini" => Self::Gemini,
            "openai" => Self::OpenAi,
            "agy" | "agy-cli" => Self::AgyCli,
            _ => Self::Auto,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProviderConfig {
    pub kind: ProviderKind,
    pub base_url: String,
    pub model: String,
    pub api_key: String,
}

impl Default for ProviderConfig {
    fn default() -> Self {
        Self {
            kind: ProviderKind::Auto,
            base_url: "http://127.0.0.1:8080/v1".into(),
            model: "gemini-2.5-flash".into(),
            api_key: String::new(),
        }
    }
}

pub fn default_provider_path() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
        && !xdg.trim().is_empty()
    {
        return Some(PathBuf::from(xdg).join("graviton").join("provider.conf"));
    }
    let home = std::env::var("HOME").ok()?;
    Some(
        PathBuf::from(home)
            .join(".config")
            .join("graviton")
            .join("provider.conf"),
    )
}

pub fn load_provider_config(path: &Path) -> ProviderConfig {
    let mut cfg = ProviderConfig::default();
    let Ok(raw) = fs::read_to_string(path) else {
        return cfg;
    };
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "kind" => cfg.kind = ProviderKind::from_str(val),
            "base_url" if !val.is_empty() => cfg.base_url = val.to_string(),
            "model" if !val.is_empty() => cfg.model = val.to_string(),
            "api_key" => cfg.api_key = val.to_string(),
            _ => {}
        }
    }
    cfg
}

pub fn save_provider_config(path: &Path, cfg: &ProviderConfig) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let body = format!(
        "# Graviton native agent provider configuration\n\
         kind={}\n\
         base_url={}\n\
         model={}\n\
         api_key={}\n",
        cfg.kind.id(),
        cfg.base_url.trim(),
        cfg.model.trim(),
        cfg.api_key.trim(),
    );
    let _ = fs::write(path, body);
}

pub fn read_llama_server_key() -> Option<String> {
    let home = std::env::var("HOME").ok()?;
    let p = PathBuf::from(home).join(".config/llama-server/api-key");
    let raw = fs::read_to_string(p).ok()?;
    let trimmed = raw.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

pub fn probe_tcp(host_port: &str) -> bool {
    let Ok(addr) = host_port.parse::<SocketAddr>() else {
        return false;
    };
    TcpStream::connect_timeout(&addr, Duration::from_millis(220)).is_ok()
}

#[derive(Debug, Clone)]
pub enum ResolvedBackend {
    OpenAi {
        base_url: String,
        model: String,
        api_key: String,
        label: String,
    },
    Gemini {
        model: String,
        api_key: String,
    },
    AgyCli(PathBuf),
    NoneAvailable,
}

pub fn resolve_backend(cfg: &ProviderConfig, agy_bin: Option<&Path>) -> ResolvedBackend {
    let env_gemini = std::env::var("GEMINI_API_KEY")
        .ok()
        .or_else(|| std::env::var("GOOGLE_API_KEY").ok())
        .filter(|s| !s.trim().is_empty());
    let env_openai_key = std::env::var("OPENAI_API_KEY")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let env_openai_url = std::env::var("OPENAI_BASE_URL")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let llama_key = if cfg.api_key.is_empty() {
        read_llama_server_key().unwrap_or_default()
    } else {
        cfg.api_key.clone()
    };

    match cfg.kind {
        ProviderKind::LlamaServer => {
            let url = if cfg.base_url.trim().is_empty() {
                "http://127.0.0.1:8080/v1".to_string()
            } else {
                cfg.base_url.trim().trim_end_matches('/').to_string()
            };
            ResolvedBackend::OpenAi {
                base_url: url,
                model: if cfg.model.is_empty() {
                    "local-model".into()
                } else {
                    cfg.model.clone()
                },
                api_key: llama_key,
                label: "llama-server".into(),
            }
        }
        ProviderKind::OpenAi => {
            let url = env_openai_url.unwrap_or_else(|| {
                if cfg.base_url.trim().is_empty() {
                    "https://api.openai.com/v1".into()
                } else {
                    cfg.base_url.trim().trim_end_matches('/').to_string()
                }
            });
            let key = if !cfg.api_key.trim().is_empty() {
                cfg.api_key.trim().to_string()
            } else {
                env_openai_key.unwrap_or(llama_key)
            };
            ResolvedBackend::OpenAi {
                base_url: url,
                model: if cfg.model.is_empty() {
                    "gpt-4o-mini".into()
                } else {
                    cfg.model.clone()
                },
                api_key: key,
                label: "OpenAI API".into(),
            }
        }
        ProviderKind::Gemini => {
            let key = if !cfg.api_key.trim().is_empty() {
                cfg.api_key.trim().to_string()
            } else {
                env_gemini.unwrap_or_default()
            };
            if key.is_empty() {
                ResolvedBackend::NoneAvailable
            } else {
                ResolvedBackend::Gemini {
                    model: if cfg.model.is_empty() {
                        "gemini-2.5-flash".into()
                    } else {
                        cfg.model.clone()
                    },
                    api_key: key,
                }
            }
        }
        ProviderKind::AgyCli => {
            if let Some(p) = agy_bin {
                ResolvedBackend::AgyCli(p.to_path_buf())
            } else {
                ResolvedBackend::NoneAvailable
            }
        }
        ProviderKind::Auto => {
            // 1. Check running local llama-server on 127.0.0.1:8080
            if probe_tcp("127.0.0.1:8080") {
                return ResolvedBackend::OpenAi {
                    base_url: "http://127.0.0.1:8080/v1".into(),
                    model: "local-model".into(),
                    api_key: llama_key,
                    label: "llama-server:8080".into(),
                };
            }
            // 2. Check configured or env Gemini API key
            if let Some(key) = env_gemini.or_else(|| {
                if !cfg.api_key.trim().is_empty() && cfg.base_url.contains("generativelanguage") {
                    Some(cfg.api_key.trim().to_string())
                } else {
                    None
                }
            }) {
                return ResolvedBackend::Gemini {
                    model: if cfg.model.is_empty() {
                        "gemini-2.5-flash".into()
                    } else {
                        cfg.model.clone()
                    },
                    api_key: key,
                };
            }
            // 3. Check configured or env OpenAI-compatible API
            if let Some(url) = env_openai_url {
                return ResolvedBackend::OpenAi {
                    base_url: url.trim_end_matches('/').to_string(),
                    model: if cfg.model.is_empty() {
                        "gpt-4o-mini".into()
                    } else {
                        cfg.model.clone()
                    },
                    api_key: env_openai_key.unwrap_or(llama_key),
                    label: "OpenAI API".into(),
                };
            }
            if let Some(key) = env_openai_key {
                return ResolvedBackend::OpenAi {
                    base_url: "https://api.openai.com/v1".into(),
                    model: "gpt-4o-mini".into(),
                    api_key: key,
                    label: "OpenAI API".into(),
                };
            }
            // 4. Check Ollama on 11434
            if probe_tcp("127.0.0.1:11434") {
                return ResolvedBackend::OpenAi {
                    base_url: "http://127.0.0.1:11434/v1".into(),
                    model: if cfg.model.is_empty() {
                        "qwen2.5-coder".into()
                    } else {
                        cfg.model.clone()
                    },
                    api_key: String::new(),
                    label: "Ollama:11434".into(),
                };
            }
            // 5. Fallback to installed agy CLI if available
            if let Some(p) = agy_bin {
                return ResolvedBackend::AgyCli(p.to_path_buf());
            }
            ResolvedBackend::NoneAvailable
        }
    }
}

pub enum AgentEvent {
    Status {
        conv_idx: usize,
        atom_state: AtomState,
        speech: String,
    },
    ToolExecuted {
        conv_idx: usize,
        tool_name: String,
        target: String,
        status: String,
        output: String,
    },
    StepsUpdated {
        conv_idx: usize,
        steps: Vec<OverviewStep>,
    },
    ArtifactCreated {
        title: String,
        kind: String,
        content: String,
    },
    SubagentStarted {
        id: String,
        role: String,
        model: String,
    },
    SubagentFinished {
        id: String,
        summary: String,
    },
    FilesMutated,
    ApprovalRequired {
        conv_idx: usize,
        command: String,
        reason: String,
        reply_tx: Sender<bool>,
    },
    FinalReply {
        conv_idx: usize,
        text: String,
        ok: bool,
    },
}

#[derive(Debug, Clone)]
pub struct AgentTurnInput {
    pub conv_idx: usize,
    pub cwd: PathBuf,
    pub mode: AgentMode,
    pub model_id: String,
    pub model_display: String,
    pub history: Vec<(String, String)>, // ("user" | "assistant", text)
    pub user_prompt: String,
    pub attachments: Vec<String>,
    pub enabled_skills: Vec<String>,
    pub tool_policy: ToolExecutionPolicy,
    pub sandbox: bool,
    pub non_ws_access: AccessPolicy,
    pub allowlist: Vec<String>,
    pub denylist: Vec<String>,
    pub provider: ProviderConfig,
    pub agy_bin: Option<PathBuf>,
}

pub fn test_provider_connection(cfg: &ProviderConfig, agy_bin: Option<&Path>) -> String {
    match resolve_backend(cfg, agy_bin) {
        ResolvedBackend::OpenAi {
            base_url,
            api_key,
            label,
            ..
        } => {
            let url = format!("{}/models", base_url.trim_end_matches('/'));
            let mut req = ureq::get(&url).timeout(Duration::from_secs(4));
            if !api_key.is_empty() {
                req = req.set("Authorization", &format!("Bearer {}", api_key));
            }
            match req.call() {
                Ok(resp) => format!("Connected to {} (HTTP {})", label, resp.status()),
                Err(e) => format!("Failed {}: {}", label, e),
            }
        }
        ResolvedBackend::Gemini { model, api_key } => {
            let url = format!(
                "https://generativelanguage.googleapis.com/v1beta/models/{}?key={}",
                model, api_key
            );
            match ureq::get(&url).timeout(Duration::from_secs(4)).call() {
                Ok(resp) => format!("Gemini API OK (HTTP {})", resp.status()),
                Err(e) => format!("Gemini API error: {}", e),
            }
        }
        ResolvedBackend::AgyCli(p) => format!("agy CLI ready at {}", p.display()),
        ResolvedBackend::NoneAvailable => {
            "No live provider detected (start llama-server :8080 or set API key)".into()
        }
    }
}

pub fn run_agent_turn(req: AgentTurnInput, tx: Sender<AgentEvent>) {
    let conv_idx = req.conv_idx;
    match resolve_backend(&req.provider, req.agy_bin.as_deref()) {
        ResolvedBackend::OpenAi {
            base_url,
            model,
            api_key,
            label,
        } => {
            let effective_model = if !req.model_id.is_empty() && req.provider.kind == ProviderKind::Auto {
                req.model_id.clone()
            } else {
                model
            };
            let _ = tx.send(AgentEvent::Status {
                conv_idx,
                atom_state: AtomState::Thinking,
                speech: format!("Thinking ({})…", label),
            });
            run_openai_tool_loop(&req, &base_url, &effective_model, &api_key, &tx);
        }
        ResolvedBackend::Gemini { model, api_key } => {
            let effective_model = if req.model_id.starts_with("gemini-") && !req.model_id.contains("4-") {
                req.model_id.clone()
            } else {
                model
            };
            let _ = tx.send(AgentEvent::Status {
                conv_idx,
                atom_state: AtomState::Thinking,
                speech: format!("Thinking ({})…", effective_model),
            });
            run_gemini_tool_loop(&req, &effective_model, &api_key, &tx);
        }
        ResolvedBackend::AgyCli(bin) => {
            run_agy_cli(&req, &bin, &tx);
        }
        ResolvedBackend::NoneAvailable => {
            let msg = format!(
                "Не найден активный LLM-провайдер.\n\
                 Проверено:\n\
                 • Локальный llama-server (127.0.0.1:8080) — не запущен\n\
                 • Локальная Ollama (127.0.0.1:11434) — не запущена\n\
                 • GEMINI_API_KEY / OPENAI_API_KEY — не заданы\n\
                 • agy CLI — не найден или не выбран\n\n\
                 Как подключить мозги прямо сейчас:\n\
                 1. Нажмите Ctrl+P (Provider Studio) и укажите Gemini/OpenAI API-ключ или URL.\n\
                 2. Либо запустите одну из локальных моделей из ~/Models/llm-menu.sh (порт 8080) — Graviton подхватит её автоматически."
            );
            let _ = tx.send(AgentEvent::FinalReply {
                conv_idx,
                text: msg,
                ok: false,
            });
        }
    }
}

fn build_system_prompt(req: &AgentTurnInput) -> String {
    let skills_str = if req.enabled_skills.is_empty() {
        "none".to_string()
    } else {
        req.enabled_skills.join(", ")
    };
    let attach_str = if req.attachments.is_empty() {
        "none".to_string()
    } else {
        req.attachments.join(", ")
    };
    format!(
        "You are Graviton, an Antigravity 2.0 AI software engineering agent running natively in Rust.\n\
         Active workspace: {}\n\
         Agent mode: {}\n\
         Configured model profile: {}\n\
         Attached context tokens: {}\n\
         Enabled skills/plugins: {}\n\n\
         You have real local tools: `run_command`, `read_file`, `write_file`, `edit_file`, `list_dir`, `grep_search`, `create_artifact`, `update_steps`, `invoke_subagent`.\n\
         Always use tools when the user asks about files, code, disk space, system state, git status, or making edits—never guess or fabricate command outputs.\n\
         Respond in the user's language (concise, accurate, referencing observed outputs).",
        req.cwd.display(),
        req.mode.label(),
        req.model_display,
        attach_str,
        skills_str
    )
}

fn openai_tools_schema() -> Value {
    json!([
        {
            "type": "function",
            "function": {
                "name": "run_command",
                "description": "Execute a bash shell command in the active workspace and return exit code + stdout/stderr.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "command": { "type": "string", "description": "Shell command to execute" }
                    },
                    "required": ["command"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "read_file",
                "description": "Read contents of a text file (supports optional 1-based start_line and end_line).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "start_line": { "type": "integer" },
                        "end_line": { "type": "integer" }
                    },
                    "required": ["path"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "write_file",
                "description": "Create or overwrite a file in the workspace.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "content": { "type": "string" }
                    },
                    "required": ["path", "content"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "edit_file",
                "description": "Replace exact target text inside a file with replacement text.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "target": { "type": "string" },
                        "replacement": { "type": "string" }
                    },
                    "required": ["path", "target", "replacement"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "list_dir",
                "description": "List files and directories inside a path.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    }
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "grep_search",
                "description": "Search for a text pattern across workspace files.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string" },
                        "path": { "type": "string" }
                    },
                    "required": ["query"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "create_artifact",
                "description": "Create a markdown Plan/Report/Spec artifact in the Auxiliary Pane.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "title": { "type": "string" },
                        "kind": { "type": "string" },
                        "content": { "type": "string" }
                    },
                    "required": ["title", "content"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "update_steps",
                "description": "Update the Overview checklist steps.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "steps": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "title": { "type": "string" },
                                    "status": { "type": "string", "enum": ["pending", "in_progress", "done", "failed"] }
                                },
                                "required": ["title", "status"]
                            }
                        }
                    },
                    "required": ["steps"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "invoke_subagent",
                "description": "Delegate a focused sub-task to a background subagent and return its report.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "role": { "type": "string" },
                        "task": { "type": "string" }
                    },
                    "required": ["role", "task"]
                }
            }
        }
    ])
}

fn gemini_tools_schema() -> Value {
    let oai = openai_tools_schema();
    let decls: Vec<Value> = oai
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|item| item.get("function").cloned())
        .collect();
    json!([{ "functionDeclarations": decls }])
}

fn resolve_path(cwd: &Path, raw: &str, non_ws: AccessPolicy) -> Result<PathBuf, String> {
    let p = PathBuf::from(raw);
    let abs = if p.is_absolute() { p } else { cwd.join(p) };
    let cwd_canon = cwd.canonicalize().unwrap_or_else(|_| cwd.to_path_buf());
    let target_parent = abs
        .parent()
        .and_then(|par| par.canonicalize().ok())
        .unwrap_or_else(|| abs.clone());
    let inside = abs
        .canonicalize()
        .map(|c| c.starts_with(&cwd_canon))
        .unwrap_or_else(|_| target_parent.starts_with(&cwd_canon));

    if !inside && non_ws == AccessPolicy::Deny {
        return Err(format!(
            "Non-workspace access denied by policy: {}",
            abs.display()
        ));
    }
    Ok(abs)
}

fn execute_tool(
    name: &str,
    args: &Value,
    req: &AgentTurnInput,
    tx: &Sender<AgentEvent>,
    subagent_depth: u8,
) -> String {
    let conv_idx = req.conv_idx;
    match name {
        "run_command" => {
            let cmd = args["command"].as_str().unwrap_or("").trim().to_string();
            if cmd.is_empty() {
                return "Error: empty command".into();
            }
            if req.denylist.iter().any(|d| cmd.contains(d)) {
                let out = format!("Blocked by Command Denylist: `{}`", cmd);
                let _ = tx.send(AgentEvent::ToolExecuted {
                    conv_idx,
                    tool_name: "run_command".into(),
                    target: cmd,
                    status: "blocked".into(),
                    output: out.clone(),
                });
                return out;
            }
            let allowed = req.allowlist.iter().any(|a| cmd.starts_with(a));
            if !allowed
                && matches!(
                    req.tool_policy,
                    ToolExecutionPolicy::RequestReview | ToolExecutionPolicy::Strict
                )
            {
                let (rtx, rrx) = mpsc::channel();
                let _ = tx.send(AgentEvent::ApprovalRequired {
                    conv_idx,
                    command: cmd.clone(),
                    reason: format!("Tool Policy `{}` requires approval", req.tool_policy.label()),
                    reply_tx: rtx,
                });
                match rrx.recv() {
                    Ok(true) => {}
                    _ => {
                        let out = format!("Command `{}` denied by user.", cmd);
                        let _ = tx.send(AgentEvent::ToolExecuted {
                            conv_idx,
                            tool_name: "run_command".into(),
                            target: cmd,
                            status: "denied".into(),
                            output: out.clone(),
                        });
                        return out;
                    }
                }
            }

            let _ = tx.send(AgentEvent::Status {
                conv_idx,
                atom_state: AtomState::Running,
                speech: format!("Running: {}", cmd),
            });
            let (code, output) = execute_shell_command(&cmd, &req.cwd, req.sandbox);
            let truncated: String = output.chars().take(6000).collect();
            let _ = tx.send(AgentEvent::ToolExecuted {
                conv_idx,
                tool_name: "run_command".into(),
                target: cmd,
                status: format!("exit {}", code),
                output: truncated.clone(),
            });
            format!("exit_code: {}\n{}", code, truncated)
        }
        "read_file" => {
            let raw_path = args["path"].as_str().unwrap_or("");
            let _ = tx.send(AgentEvent::Status {
                conv_idx,
                atom_state: AtomState::Exploring,
                speech: format!("Reading {}", raw_path),
            });
            let res = match resolve_path(&req.cwd, raw_path, req.non_ws_access) {
                Ok(p) => match fs::read_to_string(&p) {
                    Ok(content) => {
                        let start = args["start_line"].as_u64().unwrap_or(1).max(1) as usize;
                        let end = args["end_line"].as_u64().unwrap_or(200).max(start as u64) as usize;
                        let lines: Vec<String> = content
                            .lines()
                            .enumerate()
                            .skip(start - 1)
                            .take(end - start + 1)
                            .map(|(i, l)| format!("{}: {}", i + 1, l))
                            .collect();
                        if lines.is_empty() {
                            "(empty or beyond EOF)".into()
                        } else {
                            lines.join("\n").chars().take(6000).collect()
                        }
                    }
                    Err(e) => format!("Error reading {}: {}", p.display(), e),
                },
                Err(e) => e,
            };
            let _ = tx.send(AgentEvent::ToolExecuted {
                conv_idx,
                tool_name: "read_file".into(),
                target: raw_path.into(),
                status: "done".into(),
                output: res.chars().take(300).collect(),
            });
            res
        }
        "write_file" => {
            let raw_path = args["path"].as_str().unwrap_or("");
            let content = args["content"].as_str().unwrap_or("");
            let _ = tx.send(AgentEvent::Status {
                conv_idx,
                atom_state: AtomState::Typing,
                speech: format!("Writing {}", raw_path),
            });
            let res = match resolve_path(&req.cwd, raw_path, req.non_ws_access) {
                Ok(p) => {
                    if let Some(par) = p.parent() {
                        let _ = fs::create_dir_all(par);
                    }
                    match fs::write(&p, content) {
                        Ok(_) => {
                            let _ = tx.send(AgentEvent::FilesMutated);
                            format!("Wrote {} bytes to {}", content.len(), p.display())
                        }
                        Err(e) => format!("Error writing {}: {}", p.display(), e),
                    }
                }
                Err(e) => e,
            };
            let _ = tx.send(AgentEvent::ToolExecuted {
                conv_idx,
                tool_name: "write_file".into(),
                target: raw_path.into(),
                status: "done".into(),
                output: res.clone(),
            });
            res
        }
        "edit_file" => {
            let raw_path = args["path"].as_str().unwrap_or("");
            let target = args["target"].as_str().unwrap_or("");
            let replacement = args["replacement"].as_str().unwrap_or("");
            let _ = tx.send(AgentEvent::Status {
                conv_idx,
                atom_state: AtomState::Typing,
                speech: format!("Editing {}", raw_path),
            });
            let res = match resolve_path(&req.cwd, raw_path, req.non_ws_access) {
                Ok(p) => match fs::read_to_string(&p) {
                    Ok(src) => {
                        if !src.contains(target) {
                            format!("Target snippet not found in {}", p.display())
                        } else {
                            let updated = src.replacen(target, replacement, 1);
                            match fs::write(&p, updated) {
                                Ok(_) => {
                                    let _ = tx.send(AgentEvent::FilesMutated);
                                    format!("Updated {}", p.display())
                                }
                                Err(e) => format!("Failed to write {}: {}", p.display(), e),
                            }
                        }
                    }
                    Err(e) => format!("Error reading {}: {}", p.display(), e),
                },
                Err(e) => e,
            };
            let _ = tx.send(AgentEvent::ToolExecuted {
                conv_idx,
                tool_name: "edit_file".into(),
                target: raw_path.into(),
                status: "done".into(),
                output: res.clone(),
            });
            res
        }
        "list_dir" => {
            let raw_path = args["path"].as_str().unwrap_or(".");
            let _ = tx.send(AgentEvent::Status {
                conv_idx,
                atom_state: AtomState::Exploring,
                speech: format!("Listing {}", raw_path),
            });
            let res = match resolve_path(&req.cwd, raw_path, req.non_ws_access) {
                Ok(p) => match fs::read_dir(&p) {
                    Ok(rd) => {
                        let mut items: Vec<String> = rd
                            .flatten()
                            .take(100)
                            .map(|e| {
                                let mut s = e.file_name().to_string_lossy().to_string();
                                if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                                    s.push('/');
                                }
                                s
                            })
                            .collect();
                        items.sort();
                        items.join("\n")
                    }
                    Err(e) => format!("Error listing {}: {}", p.display(), e),
                },
                Err(e) => e,
            };
            let _ = tx.send(AgentEvent::ToolExecuted {
                conv_idx,
                tool_name: "list_dir".into(),
                target: raw_path.into(),
                status: "done".into(),
                output: res.chars().take(300).collect(),
            });
            res
        }
        "grep_search" => {
            let query = args["query"].as_str().unwrap_or("");
            let raw_path = args["path"].as_str().unwrap_or(".");
            let _ = tx.send(AgentEvent::Status {
                conv_idx,
                atom_state: AtomState::Exploring,
                speech: format!("Searching '{}'", query),
            });
            let mut hits = Vec::new();
            if let Ok(root) = resolve_path(&req.cwd, raw_path, req.non_ws_access) {
                for entry in WalkDir::new(&root)
                    .max_depth(5)
                    .into_iter()
                    .filter_entry(|e| {
                        let n = e.file_name().to_string_lossy();
                        !matches!(n.as_ref(), ".git" | "target" | "node_modules")
                    })
                    .flatten()
                {
                    if entry.file_type().is_file()
                        && let Ok(txt) = fs::read_to_string(entry.path())
                    {
                        for (idx, line) in txt.lines().enumerate() {
                            if line.contains(query) {
                                let rel = entry
                                    .path()
                                    .strip_prefix(&req.cwd)
                                    .unwrap_or(entry.path());
                                hits.push(format!("{}:{}: {}", rel.display(), idx + 1, line.trim()));
                                if hits.len() >= 40 {
                                    break;
                                }
                            }
                        }
                    }
                    if hits.len() >= 40 {
                        break;
                    }
                }
            }
            let out = if hits.is_empty() {
                format!("No matches for '{}'", query)
            } else {
                hits.join("\n")
            };
            let _ = tx.send(AgentEvent::ToolExecuted {
                conv_idx,
                tool_name: "grep_search".into(),
                target: query.into(),
                status: "done".into(),
                output: out.chars().take(300).collect(),
            });
            out
        }
        "create_artifact" => {
            let title = args["title"].as_str().unwrap_or("Artifact").to_string();
            let kind = args["kind"].as_str().unwrap_or("Note").to_string();
            let content = args["content"].as_str().unwrap_or("").to_string();
            let _ = tx.send(AgentEvent::ArtifactCreated {
                title: title.clone(),
                kind,
                content,
            });
            format!("Created artifact '{}'", title)
        }
        "update_steps" => {
            let mut steps = Vec::new();
            if let Some(arr) = args["steps"].as_array() {
                for item in arr {
                    let title = item["title"].as_str().unwrap_or("Step").to_string();
                    let status = match item["status"].as_str().unwrap_or("pending") {
                        "done" => StepStatus::Done,
                        "in_progress" => StepStatus::InProgress,
                        "failed" => StepStatus::Failed,
                        _ => StepStatus::Pending,
                    };
                    steps.push(OverviewStep { title, status });
                }
            }
            let count = steps.len();
            let _ = tx.send(AgentEvent::StepsUpdated { conv_idx, steps });
            format!("Updated {} overview steps", count)
        }
        "invoke_subagent" => {
            if subagent_depth > 0 {
                return "Nested subagent calls are disabled.".into();
            }
            let role = args["role"].as_str().unwrap_or("Subagent").to_string();
            let task = args["task"].as_str().unwrap_or("").to_string();
            let id = format!("sub-{}", role.to_lowercase().replace(' ', "-"));
            let _ = tx.send(AgentEvent::Status {
                conv_idx,
                atom_state: AtomState::Delegating,
                speech: format!("Delegating to {}", role),
            });
            let _ = tx.send(AgentEvent::SubagentStarted {
                id: id.clone(),
                role: role.clone(),
                model: req.model_display.clone(),
            });

            let mut sub_req = req.clone();
            sub_req.history.clear();
            sub_req.user_prompt = format!("Subagent role: {}\nTask: {}", role, task);
            let sub_out = match resolve_backend(&sub_req.provider, sub_req.agy_bin.as_deref()) {
                ResolvedBackend::OpenAi {
                    base_url,
                    model,
                    api_key,
                    ..
                } => run_openai_single(&sub_req, &base_url, &model, &api_key),
                ResolvedBackend::Gemini { model, api_key } => {
                    run_gemini_single(&sub_req, &model, &api_key)
                }
                _ => "Subagent requires OpenAI/Gemini/llama-server backend.".into(),
            };
            let _ = tx.send(AgentEvent::SubagentFinished {
                id,
                summary: sub_out.chars().take(120).collect(),
            });
            sub_out
        }
        other => format!("Unknown tool: {}", other),
    }
}

fn run_openai_single(req: &AgentTurnInput, base_url: &str, model: &str, api_key: &str) -> String {
    let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));
    let body = json!({
        "model": model,
        "messages": [
            { "role": "system", "content": build_system_prompt(req) },
            { "role": "user", "content": req.user_prompt }
        ]
    });
    let mut call = ureq::post(&url).timeout(Duration::from_secs(90));
    if !api_key.is_empty() {
        call = call.set("Authorization", &format!("Bearer {}", api_key));
    }
    match call.send_json(body) {
        Ok(resp) => {
            let v: Value = resp.into_json().unwrap_or(Value::Null);
            v["choices"][0]["message"]["content"]
                .as_str()
                .unwrap_or("(empty subagent response)")
                .to_string()
        }
        Err(e) => format!("Subagent HTTP error: {}", e),
    }
}

fn run_gemini_single(req: &AgentTurnInput, model: &str, api_key: &str) -> String {
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
        model, api_key
    );
    let body = json!({
        "systemInstruction": { "parts": [{ "text": build_system_prompt(req) }] },
        "contents": [{ "role": "user", "parts": [{ "text": req.user_prompt }] }]
    });
    match ureq::post(&url).timeout(Duration::from_secs(90)).send_json(body) {
        Ok(resp) => {
            let v: Value = resp.into_json().unwrap_or(Value::Null);
            v["candidates"][0]["content"]["parts"][0]["text"]
                .as_str()
                .unwrap_or("(empty subagent response)")
                .to_string()
        }
        Err(e) => format!("Subagent Gemini error: {}", e),
    }
}

fn run_openai_tool_loop(
    req: &AgentTurnInput,
    base_url: &str,
    model: &str,
    api_key: &str,
    tx: &Sender<AgentEvent>,
) {
    let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));
    let mut messages = vec![json!({
        "role": "system",
        "content": build_system_prompt(req),
    })];
    for (role, text) in req.history.iter().rev().take(12).rev() {
        messages.push(json!({ "role": role, "content": text }));
    }
    messages.push(json!({ "role": "user", "content": req.user_prompt }));

    let tools = openai_tools_schema();

    for _step in 0..10 {
        let body = json!({
            "model": model,
            "messages": messages,
            "tools": tools,
            "tool_choice": "auto"
        });
        let mut call = ureq::post(&url).timeout(Duration::from_secs(120));
        if !api_key.is_empty() {
            call = call.set("Authorization", &format!("Bearer {}", api_key));
        }

        let resp_val: Value = match call.send_json(body) {
            Ok(resp) => match resp.into_json() {
                Ok(v) => v,
                Err(e) => {
                    let _ = tx.send(AgentEvent::FinalReply {
                        conv_idx: req.conv_idx,
                        text: format!("Invalid JSON response from {}: {}", url, e),
                        ok: false,
                    });
                    return;
                }
            },
            Err(e) => {
                let _ = tx.send(AgentEvent::FinalReply {
                    conv_idx: req.conv_idx,
                    text: format!("Request to {} failed: {}", url, e),
                    ok: false,
                });
                return;
            }
        };

        let msg = &resp_val["choices"][0]["message"];
        if msg.is_null() {
            let _ = tx.send(AgentEvent::FinalReply {
                conv_idx: req.conv_idx,
                text: format!("Unexpected API payload: {}", resp_val),
                ok: false,
            });
            return;
        }

        messages.push(msg.clone());

        if let Some(tool_calls) = msg["tool_calls"].as_array()
            && !tool_calls.is_empty()
        {
            for tc in tool_calls {
                let tc_id = tc["id"].as_str().unwrap_or("call_1");
                let fname = tc["function"]["name"].as_str().unwrap_or("");
                let raw_args = tc["function"]["arguments"].as_str().unwrap_or("{}");
                let parsed_args: Value = serde_json::from_str(raw_args).unwrap_or_else(|_| json!({}));
                let result = execute_tool(fname, &parsed_args, req, tx, 0);
                messages.push(json!({
                    "role": "tool",
                    "tool_call_id": tc_id,
                    "content": result
                }));
            }
            continue;
        }

        let final_text = msg["content"]
            .as_str()
            .unwrap_or("(no text content)")
            .to_string();
        let _ = tx.send(AgentEvent::FinalReply {
            conv_idx: req.conv_idx,
            text: final_text,
            ok: true,
        });
        return;
    }

    let _ = tx.send(AgentEvent::FinalReply {
        conv_idx: req.conv_idx,
        text: "Reached maximum tool-calling steps (10) for this turn.".into(),
        ok: false,
    });
}

fn run_gemini_tool_loop(
    req: &AgentTurnInput,
    model: &str,
    api_key: &str,
    tx: &Sender<AgentEvent>,
) {
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
        model, api_key
    );
    let mut contents = Vec::new();
    for (role, text) in req.history.iter().rev().take(12).rev() {
        let g_role = if role == "assistant" { "model" } else { "user" };
        contents.push(json!({
            "role": g_role,
            "parts": [{ "text": text }]
        }));
    }
    contents.push(json!({
        "role": "user",
        "parts": [{ "text": req.user_prompt }]
    }));

    let tools = gemini_tools_schema();

    for _step in 0..10 {
        let body = json!({
            "systemInstruction": { "parts": [{ "text": build_system_prompt(req) }] },
            "contents": contents,
            "tools": tools
        });

        let resp_val: Value = match ureq::post(&url).timeout(Duration::from_secs(120)).send_json(body) {
            Ok(resp) => match resp.into_json() {
                Ok(v) => v,
                Err(e) => {
                    let _ = tx.send(AgentEvent::FinalReply {
                        conv_idx: req.conv_idx,
                        text: format!("Invalid JSON from Gemini API: {}", e),
                        ok: false,
                    });
                    return;
                }
            },
            Err(e) => {
                let _ = tx.send(AgentEvent::FinalReply {
                    conv_idx: req.conv_idx,
                    text: format!("Gemini API request failed: {}", e),
                    ok: false,
                });
                return;
            }
        };

        let content = &resp_val["candidates"][0]["content"];
        let Some(parts) = content["parts"].as_array() else {
            let _ = tx.send(AgentEvent::FinalReply {
                conv_idx: req.conv_idx,
                text: format!("Unexpected Gemini response: {}", resp_val),
                ok: false,
            });
            return;
        };

        contents.push(content.clone());

        let mut fn_responses = Vec::new();
        let mut text_parts = Vec::new();

        for part in parts {
            if let Some(fc) = part.get("functionCall") {
                let fname = fc["name"].as_str().unwrap_or("");
                let fargs = fc.get("args").cloned().unwrap_or_else(|| json!({}));
                let result = execute_tool(fname, &fargs, req, tx, 0);
                fn_responses.push(json!({
                    "functionResponse": {
                        "name": fname,
                        "response": { "result": result }
                    }
                }));
            } else if let Some(t) = part["text"].as_str() {
                text_parts.push(t.to_string());
            }
        }

        if !fn_responses.is_empty() {
            contents.push(json!({
                "role": "user",
                "parts": fn_responses
            }));
            continue;
        }

        let _ = tx.send(AgentEvent::FinalReply {
            conv_idx: req.conv_idx,
            text: text_parts.join("\n"),
            ok: true,
        });
        return;
    }

    let _ = tx.send(AgentEvent::FinalReply {
        conv_idx: req.conv_idx,
        text: "Reached maximum Gemini tool-calling steps (10).".into(),
        ok: false,
    });
}

fn run_agy_cli(req: &AgentTurnInput, bin: &Path, tx: &Sender<AgentEvent>) {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    let mode_arg = match req.mode {
        AgentMode::Planning => "plan",
        AgentMode::Fast | AgentMode::Swarm => "auto",
        AgentMode::Ask => "accept-edits",
    };
    let mut cmd = std::process::Command::new(bin);
    cmd.args([
        "-p",
        &req.user_prompt,
        "--output-format",
        "text",
        "--mode",
        mode_arg,
    ]);
    if !req.model_id.is_empty() && req.model_id != "quota-exhausted-demo" {
        cmd.args(["--model", &req.model_id]);
    }
    if req.sandbox {
        cmd.arg("--sandbox");
    }
    cmd.current_dir(&req.cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let _ = tx.send(AgentEvent::Status {
        conv_idx: req.conv_idx,
        atom_state: AtomState::Thinking,
        speech: "Running via agy CLI…".into(),
    });

    match cmd.spawn() {
        Ok(mut child) => {
            let mut out_lines = Vec::new();
            if let Some(stdout) = child.stdout.take() {
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    out_lines.push(line);
                }
            }
            let mut err_lines = Vec::new();
            if let Some(stderr) = child.stderr.take() {
                for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                    err_lines.push(line);
                }
            }
            let code = child.wait().map(|s| s.code().unwrap_or(-1)).unwrap_or(-1);
            let text = if !out_lines.is_empty() {
                out_lines.join("\n")
            } else {
                err_lines.join("\n")
            };
            let _ = tx.send(AgentEvent::FinalReply {
                conv_idx: req.conv_idx,
                text,
                ok: code == 0,
            });
        }
        Err(e) => {
            let _ = tx.send(AgentEvent::FinalReply {
                conv_idx: req.conv_idx,
                text: format!("Failed to launch agy: {}", e),
                ok: false,
            });
        }
    }
}

fn variant_for_model_id(id: &str) -> TintMode {
    let low = id.to_lowercase();
    if low.contains("hydrogen") {
        TintMode::Hydrogen
    } else if low.contains("neon") {
        TintMode::Neon
    } else if low.contains("carbon") {
        TintMode::Carbon
    } else if low.contains("pro") || low.contains("orchestrator") {
        TintMode::Orchestrator
    } else {
        TintMode::None
    }
}

fn short_model_name(name: &str) -> String {
    let tail = name.rsplit('/').next().unwrap_or(name);
    let cleaned = tail
        .trim_end_matches(".gguf")
        .replace("Gemini ", "")
        .replace("gemini-", "");
    cleaned.chars().take(16).collect()
}

fn read_atom_limits_map() -> std::collections::HashMap<String, (bool, Option<f64>)> {
    let mut map = std::collections::HashMap::new();
    let home = std::env::var("ATOM_HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .map(|h| format!("{}/.antigravity-atom", h))
        });
    let Some(dir) = home else {
        return map;
    };
    let path = PathBuf::from(dir).join("limits.json");
    let Ok(raw) = fs::read_to_string(path) else {
        return map;
    };
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return map;
    };
    if let Some(models) = val["models"].as_object() {
        for (k, entry) in models {
            let limited = entry["limited"].as_bool().unwrap_or(false);
            let until = entry["until"].as_f64();
            map.insert(k.to_lowercase(), (limited, until));
        }
    }
    map
}

fn parse_agy_usage_json(raw: &str) -> std::collections::HashMap<String, (u8, String)> {
    let mut quotas = std::collections::HashMap::new();
    let Ok(val) = serde_json::from_str::<Value>(raw) else {
        return quotas;
    };
    let mut inspect_bucket = |key: &str, obj: &Value| {
        let pct = obj["remaining_fraction"]
            .as_f64()
            .or_else(|| obj["remainingFraction"].as_f64())
            .map(|f| (f * 100.0).round().clamp(0.0, 100.0) as u8)
            .or_else(|| {
                obj["remaining_percentage"]
                    .as_f64()
                    .or_else(|| obj["remainingPercentage"].as_f64())
                    .map(|p| p.round().clamp(0.0, 100.0) as u8)
            });
        if let Some(p) = pct {
            let detail = if let Some(secs) = obj["reset_in_seconds"]
                .as_u64()
                .or_else(|| obj["resetInSeconds"].as_u64())
            {
                format!("{}% · reset in {}m", p, secs / 60)
            } else {
                format!("{}%", p)
            };
            quotas.insert(key.to_lowercase(), (p, detail));
        }
    };

    if let Some(obj) = val.as_object() {
        for section in ["models", "quotas", "buckets"] {
            if let Some(map) = obj.get(section).and_then(|v| v.as_object()) {
                for (k, v) in map {
                    inspect_bucket(k, v);
                }
            } else if let Some(arr) = obj.get(section).and_then(|v| v.as_array()) {
                for item in arr {
                    let k = item["model"]
                        .as_str()
                        .or_else(|| item["id"].as_str())
                        .or_else(|| item["name"].as_str())
                        .unwrap_or("default");
                    inspect_bucket(k, item);
                }
            }
        }
        inspect_bucket("default", &val);
    }
    quotas
}

fn fetch_agy_models_and_usage(agy_bin: &Path) -> Result<Vec<ModelSpec>, String> {
    let out = std::process::Command::new(agy_bin)
        .arg("models")
        .output()
        .map_err(|e| format!("Failed to run agy models: {}", e))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("agy models failed: {}", err.lines().next().unwrap_or("")));
    }

    let usage_out = std::process::Command::new(agy_bin)
        .args(["usage", "--json"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    let quotas = parse_agy_usage_json(&usage_out);
    let atom_limits = read_atom_limits_map();

    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut specs = Vec::new();
    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("Available")
            || trimmed.starts_with("---")
            || trimmed.starts_with("ID")
        {
            continue;
        }
        let cleaned = trimmed.trim_start_matches(['*', '-', '•', ' ']);
        let parts: Vec<&str> = cleaned.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }
        let id = parts[0].trim_matches(|c| c == ',' || c == ':').to_string();
        if id.len() < 3 || id.eq_ignore_ascii_case("model") {
            continue;
        }
        let display = if parts.len() > 1 {
            cleaned.to_string()
        } else {
            id.clone()
        };
        let norm_key = id.to_lowercase();
        let (mut quota_pct, mut quota_detail) = quotas
            .get(&norm_key)
            .or_else(|| quotas.get("default"))
            .cloned()
            .map(|(p, d)| (Some(p), d))
            .unwrap_or((None, "active".into()));

        if let Some((true, _)) = atom_limits.get(&norm_key) {
            quota_pct = Some(0);
            quota_detail = "0% (rate limited)".into();
        }

        specs.push(ModelSpec {
            short_name: short_model_name(&id),
            display_name: display,
            quota_pct,
            quota_detail,
            tier: "Antigravity account model".into(),
            variant: variant_for_model_id(&id),
            id,
        });
    }

    if specs.is_empty() {
        return Err("agy models returned no parseable models".into());
    }
    Ok(specs)
}

pub fn sync_models_and_limits(
    cfg: &ProviderConfig,
    agy_bin: Option<&Path>,
) -> (Vec<ModelSpec>, String) {
    let mut synced = Vec::new();
    let mut notes = Vec::new();
    let atom_limits = read_atom_limits_map();

    // 1. Check active OpenAI / llama-server / Ollama endpoint
    match resolve_backend(cfg, agy_bin) {
        ResolvedBackend::OpenAi {
            base_url,
            api_key,
            label,
            ..
        } => {
            let url = format!("{}/models", base_url.trim_end_matches('/'));
            let mut req = ureq::get(&url).timeout(Duration::from_secs(3));
            if !api_key.is_empty() {
                req = req.set("Authorization", &format!("Bearer {}", api_key));
            }
            if let Ok(resp) = req.call()
                && let Ok(val) = resp.into_json::<Value>()
                && let Some(data) = val["data"].as_array()
            {
                for item in data.iter().take(20) {
                    if let Some(id) = item["id"].as_str() {
                        synced.push(ModelSpec {
                            id: id.to_string(),
                            display_name: id.to_string(),
                            short_name: short_model_name(id),
                            quota_pct: None,
                            quota_detail: "local · ∞".into(),
                            tier: format!("Live from {}", label),
                            variant: variant_for_model_id(id),
                        });
                    }
                }
                if !synced.is_empty() {
                    notes.push(format!("{} ({} models)", label, synced.len()));
                }
            }
        }
        ResolvedBackend::Gemini { api_key, .. } => {
            let url = format!(
                "https://generativelanguage.googleapis.com/v1beta/models?key={}",
                api_key
            );
            if let Ok(resp) = ureq::get(&url).timeout(Duration::from_secs(4)).call()
                && let Ok(val) = resp.into_json::<Value>()
                && let Some(arr) = val["models"].as_array()
            {
                for item in arr {
                    let supports_gen = item["supportedGenerationMethods"]
                        .as_array()
                        .map(|m| m.iter().any(|x| x.as_str() == Some("generateContent")))
                        .unwrap_or(false);
                    if !supports_gen {
                        continue;
                    }
                    if let Some(raw_name) = item["name"].as_str() {
                        let id = raw_name.strip_prefix("models/").unwrap_or(raw_name).to_string();
                        let display = item["displayName"].as_str().unwrap_or(&id).to_string();
                        synced.push(ModelSpec {
                            short_name: short_model_name(&id),
                            display_name: display,
                            quota_pct: None,
                            quota_detail: "Gemini API".into(),
                            tier: "Live Gemini API".into(),
                            variant: variant_for_model_id(&id),
                            id,
                        });
                    }
                }
                if !synced.is_empty() {
                    notes.push(format!("Gemini API ({} models)", synced.len()));
                }
            }
        }
        _ => {}
    }

    // 2. Also query `agy models` + `agy usage --json` when available
    if let Some(bin) = agy_bin {
        match fetch_agy_models_and_usage(bin) {
            Ok(agy_specs) => {
                notes.push(format!("agy ({} models)", agy_specs.len()));
                for sp in agy_specs {
                    if !synced.iter().any(|s| s.id == sp.id) {
                        synced.push(sp);
                    }
                }
            }
            Err(e) => {
                notes.push(e);
            }
        }
    }

    if synced.is_empty() {
        synced = ModelSpec::defaults();
        // Overlay real hook limits.json onto fallback list if any
        for sp in &mut synced {
            if let Some((true, _)) = atom_limits.get(&sp.id.to_lowercase()) {
                sp.quota_pct = Some(0);
                sp.quota_detail = "0% (rate limited)".into();
            }
        }
        if notes.is_empty() {
            notes.push("No live model endpoint reachable; using fallback list".into());
        }
    } else {
        synced.push(ModelSpec {
            id: "quota-exhausted-demo".into(),
            display_name: "Quota Sleep Test (0% Demo)".into(),
            short_name: "Sleep 0%".into(),
            quota_pct: Some(0),
            quota_detail: "0%".into(),
            tier: "Quota Sleep Demo (Atom Zzz)".into(),
            variant: TintMode::Sleep,
        });
    }

    (synced, notes.join(" · "))
}
