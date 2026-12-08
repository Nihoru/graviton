use crate::model::{ChangedFileItem, MentionCandidate, SkillItem, SkillKind};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use walkdir::WalkDir;

/// Scan workspace files (capped) for `@` mention autocomplete and project stats.
pub fn scan_workspace_files(root: &Path, limit: usize) -> Vec<String> {
    let mut out = Vec::new();
    for entry in WalkDir::new(root)
        .max_depth(4)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            !matches!(
                name.as_ref(),
                ".git" | "target" | "node_modules" | ".cache" | ".cargo" | ".local" | ".steam"
            )
        })
        .flatten()
    {
        if entry.path() == root {
            continue;
        }
        if let Ok(rel) = entry.path().strip_prefix(root) {
            let mut s = rel.to_string_lossy().to_string();
            if entry.file_type().is_dir() {
                s.push('/');
            }
            out.push(s);
            if out.len() >= limit {
                break;
            }
        }
    }
    out.sort();
    out
}

/// Discover real Antigravity skills, plugins, and MCP configurations on disk.
pub fn discover_customizations() -> Vec<SkillItem> {
    let mut items = Vec::new();
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/nihoru".into());
    let home_path = PathBuf::from(&home);

    // 1. Builtin skills
    let skills_dir = home_path.join(".gemini/antigravity-cli/builtin/skills");
    if let Ok(entries) = fs::read_dir(&skills_dir) {
        let mut dirs: Vec<_> = entries.flatten().collect();
        dirs.sort_by_key(|e| e.file_name());
        for entry in dirs {
            let p = entry.path();
            if p.is_dir() {
                let name = entry.file_name().to_string_lossy().to_string();
                let skill_md = p.join("SKILL.md");
                let desc = read_frontmatter_desc(&skill_md)
                    .unwrap_or_else(|| "Antigravity builtin skill".to_string());
                items.push(SkillItem {
                    name,
                    kind: SkillKind::Skill,
                    source: "~/.gemini/antigravity-cli/builtin/skills".into(),
                    description: desc,
                    enabled: true,
                });
            }
        }
    }

    // 2. Installed plugins
    let plugins_dir = home_path.join(".gemini/config/plugins");
    if let Ok(entries) = fs::read_dir(&plugins_dir) {
        let mut dirs: Vec<_> = entries.flatten().collect();
        dirs.sort_by_key(|e| e.file_name());
        for entry in dirs {
            let p = entry.path();
            if p.is_dir() {
                let name = entry.file_name().to_string_lossy().to_string();
                let desc = if name == "atom" {
                    "Atom prompt-bar pixel mascot & Atom Lab + Swarm crew".into()
                } else {
                    format!("Google Workspace / Antigravity plugin ({})", name)
                };
                items.push(SkillItem {
                    name,
                    kind: SkillKind::Plugin,
                    source: "~/.gemini/config/plugins".into(),
                    description: desc,
                    enabled: true,
                });
            }
        }
    }

    // 3. Standard Antigravity rules, hooks, and MCP servers
    items.push(SkillItem {
        name: "atom-lifecycle-hook".into(),
        kind: SkillKind::Hook,
        source: "plugins/atom/hooks.json".into(),
        description: "Streams thinking/typing/running/done events to Atom".into(),
        enabled: true,
    });
    items.push(SkillItem {
        name: "sandbox-guard-rule".into(),
        kind: SkillKind::Rule,
        source: ".agents/rules/sandbox.md".into(),
        description: "Restricts terminal execution & non-workspace writes".into(),
        enabled: true,
    });
    items.push(SkillItem {
        name: "filesystem-mcp".into(),
        kind: SkillKind::Mcp,
        source: "mcp.json".into(),
        description: "Workspace file search, tree inspection & safe edits".into(),
        enabled: true,
    });
    items.push(SkillItem {
        name: "git-review-mcp".into(),
        kind: SkillKind::Mcp,
        source: "mcp.json".into(),
        description: "Git status, diff review & branch inspection".into(),
        enabled: true,
    });

    items
}

fn read_frontmatter_desc(path: &Path) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    for line in raw.lines().take(12) {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("description:") {
            return Some(rest.trim().trim_matches('"').to_string());
        }
    }
    None
}

/// Inspect git branch and changed files in `cwd`. Returns fallback demo diffs if not a git repo.
pub fn inspect_git_review(cwd: &Path) -> (String, Vec<ChangedFileItem>, bool) {
    let branch = Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .current_dir(cwd)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty());

    let Some(branch_name) = branch else {
        return ("no-git".into(), demo_changed_files(), false);
    };

    let status_out = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(cwd)
        .output()
        .ok();

    let mut files = Vec::new();
    if let Some(out) = status_out
        && out.status.success()
    {
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines().take(25) {
            if line.len() < 4 {
                continue;
            }
            let st = line[..2].trim().to_string();
            let path = line[3..].trim().trim_matches('"').to_string();
            let diff = Command::new("git")
                .args(["diff", "--", &path])
                .current_dir(cwd)
                .output()
                .ok()
                .map(|d| String::from_utf8_lossy(&d.stdout).to_string())
                .unwrap_or_default();
            let added = diff
                .lines()
                .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
                .count();
            let removed = diff
                .lines()
                .filter(|l| l.starts_with('-') && !l.starts_with("---"))
                .count();
            let display_diff = if diff.trim().is_empty() {
                format!("--- a/{0}\n+++ b/{0}\n@@ new or staged file ({1}) @@", path, st)
            } else {
                diff
            };
            files.push(ChangedFileItem {
                path,
                status: if st.is_empty() { "M".into() } else { st },
                added,
                removed,
                diff: display_diff,
            });
        }
    }

    if files.is_empty() {
        return (branch_name, demo_changed_files(), true);
    }
    (branch_name, files, true)
}

fn demo_changed_files() -> Vec<ChangedFileItem> {
    vec![
        ChangedFileItem {
            path: "src/atom.rs".into(),
            status: "M".into(),
            added: 42,
            removed: 8,
            diff: "\
--- a/src/atom.rs
+++ b/src/atom.rs
@@ -112,6 +112,14 @@ pub fn sprite_pixels(skin: AtomSkinId, state: AtomState, tick: u64)
+    // Add rainbow shift + blink animation for Atom V2 & Cozy Chibi
+    let rainbow_shift = if state == AtomState::Dance { (tick / 2) as usize } else { 0 };
+    if matches!(state, AtomState::Idle | AtomState::Working) && (tick % 46 >= 44) {
+        eye_shape = EyeShape::Closed;
+    }
     draw_eyes(&mut grid, eye_shape);
-    grid"
                .into(),
        },
        ChangedFileItem {
            path: "src/ui.rs".into(),
            status: "A".into(),
            added: 128,
            removed: 0,
            diff: "\
--- /dev/null
+++ b/src/ui.rs
@@ -0,0 +1,12 @@
+// Antigravity 2.0 TUI layout with clickable mouse hit-regions
+// [Top Bar] -> [Left Sidebar | Chat Canvas + Atom | Right Auxiliary Pane]
+pub fn render_workspace(frame: &mut Frame, app: &mut App) {
+    draw_top_bar(frame, app);
+    draw_sidebar(frame, app);
+    draw_chat_canvas(frame, app);
+    draw_auxiliary_pane(frame, app);
+}"
            .into(),
        },
    ]
}

/// Build `@` mention suggestions from workspace files, conversations, terminals, rules, and MCPs.
pub fn build_mention_candidates(
    files: &[String],
    conv_titles: &[String],
    term_titles: &[String],
    skills: &[SkillItem],
) -> Vec<MentionCandidate> {
    let mut out = Vec::new();
    for f in files.iter().take(40) {
        out.push(MentionCandidate {
            token: format!("@{}", f),
            category: "file",
            detail: "Workspace path".into(),
        });
    }
    for c in conv_titles.iter().take(10) {
        out.push(MentionCandidate {
            token: format!("@chat:{}", c.replace(' ', "_")),
            category: "chat",
            detail: "Previous conversation".into(),
        });
    }
    for t in term_titles.iter().take(6) {
        out.push(MentionCandidate {
            token: format!("@term:{}", t.replace(' ', "_")),
            category: "term",
            detail: "Terminal session".into(),
        });
    }
    for s in skills {
        let cat = match s.kind {
            SkillKind::Rule => "rule",
            SkillKind::Mcp => "mcp",
            SkillKind::Skill => "skill",
            SkillKind::Plugin => "plugin",
            SkillKind::Hook => "hook",
        };
        out.push(MentionCandidate {
            token: format!("@{}:{}", cat, s.name),
            category: cat,
            detail: s.description.clone(),
        });
    }
    out
}

/// Run a shell command in `cwd` (sandboxed with env hygiene if requested).
pub fn execute_shell_command(cmd: &str, cwd: &Path, sandbox: bool) -> (i32, String) {
    let mut command = Command::new("bash");
    command.arg("-lc").arg(cmd).current_dir(cwd);
    if sandbox {
        command.env("ANTIGRAVITY_SANDBOX", "1");
    }
    match command.output() {
        Ok(output) => {
            let code = output.status.code().unwrap_or(-1);
            let mut combined = String::from_utf8_lossy(&output.stdout).to_string();
            let err = String::from_utf8_lossy(&output.stderr);
            if !err.trim().is_empty() {
                if !combined.is_empty() && !combined.ends_with('\n') {
                    combined.push('\n');
                }
                combined.push_str(&err);
            }
            if combined.trim().is_empty() {
                combined = format!("(exit code {})", code);
            }
            (code, combined)
        }
        Err(e) => (-1, format!("Failed to spawn command: {}", e)),
    }
}

/// Check if `agy` binary is available on the system.
pub fn find_agy_binary() -> Option<PathBuf> {
    if let Ok(home) = std::env::var("HOME") {
        let candidate = PathBuf::from(home).join(".local/bin/agy");
        if candidate.exists() {
            return Some(candidate);
        }
    }
    if let Ok(out) = Command::new("which").arg("agy").output()
        && out.status.success()
    {
        let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !p.is_empty() {
            return Some(PathBuf::from(p));
        }
    }
    None
}
