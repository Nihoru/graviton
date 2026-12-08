use crate::agent::ProviderKind;
use crate::app::{App, ClickAction, ComposerPopup, HitRegion, ModalKind};
use crate::atom::{AtomAlign, AtomState, inline_atom_spans, render_mini_atom, sprite_lines};
use crate::model::*;
use crate::theme::BEANIE_RAINBOW;
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap};

fn hit(app: &mut App, rect: Rect, action: ClickAction) {
    if rect.width > 0 && rect.height > 0 {
        app.hit_regions.push(HitRegion { rect, action });
    }
}

pub fn render(frame: &mut Frame, app: &mut App) {
    let t = app.theme;
    app.hit_regions.clear();
    let area = frame.area();

    // Fill deep Atom midnight canvas
    frame.render_widget(Block::default().style(Style::default().bg(t.bg_deep)), area);

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Top command bar
            Constraint::Min(10),   // Main 3-column workspace
            Constraint::Length(1), // Bottom status bar
        ])
        .split(area);

    render_top_bar(frame, app, root[0]);
    render_workspace(frame, app, root[1]);
    render_bottom_bar(frame, app, root[2]);

    // Floating popups / modals (rendered last -> highest z-order for mouse hit-testing)
    render_modal(frame, app, area);
}

fn render_top_bar(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let block = Block::default()
        .borders(Borders::BOTTOM)
        .border_style(Style::default().fg(t.border_subtle))
        .style(Style::default().bg(t.bg_panel));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut x = inner.x + 1;
    let y = inner.y;
    if inner.height == 0 {
        return;
    }

    // Brand header dots (greyscale in monochrome, pastel otherwise)
    let is_mono = app.active_theme_entry().id == "monochrome";
    let mut brand_spans = Vec::new();
    for (idx, c) in BEANIE_RAINBOW.iter().take(4).enumerate() {
        let dot_col = if is_mono {
            match idx {
                0 => t.text_muted,
                1 => t.carbon_silver,
                2 => t.text_secondary,
                _ => t.text_primary,
            }
        } else {
            *c
        };
        brand_spans.push(Span::styled("•", Style::default().fg(dot_col)));
    }
    brand_spans.push(Span::styled(
        " GRAVITON ",
        Style::default()
            .fg(t.text_primary)
            .add_modifier(Modifier::BOLD),
    ));
    brand_spans.push(Span::styled(
        "[Atom]",
        Style::default()
            .fg(t.atom_cyan)
            .bg(t.bg_elevated)
            .add_modifier(Modifier::BOLD),
    ));
    let brand_w = 21u16.min(inner.width.saturating_sub(2));
    frame.render_widget(
        Paragraph::new(Line::from(brand_spans)),
        Rect::new(x, y, brand_w, 1),
    );
    x += brand_w + 1;

    let mode_label = format!("Mode:{}", app.active_conv().mode.label());
    let model = app.active_model().clone();
    let quota_color = match model.quota_pct {
        Some(0) => t.error,
        Some(p) if p < 30 => t.warning,
        _ => t.atom_cyan,
    };
    let model_label = format!("{} · {}", model.short_name, model.quota_badge());
    let provider_label = format!("API:{}", app.provider.kind.short_label());
    let is_split = app.split_chat;
    let theme_label = format!("Theme:{}", app.active_theme_entry().name);
    let show_side = app.show_sidebar;
    let show_aux = app.show_aux;

    // Subtle dark elevated pills instead of glaring solid bright blocks
    let mut draw_pill = |label: String, fg: Color, bg: Color, action: ClickAction| {
        let w = (label.chars().count() as u16) + 2;
        if x + w >= inner.x + inner.width {
            return;
        }
        let r = Rect::new(x, y, w, 1);
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!(" {} ", label),
                Style::default().fg(fg).bg(bg),
            ))),
            r,
        );
        hit(app, r, action);
        x += w + 1;
    };

    draw_pill(mode_label, t.hydrogen_mint, t.bg_elevated, ClickAction::CycleMode);
    draw_pill(model_label, quota_color, t.bg_elevated, ClickAction::OpenModelPicker);
    draw_pill(
        provider_label,
        t.atom_cyan,
        t.bg_elevated,
        ClickAction::OpenProviderConfig,
    );
    draw_pill(
        if is_split { "Split:ON" } else { "Split" }.into(),
        if is_split { t.orchestrator_gold } else { t.text_secondary },
        t.bg_elevated,
        ClickAction::ToggleSplit,
    );
    draw_pill("Atom Lab".into(), t.purple, t.bg_elevated, ClickAction::OpenAtomLab);
    draw_pill(theme_label, t.text_secondary, t.bg_elevated, ClickAction::OpenThemePicker);
    draw_pill("Cmd ^K".into(), t.text_secondary, t.bg_elevated, ClickAction::OpenCommandPalette);
    draw_pill(
        if show_side { "◀Side" } else { "▶Side" }.into(),
        t.text_secondary,
        t.bg_elevated,
        ClickAction::ToggleSidebar,
    );
    draw_pill(
        if show_aux { "Aux▶" } else { "Aux◀" }.into(),
        t.text_secondary,
        t.bg_elevated,
        ClickAction::ToggleAux,
    );
    draw_pill("?".into(), t.atom_cyan, t.bg_elevated, ClickAction::OpenHelp);

    // Second row inside top bar: breadcrumb + active project + quick hint
    if inner.height >= 2 {
        let proj = app.active_project();
        let conv = app.active_conv();
        let row2 = Line::from(vec![
            Span::styled(" Project: ", Style::default().fg(t.text_muted)),
            Span::styled(&proj.name, Style::default().fg(t.atom_cyan).add_modifier(Modifier::BOLD)),
            Span::styled(format!(" ({}) ", proj.branch), Style::default().fg(t.hydrogen_mint)),
            Span::styled("· Chat: ", Style::default().fg(t.text_muted)),
            Span::styled(&conv.title, Style::default().fg(t.text_primary)),
            Span::styled(
                format!(" · Skin: {} ", app.skin.name()),
                Style::default().fg(t.purple),
            ),
        ]);
        frame.render_widget(
            Paragraph::new(row2),
            Rect::new(inner.x, inner.y + 1, inner.width, 1),
        );
    }
}

fn render_workspace(frame: &mut Frame, app: &mut App, area: Rect) {
    let mut constraints = Vec::new();
    if app.show_sidebar {
        constraints.push(Constraint::Length(31));
    }
    constraints.push(Constraint::Min(36));
    if app.show_aux {
        constraints.push(Constraint::Length(38));
    }

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(constraints)
        .split(area);

    let mut idx = 0;
    if app.show_sidebar {
        app.sidebar_rect = cols[idx];
        render_sidebar(frame, app, cols[idx]);
        idx += 1;
    } else {
        app.sidebar_rect = Rect::default();
    }

    app.chat_rect = cols[idx];
    render_center_canvas(frame, app, cols[idx]);
    idx += 1;

    if app.show_aux {
        app.aux_rect = cols[idx];
        render_aux_pane(frame, app, cols[idx]);
    } else {
        app.aux_rect = Rect::default();
    }
}

fn render_sidebar(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let focused = app.focus == FocusPane::Sidebar;
    let block = Block::default()
        .title(Span::styled(
            format!(" {} ", app.sidebar_section.title()),
            t.title_style(focused),
        ))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(t.border_style(focused))
        .style(Style::default().bg(t.bg_panel));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.height < 4 || inner.width < 10 {
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // New conversation button
            Constraint::Length(2), // 5 section tabs
            Constraint::Min(1),    // Section content
        ])
        .split(inner);

    // [+ New Conversation] button (calm elevated accent)
    let new_btn = chunks[0];
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            " + New Conversation  (Ctrl+N) ",
            Style::default()
                .fg(t.atom_cyan)
                .bg(t.bg_elevated)
                .add_modifier(Modifier::BOLD),
        ))),
        new_btn,
    );
    hit(app, new_btn, ClickAction::NewConversation);

    // 5 section tabs
    let tab_row = Rect::new(chunks[1].x, chunks[1].y, chunks[1].width, 1);
    let mut tx = tab_row.x;
    for sec in SidebarSection::ALL {
        let active = sec == app.sidebar_section;
        let lbl = sec.label();
        let w = (lbl.len() as u16) + 1;
        if tx + w > tab_row.x + tab_row.width {
            break;
        }
        let r = Rect::new(tx, tab_row.y, w, 1);
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!("{} ", lbl),
                if active {
                    Style::default()
                        .fg(t.atom_cyan)
                        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
                } else {
                    Style::default().fg(t.text_muted)
                },
            ))),
            r,
        );
        hit(app, r, ClickAction::SelectSidebarSection(sec));
        tx += w;
    }

    let body = chunks[2];
    match app.sidebar_section {
        SidebarSection::Conversations => render_sidebar_conversations(frame, app, body),
        SidebarSection::Projects => render_sidebar_projects(frame, app, body),
        SidebarSection::Automations => render_sidebar_automations(frame, app, body),
        SidebarSection::Skills => render_sidebar_skills(frame, app, body),
        SidebarSection::Settings => render_sidebar_settings(frame, app, body),
    }
}

fn render_sidebar_conversations(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let mut y = area.y;
    for i in 0..app.conversations.len() {
        if y + 2 > area.y + area.height {
            break;
        }
        let active = i == app.active_conv;
        let conv = &app.conversations[i];
        let row_rect = Rect::new(area.x, y, area.width, 2);
        let bg = if active { t.bg_selected } else { t.bg_panel };
        frame.render_widget(Block::default().style(Style::default().bg(bg)), row_rect);

        let pin = if conv.pinned { "★ " } else { "  " };
        let title_line = Line::from(vec![
            Span::styled(pin, Style::default().fg(t.orchestrator_gold)),
            Span::styled("● ", Style::default().fg(conv.status_badge.label_color())),
            Span::styled(
                conv.title.clone(),
                Style::default()
                    .fg(if active { t.text_primary } else { t.text_secondary })
                    .add_modifier(if active { Modifier::BOLD } else { Modifier::empty() }),
            ),
        ]);
        let sub_line = Line::from(Span::styled(
            format!("   {} · {} · {} msgs", conv.project_name, conv.mode.label(), conv.messages.len()),
            Style::default().fg(t.text_muted),
        ));
        frame.render_widget(Paragraph::new(title_line), Rect::new(area.x, y, area.width, 1));
        frame.render_widget(Paragraph::new(sub_line), Rect::new(area.x, y + 1, area.width, 1));

        // Pin toggle hit box on star, rest selects conversation
        hit(app, Rect::new(area.x, y, 2, 1), ClickAction::PinConversation(i));
        hit(app, Rect::new(area.x + 2, y, area.width.saturating_sub(2), 2), ClickAction::SelectConversation(i));
        y += 3;
    }
}

fn render_sidebar_projects(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let mut y = area.y;
    let add_rect = Rect::new(area.x, y, area.width, 1);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            " [+ Open Workspace Folder] ",
            Style::default().fg(t.hydrogen_mint).add_modifier(Modifier::BOLD),
        ))),
        add_rect,
    );
    hit(app, add_rect, ClickAction::OpenNewProjectModal);
    y += 2;

    for i in 0..app.projects.len() {
        if y + 2 > area.y + area.height {
            break;
        }
        let p = &app.projects[i];
        let bg = if p.active { t.bg_selected } else { t.bg_panel };
        let r = Rect::new(area.x, y, area.width, 2);
        frame.render_widget(Block::default().style(Style::default().bg(bg)), r);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(if p.active { "▸ " } else { "  " }, Style::default().fg(t.atom_cyan)),
                Span::styled(
                    p.name.clone(),
                    Style::default().fg(t.text_primary).add_modifier(Modifier::BOLD),
                ),
            ])),
            Rect::new(area.x, y, area.width, 1),
        );
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!("  {} · {} files", p.branch, p.file_count),
                Style::default().fg(t.text_muted),
            ))),
            Rect::new(area.x, y + 1, area.width, 1),
        );
        hit(app, r, ClickAction::SelectProject(i));
        y += 3;
    }
}

fn render_sidebar_automations(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let mut y = area.y;
    let add_rect = Rect::new(area.x, y, area.width, 1);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            " [+ New Scheduled Task] ",
            Style::default().fg(t.hydrogen_mint).add_modifier(Modifier::BOLD),
        ))),
        add_rect,
    );
    hit(app, add_rect, ClickAction::OpenNewAutomationModal);
    y += 2;

    for i in 0..app.automations.len() {
        if y + 3 > area.y + area.height {
            break;
        }
        let a = &app.automations[i];
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                a.name.clone(),
                Style::default().fg(t.text_primary).add_modifier(Modifier::BOLD),
            ))),
            Rect::new(area.x, y, area.width, 1),
        );
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!("{} · {}", a.schedule, a.next_run),
                Style::default().fg(t.text_muted),
            ))),
            Rect::new(area.x, y + 1, area.width, 1),
        );
        let toggle_r = Rect::new(area.x, y + 2, 8, 1);
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                if a.enabled { "[ ON  ]" } else { "[ OFF ]" },
                Style::default().fg(if a.enabled { t.success } else { t.text_muted }),
            ))),
            toggle_r,
        );
        hit(app, toggle_r, ClickAction::ToggleAutomation(i));

        let run_r = Rect::new(area.x + 9, y + 2, 9, 1);
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "[▶ Run]",
                Style::default().fg(t.atom_cyan).add_modifier(Modifier::BOLD),
            ))),
            run_r,
        );
        hit(app, run_r, ClickAction::RunAutomationNow(i));
        y += 4;
    }
}

fn render_sidebar_skills(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let mut y = area.y;
    for i in 0..app.skills.len() {
        if y + 2 > area.y + area.height {
            break;
        }
        let sk = &app.skills[i];
        let tag_col = match sk.kind {
            SkillKind::Skill => t.atom_cyan,
            SkillKind::Plugin => t.purple,
            SkillKind::Rule => t.warning,
            SkillKind::Hook => t.hydrogen_mint,
            SkillKind::Mcp => t.neon_pink,
        };
        let row_r = Rect::new(area.x, y, area.width, 2);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    if sk.enabled { "[✓] " } else { "[ ] " },
                    Style::default().fg(if sk.enabled { t.success } else { t.text_muted }),
                ),
                Span::styled(format!("{} ", sk.kind.tag()), Style::default().fg(tag_col).add_modifier(Modifier::BOLD)),
                Span::styled(sk.name.clone(), Style::default().fg(t.text_primary)),
            ])),
            Rect::new(area.x, y, area.width, 1),
        );
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!("    {}", sk.description),
                Style::default().fg(t.text_muted),
            ))),
            Rect::new(area.x, y + 1, area.width, 1),
        );
        hit(app, row_r, ClickAction::ToggleSkill(i));
        y += 2;
    }
}

fn render_sidebar_settings(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let mut y = area.y;
    if area.height < 4 {
        return;
    }

    // Scope switcher: Global vs Project Override
    let g_rect = Rect::new(area.x, y, 10, 1);
    let p_rect = Rect::new(area.x + 11, y, 16, 1);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "[ Global ]",
            Style::default()
                .fg(if !app.settings_project_scope { t.atom_cyan } else { t.text_muted })
                .add_modifier(Modifier::BOLD),
        ))),
        g_rect,
    );
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "[ Project Ovr ]",
            Style::default()
                .fg(if app.settings_project_scope { t.atom_cyan } else { t.text_muted })
                .add_modifier(Modifier::BOLD),
        ))),
        p_rect,
    );
    hit(app, g_rect, ClickAction::ToggleSettingsScope(false));
    hit(app, p_rect, ClickAction::ToggleSettingsScope(true));
    y += 2;

    let rows: Vec<(String, String, ClickAction)> = if !app.settings_project_scope {
        let gs = &app.global_settings;
        vec![
            ("Tool Policy".into(), gs.tool_policy.label().into(), ClickAction::CycleToolPolicy),
            ("Sandbox".into(), bool_lbl(gs.terminal_sandbox), ClickAction::ToggleSandbox),
            ("Non-WS File".into(), gs.non_workspace_access.label().into(), ClickAction::CycleNonWorkspaceAccess),
            ("Internet".into(), gs.internet_access.label().into(), ClickAction::CycleInternetAccess),
            ("Notify".into(), bool_lbl(gs.notifications), ClickAction::ToggleNotifications),
            ("Wide Chat".into(), bool_lbl(gs.wide_conversation), ClickAction::ToggleWideConv),
            ("Keep Awake".into(), bool_lbl(gs.keep_awake), ClickAction::ToggleKeepAwake),
            ("Theme".into(), app.active_theme_entry().name.clone(), ClickAction::CycleTheme),
        ]
    } else {
        let ps = &app.active_project().settings;
        vec![
            ("Override".into(), bool_lbl(ps.override_enabled), ClickAction::ToggleProjectOverride),
            ("File Access".into(), ps.file_access.label().into(), ClickAction::CycleProjectFileAccess),
            ("Internet".into(), ps.internet_access.label().into(), ClickAction::CycleProjectInternetAccess),
            ("Sandbox".into(), bool_lbl(ps.sandbox_mode), ClickAction::ToggleProjectSandbox),
            ("Auto-Exec".into(), ps.auto_exec.label().into(), ClickAction::CycleProjectAutoExec),
        ]
    };

    for (label, val, act) in rows {
        if y >= area.y + area.height {
            break;
        }
        let r = Rect::new(area.x, y, area.width, 1);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(format!("{:<12}", label), Style::default().fg(t.text_secondary)),
                Span::styled(val, Style::default().fg(t.atom_cyan).add_modifier(Modifier::BOLD)),
            ])),
            r,
        );
        hit(app, r, act);
        y += 2;
    }
}

fn bool_lbl(v: bool) -> String {
    if v { "ON".into() } else { "OFF".into() }
}

fn render_center_canvas(frame: &mut Frame, app: &mut App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(6),    // Overview + Chat stream (or Split Chat)
            Constraint::Length(10), // Prompt Bar + Live Atom Mascot
        ])
        .split(area);

    if app.split_chat && app.conversations.len() > 1 {
        let panes = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
            .split(chunks[0]);
        render_single_chat_pane(frame, app, app.active_conv, panes[0], true);
        render_single_chat_pane(frame, app, app.secondary_conv, panes[1], false);
    } else {
        render_single_chat_pane(frame, app, app.active_conv, chunks[0], true);
    }

    render_prompt_bar_with_atom(frame, app, chunks[1]);

    // Slash / Mention floating popup anchored right above Prompt Bar
    if app.popup != ComposerPopup::None {
        render_composer_popup(frame, app, chunks[0]);
    }
}

fn render_single_chat_pane(
    frame: &mut Frame,
    app: &mut App,
    conv_idx: usize,
    area: Rect,
    is_primary: bool,
) {
    let t = app.theme;
    let focused = is_primary && app.focus == FocusPane::Chat;
    let conv_title = app
        .conversations
        .get(conv_idx)
        .map(|c| c.title.clone())
        .unwrap_or_default();
    let block = Block::default()
        .title(Span::styled(
            format!(" Chat: {} ", conv_title),
            t.title_style(focused),
        ))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(t.border_style(focused))
        .style(Style::default().bg(t.bg_deep));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.height < 3 {
        return;
    }

    let steps = app
        .conversations
        .get(conv_idx)
        .map(|c| c.steps.clone())
        .unwrap_or_default();
    let overview_h = if !steps.is_empty() {
        if app.show_overview { 3 } else { 1 }
    } else {
        0
    };

    let split = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(overview_h), Constraint::Min(1)])
        .split(inner);

    if overview_h > 0 {
        let ov_rect = split[0];
        let hdr_r = Rect::new(ov_rect.x, ov_rect.y, ov_rect.width, 1);
        let done_cnt = steps.iter().filter(|s| s.status == StepStatus::Done).count();
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    if app.show_overview { "▾ Overview " } else { "▸ Overview " },
                    Style::default().fg(t.atom_cyan).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("({}/{} steps done)", done_cnt, steps.len()),
                    Style::default().fg(t.text_muted),
                ),
            ])),
            hdr_r,
        );
        if is_primary {
            hit(app, hdr_r, ClickAction::ToggleOverview);
        }
        if app.show_overview && ov_rect.height >= 2 {
            let mut spans = Vec::new();
            for s in &steps {
                let (sym, col) = match s.status {
                    StepStatus::Done => ("✓ ", t.success),
                    StepStatus::InProgress => ("◉ ", t.atom_cyan),
                    StepStatus::Pending => ("○ ", t.text_muted),
                    StepStatus::Failed => ("✗ ", t.error),
                };
                spans.push(Span::styled(sym, Style::default().fg(col)));
                spans.push(Span::styled(format!("{}  ", s.title), Style::default().fg(t.text_secondary)));
            }
            frame.render_widget(
                Paragraph::new(Line::from(spans)).wrap(Wrap { trim: true }),
                Rect::new(ov_rect.x, ov_rect.y + 1, ov_rect.width, ov_rect.height - 1),
            );
        }
    }

    // Messages stream
    let msg_area = split[1];
    let Some(conv) = app.conversations.get(conv_idx).cloned() else {
        return;
    };

    // Render from bottom up or compute lines, keeping track of clickable tool/approval cards
    let mut all_lines: Vec<(Line<'static>, Option<ClickAction>)> = Vec::new();
    for (mi, msg) in conv.messages.iter().enumerate() {
        match &msg.kind {
            MessageKind::System => {
                all_lines.push((
                    Line::from(Span::styled(
                        format!("ℹ [system] {}", msg.text),
                        Style::default().fg(t.text_muted),
                    )),
                    None,
                ));
            }
            MessageKind::User => {
                all_lines.push((
                    Line::from(vec![
                        Span::styled("▶ You ", Style::default().fg(t.atom_cyan).add_modifier(Modifier::BOLD)),
                        Span::styled(format!("({})", msg.timestamp), Style::default().fg(t.text_muted)),
                    ]),
                    None,
                ));
                if !msg.attachments.is_empty() {
                    all_lines.push((
                        Line::from(Span::styled(
                            format!("  📎 {}", msg.attachments.join("  ")),
                            Style::default().fg(t.hydrogen_mint),
                        )),
                        None,
                    ));
                }
                for line in msg.text.lines() {
                    all_lines.push((
                        Line::from(Span::styled(
                            format!("  {}", line),
                            Style::default().fg(t.text_primary),
                        )),
                        None,
                    ));
                }
            }
            MessageKind::Assistant => {
                all_lines.push((
                    Line::from(vec![
                        Span::styled("⚛ Atom Agent ", Style::default().fg(t.purple).add_modifier(Modifier::BOLD)),
                        Span::styled(format!("({})", msg.timestamp), Style::default().fg(t.text_muted)),
                    ]),
                    None,
                ));
                for line in msg.text.lines() {
                    let style = if line.starts_with('#') || line.starts_with('[') {
                        Style::default().fg(t.atom_glow).add_modifier(Modifier::BOLD)
                    } else if line.starts_with('•') || line.starts_with('-') {
                        Style::default().fg(t.text_secondary)
                    } else {
                        Style::default().fg(t.text_primary)
                    };
                    all_lines.push((Line::from(Span::styled(format!("  {}", line), style)), None));
                }
            }
            MessageKind::ToolCall {
                tool_name,
                target,
                status,
                expanded,
                output,
            } => {
                let arrow = if *expanded { "▾" } else { "▸" };
                let act = if is_primary {
                    Some(ClickAction::ToggleToolExpand(mi))
                } else {
                    None
                };
                all_lines.push((
                    Line::from(vec![
                        Span::styled(
                            format!("  {} ⚙ {} ", arrow, tool_name),
                            Style::default().fg(t.orchestrator_gold).add_modifier(Modifier::BOLD),
                        ),
                        Span::styled(format!("{} ", target), Style::default().fg(t.text_secondary)),
                        Span::styled(format!("[{}]", status), Style::default().fg(t.success)),
                    ]),
                    act,
                ));
                if *expanded {
                    for l in output.lines().take(6) {
                        all_lines.push((
                            Line::from(Span::styled(
                                format!("      │ {}", l),
                                Style::default().fg(t.text_muted),
                            )),
                            None,
                        ));
                    }
                }
            }
            MessageKind::Approval {
                command,
                reason,
                state,
            } => {
                all_lines.push((
                    Line::from(vec![
                        Span::styled("  ⚠ APPROVAL REQUIRED: ", Style::default().fg(t.warning).add_modifier(Modifier::BOLD)),
                        Span::styled(command.clone(), Style::default().fg(t.text_primary).add_modifier(Modifier::BOLD)),
                    ]),
                    None,
                ));
                all_lines.push((
                    Line::from(Span::styled(format!("    {}", reason), Style::default().fg(t.text_muted))),
                    None,
                ));
                match state {
                    ApprovalState::Pending => {
                        // Rendered with dedicated clickable Approve / Deny line
                        all_lines.push((
                            Line::from(vec![
                                Span::styled(
                                    "    [ ✓ Approve ]",
                                    Style::default().fg(t.success).bg(t.bg_elevated).add_modifier(Modifier::BOLD),
                                ),
                                Span::raw("  "),
                                Span::styled(
                                    " [ ✗ Deny ] ",
                                    Style::default().fg(t.error).bg(t.bg_elevated).add_modifier(Modifier::BOLD),
                                ),
                            ]),
                            if is_primary {
                                Some(ClickAction::ApproveAction(mi, true))
                            } else {
                                None
                            },
                        ));
                    }
                    ApprovalState::Approved => {
                        all_lines.push((
                            Line::from(Span::styled("    ✓ Approved & Executed", Style::default().fg(t.success))),
                            None,
                        ));
                    }
                    ApprovalState::Denied => {
                        all_lines.push((
                            Line::from(Span::styled("    ✗ Denied by user", Style::default().fg(t.error))),
                            None,
                        ));
                    }
                }
            }
        }
        all_lines.push((Line::from(""), None));
    }

    // Wrap estimation / visible window from bottom
    let max_h = msg_area.height as usize;
    let total = all_lines.len();
    let end = total.saturating_sub(conv.scroll_from_bottom.min(total));
    let start = end.saturating_sub(max_h);

    for (row_offset, (line, opt_action)) in all_lines[start..end].iter().enumerate() {
        let r = Rect::new(msg_area.x, msg_area.y + row_offset as u16, msg_area.width, 1);
        frame.render_widget(Paragraph::new(line.clone()), r);
        if let Some(act) = opt_action {
            if let ClickAction::ApproveAction(mi, _) = act {
                // Split into Approve button and Deny button
                let approve_r = Rect::new(msg_area.x + 4, r.y, 13, 1);
                let deny_r = Rect::new(msg_area.x + 19, r.y, 12, 1);
                hit(app, approve_r, ClickAction::ApproveAction(*mi, true));
                hit(app, deny_r, ClickAction::ApproveAction(*mi, false));
            } else {
                hit(app, r, act.clone());
            }
        }
    }
}

fn render_prompt_bar_with_atom(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let focused = app.focus == FocusPane::Composer;
    let block = Block::default()
        .title(Span::styled(
            " Prompt Composer · / Commands · @ Mentions ",
            t.title_style(focused),
        ))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(t.border_style(focused))
        .style(Style::default().bg(t.bg_card));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.height < 5 || inner.width < 26 {
        return;
    }

    // Reserve space for Atom Mascot sprite (18 cols) + Swarm Mini-Atoms if active
    let swarm_w = if app.swarm_crew.is_empty() {
        0u16
    } else {
        (app.swarm_crew.len() as u16) * 9
    };
    let atom_panel_w = (18 + swarm_w).min(inner.width / 2);

    let (atom_area, composer_area) = match app.atom_align {
        AtomAlign::Left => {
            let sp = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Length(atom_panel_w), Constraint::Min(15)])
                .split(inner);
            (sp[0], sp[1])
        }
        AtomAlign::Right => {
            let sp = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Min(15), Constraint::Length(atom_panel_w)])
                .split(inner);
            (sp[1], sp[0])
        }
    };

    // Draw Atom Mascot & status label
    let state = app.current_atom_visual_state();
    let tint = app.current_atom_tint();
    let sprite = sprite_lines(app.skin, state, app.tick, tint, Some(t.bg_card));
    let sprite_rect = Rect::new(
        atom_area.x + 1,
        atom_area.y,
        16.min(atom_area.width.saturating_sub(1)),
        sprite.len().min(atom_area.height.saturating_sub(1) as usize) as u16,
    );
    frame.render_widget(Paragraph::new(sprite), sprite_rect);
    hit(
        app,
        atom_area,
        ClickAction::AtomClick {
            right: false,
            alt: false,
            shift: false,
            col: atom_area.x,
            row: atom_area.y,
        },
    );

    // Draw Swarm mini-Atoms if Swarm active
    if !app.swarm_crew.is_empty() && atom_area.width > 18 {
        let mut mx = atom_area.x + 18;
        let my = atom_area.y + atom_area.height.saturating_sub(4);
        let buf = frame.buffer_mut();
        for mini in &app.swarm_crew {
            if mx + 8 <= atom_area.x + atom_area.width {
                render_mini_atom(
                    buf,
                    Rect::new(mx, my, 8, 3),
                    mini.model_variant,
                    mini.state,
                    app.tick,
                );
                mx += 9;
            }
        }
    }

    // Label under Atom
    if atom_area.height >= 8 {
        let lbl = state.label(app.skin);
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                lbl,
                Style::default()
                    .fg(state.label_color())
                    .add_modifier(Modifier::BOLD),
            ))),
            Rect::new(atom_area.x + 1, atom_area.y + atom_area.height - 1, atom_area.width.saturating_sub(1), 1),
        );
    }

    // Composer area:
    // Row 0: Atom speech bubble + attachments
    // Row 1..h-2: Input text box
    // Row h-1: Quick buttons ([/] [@] [Attach] [Atom Lab] [▶ Send])
    let c_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(2),
            Constraint::Length(1),
        ])
        .split(composer_area);

    let mut top_spans = Vec::new();
    if app.atom_speech_ticks > 0 && !app.atom_speech.is_empty() {
        top_spans.push(Span::styled("💬 ", Style::default().fg(t.atom_cyan)));
        top_spans.push(Span::styled(&app.atom_speech, Style::default().fg(t.atom_glow)));
        top_spans.push(Span::raw("  "));
    }
    for att in &app.pending_attachments {
        top_spans.push(Span::styled(
            format!(" [{}] ", att),
            Style::default().fg(t.hydrogen_mint).bg(t.bg_elevated),
        ));
        top_spans.push(Span::raw(" "));
    }
    frame.render_widget(Paragraph::new(Line::from(top_spans)), c_chunks[0]);

    // Input box
    let input_box = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if focused { t.atom_cyan } else { t.border_subtle }))
        .style(Style::default().bg(t.bg_input));
    let input_inner = input_box.inner(c_chunks[1]);
    frame.render_widget(input_box, c_chunks[1]);
    hit(app, c_chunks[1], ClickAction::FocusPane(FocusPane::Composer));

    if app.input.is_empty() {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "Ask Antigravity anything… (`/plan`, `/swarm`, `@file`, Click Atom to dance!)",
                Style::default().fg(t.text_muted),
            ))),
            input_inner,
        );
    } else {
        frame.render_widget(
            Paragraph::new(app.input.as_str())
                .style(Style::default().fg(t.text_primary))
                .wrap(Wrap { trim: false }),
            input_inner,
        );
    }

    if focused && app.modal == ModalKind::None && input_inner.width > 0 && input_inner.height > 0 {
        let before_cursor = &app.input[..app.cursor_pos.min(app.input.len())];
        let cx = (before_cursor.chars().count() as u16) % input_inner.width;
        let cy = ((before_cursor.chars().count() as u16) / input_inner.width)
            .min(input_inner.height.saturating_sub(1));
        frame.set_cursor_position((input_inner.x + cx, input_inner.y + cy));
    }

    // Bottom composer toolbar
    let bar = c_chunks[2];
    let mut bx = bar.x;
    let mut add_btn = |lbl: &str, fg: Color, bg: Color, act: ClickAction| {
        let w = lbl.chars().count() as u16;
        if bx + w > bar.x + bar.width {
            return;
        }
        let r = Rect::new(bx, bar.y, w, 1);
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                lbl,
                Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD),
            ))),
            r,
        );
        hit(app, r, act);
        bx += w + 1;
    };

    add_btn(" / Cmds ", t.atom_cyan, t.bg_elevated, ClickAction::ToggleComposerSlash);
    add_btn(" @ Mention ", t.hydrogen_mint, t.bg_elevated, ClickAction::ToggleComposerMention);
    add_btn(" + Attach ", t.text_secondary, t.bg_elevated, ClickAction::AttachDemoFile);
    add_btn(" ⚛ Lab ", t.purple, t.bg_elevated, ClickAction::OpenAtomLab);

    let send_lbl = if app.agent_busy {
        " ■ Stop (Esc) "
    } else {
        " ▶ Send (Enter) "
    };
    let send_w = send_lbl.chars().count() as u16;
    if bar.width > send_w {
        let sr = Rect::new(bar.x + bar.width - send_w, bar.y, send_w, 1);
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                send_lbl,
                Style::default()
                    .fg(if app.agent_busy { t.error } else { t.atom_cyan })
                    .bg(t.bg_elevated)
                    .add_modifier(Modifier::BOLD),
            ))),
            sr,
        );
        hit(app, sr, ClickAction::SendOrStop);
    }
}

fn render_composer_popup(frame: &mut Frame, app: &mut App, chat_area: Rect) {
    let t = app.theme;
    let items: Vec<(String, String)> = match app.popup {
        ComposerPopup::Slash => app
            .filtered_slash_commands()
            .into_iter()
            .map(|c| (format!("{} {}", c.cmd, c.args_hint), c.desc.to_string()))
            .collect(),
        ComposerPopup::Mention => app
            .filtered_mentions()
            .into_iter()
            .map(|m| (m.token, format!("[{}] {}", m.category, m.detail)))
            .collect(),
        ComposerPopup::None => vec![],
    };
    if items.is_empty() {
        return;
    }

    let h = (items.len().min(8) as u16) + 2;
    let w = chat_area.width.min(62);
    let rect = Rect::new(
        chat_area.x + 1,
        chat_area.y + chat_area.height.saturating_sub(h),
        w,
        h,
    );
    frame.render_widget(Clear, rect);
    let title = match app.popup {
        ComposerPopup::Slash => " Slash Commands (Enter/Click) ",
        ComposerPopup::Mention => " @ Mentions (Enter/Click) ",
        ComposerPopup::None => "",
    };
    let block = Block::default()
        .title(Span::styled(title, Style::default().fg(t.atom_cyan).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(t.atom_cyan))
        .style(Style::default().bg(t.bg_card));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    for (i, (lhs, rhs)) in items.iter().take(inner.height as usize).enumerate() {
        let r = Rect::new(inner.x, inner.y + i as u16, inner.width, 1);
        let sel = i == app.popup_idx;
        let bg = if sel { t.bg_selected } else { t.bg_card };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{:<20} ", lhs),
                    Style::default().fg(t.atom_cyan).bg(bg).add_modifier(Modifier::BOLD),
                ),
                Span::styled(rhs.clone(), Style::default().fg(t.text_secondary).bg(bg)),
            ])),
            r,
        );
        hit(app, r, ClickAction::SelectPopupItem(i));
    }
}

fn render_aux_pane(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let focused = app.focus == FocusPane::AuxPane;
    let block = Block::default()
        .title(Span::styled(" Auxiliary Pane ", t.title_style(focused)))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(t.border_style(focused))
        .style(Style::default().bg(t.bg_panel));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.height < 4 || inner.width < 12 {
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(2), Constraint::Min(1)])
        .split(inner);

    // 6 clickable tabs
    let mut tx = chunks[0].x;
    for tab in AuxTab::ALL {
        let active = tab == app.aux_tab;
        let lbl = tab.label();
        let w = (lbl.len() as u16) + 1;
        if tx + w > chunks[0].x + chunks[0].width {
            break;
        }
        let r = Rect::new(tx, chunks[0].y, w, 1);
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!("{} ", lbl),
                if active {
                    Style::default()
                        .fg(t.atom_cyan)
                        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
                } else {
                    Style::default().fg(t.text_muted)
                },
            ))),
            r,
        );
        hit(app, r, ClickAction::SelectAuxTab(tab));
        tx += w;
    }

    let body = chunks[1];
    match app.aux_tab {
        AuxTab::Subagents => render_aux_subagents(frame, app, body),
        AuxTab::Tasks => render_aux_tasks(frame, app, body),
        AuxTab::Artifacts => render_aux_artifacts(frame, app, body),
        AuxTab::Review => render_aux_review(frame, app, body),
        AuxTab::Terminals => render_aux_terminals(frame, app, body),
        AuxTab::Swarm => render_aux_swarm(frame, app, body),
    }
}

fn render_aux_subagents(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let mut y = area.y;
    for i in 0..app.subagents.len() {
        if y + 3 > area.y + area.height {
            break;
        }
        let s = &app.subagents[i];
        let vcol = match s.variant {
            crate::atom::TintMode::Hydrogen => t.hydrogen_mint,
            crate::atom::TintMode::Neon => t.neon_pink,
            crate::atom::TintMode::Carbon => t.carbon_silver,
            _ => t.atom_cyan,
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("● ", Style::default().fg(vcol)),
                Span::styled(s.role.clone(), Style::default().fg(t.text_primary).add_modifier(Modifier::BOLD)),
                Span::styled(format!(" [{}]", s.status), Style::default().fg(t.text_muted)),
            ])),
            Rect::new(area.x, y, area.width, 1),
        );
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!("  {} · {}", s.type_name, s.model),
                Style::default().fg(vcol),
            ))),
            Rect::new(area.x, y + 1, area.width, 1),
        );
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!("  {}", s.summary),
                Style::default().fg(t.text_muted),
            ))),
            Rect::new(area.x, y + 2, area.width.saturating_sub(8), 1),
        );
        let kill_r = Rect::new(area.x + area.width.saturating_sub(7), y + 2, 7, 1);
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled("[Kill]", Style::default().fg(t.error)))),
            kill_r,
        );
        hit(app, kill_r, ClickAction::KillSubagent(i));
        y += 4;
    }
}

fn render_aux_tasks(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let mut y = area.y;
    for i in 0..app.tasks.len() {
        if y + 3 > area.y + area.height {
            break;
        }
        let t_status = app.tasks[i].status.clone();
        let t_name = app.tasks[i].name.clone();
        let t_logs: Vec<String> = app.tasks[i].logs.iter().take(2).cloned().collect();
        let scol = if t_status == "running" {
            t.hydrogen_mint
        } else if t_status == "error" {
            t.error
        } else {
            t.success
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(format!("[{}] ", t_status), Style::default().fg(scol).add_modifier(Modifier::BOLD)),
                Span::styled(t_name, Style::default().fg(t.text_primary)),
            ])),
            Rect::new(area.x, y, area.width.saturating_sub(7), 1),
        );
        let stop_r = Rect::new(area.x + area.width.saturating_sub(7), y, 7, 1);
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled("[Stop]", Style::default().fg(t.warning)))),
            stop_r,
        );
        hit(app, stop_r, ClickAction::KillTask(i));
        for (li, log) in t_logs.iter().enumerate() {
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    format!("  {}", log),
                    Style::default().fg(t.text_muted),
                ))),
                Rect::new(area.x, y + 1 + li as u16, area.width, 1),
            );
        }
        y += 4;
    }
}

fn render_aux_artifacts(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let list_h = (app.artifacts.len() as u16).min(5).max(2);
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(list_h + 1), Constraint::Min(3)])
        .split(area);

    for i in 0..app.artifacts.len().min(list_h as usize) {
        let a = &app.artifacts[i];
        let sel = i == app.selected_artifact;
        let r = Rect::new(chunks[0].x, chunks[0].y + i as u16, chunks[0].width, 1);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    if sel { "▸ " } else { "  " },
                    Style::default().fg(t.atom_cyan),
                ),
                Span::styled(
                    format!("[{}] ", a.kind),
                    Style::default().fg(t.purple).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    a.title.clone(),
                    Style::default().fg(if sel { t.text_primary } else { t.text_secondary }),
                ),
            ])),
            r,
        );
        hit(app, r, ClickAction::SelectArtifact(i));
    }

    if let Some(art) = app.artifacts.get(app.selected_artifact) {
        let box_b = Block::default()
            .title(Span::styled(format!(" {} ", art.path), Style::default().fg(t.atom_cyan)))
            .borders(Borders::TOP)
            .border_style(Style::default().fg(t.border_subtle));
        let inner = box_b.inner(chunks[1]);
        frame.render_widget(box_b, chunks[1]);
        frame.render_widget(
            Paragraph::new(art.content.as_str())
                .style(Style::default().fg(t.text_secondary))
                .wrap(Wrap { trim: false }),
            inner,
        );
    }
}

fn render_aux_review(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let list_h = (app.changed_files.len() as u16).min(6).max(2);
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(list_h),
            Constraint::Min(3),
        ])
        .split(area);

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("Branch: ", Style::default().fg(t.text_muted)),
            Span::styled(&app.git_branch, Style::default().fg(t.hydrogen_mint).add_modifier(Modifier::BOLD)),
            Span::styled(
                if app.is_git_repo { " (git)" } else { " (preview)" },
                Style::default().fg(t.text_muted),
            ),
        ])),
        chunks[0],
    );

    for i in 0..app.changed_files.len().min(list_h as usize) {
        let f = &app.changed_files[i];
        let sel = i == app.selected_file;
        let r = Rect::new(chunks[1].x, chunks[1].y + i as u16, chunks[1].width, 1);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(if sel { "▸ " } else { "  " }, Style::default().fg(t.atom_cyan)),
                Span::styled(format!("{} ", f.status), Style::default().fg(t.warning)),
                Span::styled(f.path.clone(), Style::default().fg(t.text_primary)),
                Span::styled(format!(" +{}", f.added), Style::default().fg(t.success)),
                Span::styled(format!(" -{}", f.removed), Style::default().fg(t.error)),
            ])),
            r,
        );
        hit(app, r, ClickAction::SelectChangedFile(i));
    }

    if let Some(f) = app.changed_files.get(app.selected_file) {
        let b = Block::default()
            .borders(Borders::TOP)
            .border_style(Style::default().fg(t.border_subtle));
        let inner = b.inner(chunks[2]);
        frame.render_widget(b, chunks[2]);
        let lines: Vec<Line> = f
            .diff
            .lines()
            .take(inner.height as usize)
            .map(|l| {
                let col = if l.starts_with('+') && !l.starts_with("+++") {
                    t.success
                } else if l.starts_with('-') && !l.starts_with("---") {
                    t.error
                } else if l.starts_with("@@") {
                    t.atom_cyan
                } else {
                    t.text_muted
                };
                Line::from(Span::styled(l.to_string(), Style::default().fg(col)))
            })
            .collect();
        frame.render_widget(Paragraph::new(lines), inner);
    }
}

fn render_aux_terminals(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(3),
            Constraint::Length(3),
        ])
        .split(area);

    if let Some(term) = app.terminals.get(app.active_terminal) {
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("● ", Style::default().fg(if term.running { t.warning } else { t.success })),
                Span::styled(&term.title, Style::default().fg(t.text_primary).add_modifier(Modifier::BOLD)),
            ])),
            chunks[0],
        );

        let max_lines = chunks[1].height as usize;
        let skip = term.lines.len().saturating_sub(max_lines);
        let lines: Vec<Line> = term.lines[skip..]
            .iter()
            .map(|l| {
                let col = if l.starts_with('$') { t.atom_cyan } else { t.text_secondary };
                Line::from(Span::styled(l.clone(), Style::default().fg(col)))
            })
            .collect();
        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), chunks[1]);
    }

    let focused = app.focus == FocusPane::AuxPane && app.aux_tab == AuxTab::Terminals;
    let ib = Block::default()
        .title(Span::styled(" $ Run Shell Command (Enter) ", Style::default().fg(t.hydrogen_mint)))
        .borders(Borders::ALL)
        .border_style(t.border_style(focused))
        .style(Style::default().bg(t.bg_input));
    let inner = ib.inner(chunks[2]);
    frame.render_widget(ib, chunks[2]);
    frame.render_widget(
        Paragraph::new(format!("$ {}", app.terminal_input)).style(Style::default().fg(t.text_primary)),
        inner,
    );
    hit(app, chunks[2], ClickAction::FocusTerminalInput);
}

fn render_aux_swarm(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(52), Constraint::Percentage(48)])
        .split(area);

    // Swarm Message Board
    let b1 = Block::default()
        .title(Span::styled(" Swarm Board ", Style::default().fg(t.orchestrator_gold).add_modifier(Modifier::BOLD)))
        .borders(Borders::BOTTOM)
        .border_style(Style::default().fg(t.border_subtle));
    let i1 = b1.inner(chunks[0]);
    frame.render_widget(b1, chunks[0]);
    let lines: Vec<Line> = app
        .swarm_board
        .iter()
        .rev()
        .take(i1.height as usize)
        .rev()
        .map(|m| {
            Line::from(vec![
                Span::styled(format!("{}→{}: ", m.sender, m.target), Style::default().fg(t.atom_cyan)),
                Span::styled(m.body.clone(), Style::default().fg(t.text_secondary)),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), i1);

    // Sidecar Kanban Widget (click card to advance column!)
    let mut y = chunks[1].y;
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "Sidecar Kanban (click card to move)",
            Style::default().fg(t.purple).add_modifier(Modifier::BOLD),
        ))),
        Rect::new(chunks[1].x, y, chunks[1].width, 1),
    );
    y += 1;
    for i in 0..app.kanban.len() {
        if y >= chunks[1].y + chunks[1].height {
            break;
        }
        let c = &app.kanban[i];
        let col = match c.column {
            "Done" => t.success,
            "In Progress" => t.atom_cyan,
            _ => t.text_muted,
        };
        let r = Rect::new(chunks[1].x, y, chunks[1].width, 1);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(format!("[{}] ", c.column), Style::default().fg(col).add_modifier(Modifier::BOLD)),
                Span::styled(format!("{} ({})", c.title, c.owner), Style::default().fg(t.text_primary)),
            ])),
            r,
        );
        hit(app, r, ClickAction::MoveKanbanCard(i));
        y += 2;
    }
}

fn render_bottom_bar(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let state = app.current_atom_visual_state();
    let mut spans = vec![Span::raw(" ")];
    spans.extend(inline_atom_spans(state, app.tick));
    spans.push(Span::styled(
        format!(" {} ", state.label(app.skin)),
        Style::default().fg(state.label_color()),
    ));
    spans.push(Span::styled("│ ", Style::default().fg(t.border_subtle)));

    if app.status_toast_ticks > 0 && !app.status_toast.is_empty() {
        spans.push(Span::styled(
            &app.status_toast,
            Style::default().fg(t.orchestrator_gold).add_modifier(Modifier::BOLD),
        ));
    } else {
        spans.push(Span::styled(
            "Tab:Focus · ^K:Cmd · ^L:Lab · ^B/F2:Side · ^E/F3:Aux · F1:Help · ^Q:Quit",
            Style::default().fg(t.text_muted),
        ));
    }

    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::default().bg(t.bg_panel)),
        area,
    );
}

fn render_modal(frame: &mut Frame, app: &mut App, area: Rect) {
    match app.modal {
        ModalKind::None => {}
        ModalKind::AtomLab => render_atom_lab_modal(frame, app, area),
        ModalKind::CommandPalette => render_palette_modal(frame, app, area),
        ModalKind::ModelPicker => render_model_picker_modal(frame, app, area),
        ModalKind::ThemePicker => render_theme_picker_modal(frame, app, area),
        ModalKind::ProviderConfig => render_provider_modal(frame, app, area),
        ModalKind::Help => render_help_modal(frame, app, area),
        ModalKind::AtomContextMenu { x, y } => render_atom_context_menu(frame, app, area, x, y),
        ModalKind::NewProject | ModalKind::NewAutomation => render_input_modal(frame, app, area),
    }
}

fn centered_rect(area: Rect, pct_x: u16, pct_y: u16) -> Rect {
    let w = (area.width * pct_x / 100).max(36).min(area.width);
    let h = (area.height * pct_y / 100).max(14).min(area.height);
    Rect::new(
        area.x + (area.width.saturating_sub(w)) / 2,
        area.y + (area.height.saturating_sub(h)) / 2,
        w,
        h,
    )
}

fn render_atom_lab_modal(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let rect = centered_rect(area, 78, 76);
    frame.render_widget(Clear, rect);
    let block = Block::default()
        .title(Span::styled(
            " ⚗ Atom Lab — Skin & Variant Studio (Click card or Enter to Equip · Esc Close) ",
            Style::default().fg(t.atom_cyan).add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(t.atom_cyan))
        .style(Style::default().bg(t.bg_card));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Min(8),
            Constraint::Length(1),
        ])
        .split(inner);

    // Search bar + Close button
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" Search skins: ", Style::default().fg(t.text_muted)),
            Span::styled(
                if app.atom_lab_filter.is_empty() {
                    "(type to filter…)"
                } else {
                    app.atom_lab_filter.as_str()
                },
                Style::default().fg(t.text_primary),
            ),
        ])),
        chunks[0],
    );
    let close_r = Rect::new(chunks[0].x + chunks[0].width.saturating_sub(9), chunks[0].y, 9, 1);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "[ Close ]",
            Style::default().fg(t.error).add_modifier(Modifier::BOLD),
        ))),
        close_r,
    );
    hit(app, close_r, ClickAction::CloseModal);

    let skins = app.filtered_atom_skins();
    let cols_cnt = skins.len().clamp(1, 3) as u16;
    let card_w = (chunks[1].width / cols_cnt).max(20);

    for (idx, sk) in skins.iter().enumerate() {
        let col_i = (idx as u16) % cols_cnt;
        let row_i = (idx as u16) / cols_cnt;
        let card_h = 12u16;
        let cy = chunks[1].y + row_i * card_h;
        if cy + card_h > chunks[1].y + chunks[1].height {
            break;
        }
        let cr = Rect::new(chunks[1].x + col_i * card_w, cy, card_w.saturating_sub(1), card_h);
        let equipped = *sk == app.skin;
        let selected = idx == app.atom_lab_selected;
        let cb = Block::default()
            .title(Span::styled(
                if equipped {
                    format!(" {} [EQUIPPED] ", sk.name())
                } else {
                    format!(" {} ", sk.name())
                },
                Style::default()
                    .fg(if equipped { t.atom_cyan } else { t.text_primary })
                    .add_modifier(Modifier::BOLD),
            ))
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(if equipped {
                t.atom_cyan
            } else if selected {
                t.purple
            } else {
                t.border_subtle
            }))
            .style(Style::default().bg(if equipped { t.bg_selected } else { t.bg_panel }));
        let ci = cb.inner(cr);
        frame.render_widget(cb, cr);

        let sprite = sprite_lines(*sk, AtomState::Dance, app.tick, None, Some(if equipped { t.bg_selected } else { t.bg_panel }));
        let sp_h = sprite.len().min(ci.height.saturating_sub(3) as usize) as u16;
        frame.render_widget(Paragraph::new(sprite), Rect::new(ci.x + 1, ci.y, ci.width.saturating_sub(1), sp_h));
        if ci.height > sp_h + 1 {
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(sk.tagline(), Style::default().fg(t.text_muted)))),
                Rect::new(ci.x + 1, ci.y + sp_h, ci.width.saturating_sub(1), 1),
            );
            let pills: Vec<Span> = sk
                .variants()
                .iter()
                .map(|v| Span::styled(format!("{} ", v), Style::default().fg(t.hydrogen_mint)))
                .collect();
            frame.render_widget(
                Paragraph::new(Line::from(pills)),
                Rect::new(ci.x + 1, ci.y + sp_h + 1, ci.width.saturating_sub(1), 1),
            );
        }

        hit(app, cr, ClickAction::EquipSkin(*sk));
    }

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            " Tip: Right-click Atom for quick menu · Alt+Click to flip sides · Shift+Click to cycle skin ",
            Style::default().fg(t.text_muted),
        ))),
        chunks[2],
    );
}

fn render_palette_modal(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let rect = centered_rect(area, 62, 65);
    frame.render_widget(Clear, rect);
    let block = Block::default()
        .title(Span::styled(
            " Command Palette (Ctrl+K) ",
            Style::default().fg(t.atom_cyan).add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(t.atom_cyan))
        .style(Style::default().bg(t.bg_card));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(2), Constraint::Min(3)])
        .split(inner);

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" > ", Style::default().fg(t.atom_cyan).add_modifier(Modifier::BOLD)),
            Span::styled(
                if app.palette_query.is_empty() {
                    "Type to filter commands…"
                } else {
                    app.palette_query.as_str()
                },
                Style::default().fg(t.text_primary),
            ),
        ])),
        chunks[0],
    );

    let items = app.filtered_palette();
    for (i, (_, cmd)) in items.iter().take(chunks[1].height as usize).enumerate() {
        let sel = i == app.palette_selected;
        let bg = if sel { t.bg_selected } else { t.bg_card };
        let r = Rect::new(chunks[1].x, chunks[1].y + i as u16, chunks[1].width, 1);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!(" [{:<6}] ", cmd.category),
                    Style::default().fg(t.purple).bg(bg),
                ),
                Span::styled(
                    format!("{:<38} ", cmd.title),
                    Style::default().fg(t.text_primary).bg(bg),
                ),
                Span::styled(cmd.shortcut, Style::default().fg(t.atom_cyan).bg(bg)),
            ])),
            r,
        );
        hit(app, r, ClickAction::ExecutePaletteItem(i));
    }
}

fn render_model_picker_modal(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let rect = centered_rect(area, 66, 58);
    frame.render_widget(Clear, rect);
    let block = Block::default()
        .title(Span::styled(
            " Model Selection & Quota (Click/Enter · r to Sync) ",
            Style::default().fg(t.atom_cyan).add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(t.atom_cyan))
        .style(Style::default().bg(t.bg_card));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(4), Constraint::Length(2)])
        .split(inner);

    for i in 0..app.models.len() {
        let y = chunks[0].y + (i as u16) * 2;
        if y + 1 >= chunks[0].y + chunks[0].height {
            break;
        }
        let active = i == app.active_model;
        let bg = if active { t.bg_selected } else { t.bg_card };
        let r = Rect::new(chunks[0].x, y, chunks[0].width, 2);
        frame.render_widget(Block::default().style(Style::default().bg(bg)), r);
        let m_quota = app.models[i].quota_pct;
        let m_badge = app.models[i].quota_badge();
        let m_name = app.models[i].display_name.clone();
        let m_tier = app.models[i].tier.clone();
        let qcol = match m_quota {
            Some(0) => t.error,
            Some(p) if p < 40 => t.warning,
            Some(_) => t.hydrogen_mint,
            None => t.text_secondary,
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(if active { " ▸ " } else { "   " }, Style::default().fg(t.atom_cyan)),
                Span::styled(m_name, Style::default().fg(t.text_primary).add_modifier(Modifier::BOLD)),
                Span::styled(format!("  [{}]", m_badge), Style::default().fg(qcol)),
            ])),
            Rect::new(chunks[0].x, y, chunks[0].width, 1),
        );
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!("     {}", m_tier),
                Style::default().fg(t.text_muted),
            ))),
            Rect::new(chunks[0].x, y + 1, chunks[0].width, 1),
        );
        hit(app, r, ClickAction::SelectModel(i));
    }

    let sync_r = Rect::new(chunks[1].x + 1, chunks[1].y, 26, 1);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "[ ↻ Sync Models & Limits ]",
            Style::default().fg(t.atom_cyan).bg(t.bg_elevated).add_modifier(Modifier::BOLD),
        ))),
        sync_r,
    );
    hit(app, sync_r, ClickAction::RefreshModels);

    let close_r = Rect::new(chunks[1].x + chunks[1].width.saturating_sub(10), chunks[1].y, 9, 1);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled("[ Close ]", Style::default().fg(t.error)))),
        close_r,
    );
    hit(app, close_r, ClickAction::CloseModal);

    if chunks[1].height >= 2 {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!(" {}", app.model_sync_status),
                Style::default().fg(t.text_muted),
            ))),
            Rect::new(chunks[1].x, chunks[1].y + 1, chunks[1].width, 1),
        );
    }
}

fn render_atom_context_menu(frame: &mut Frame, app: &mut App, area: Rect, x: u16, y: u16) {
    let t = app.theme;
    let w = 26u16;
    let h = 7u16;
    let mx = x.min(area.width.saturating_sub(w + 1));
    let my = y.saturating_sub(h).max(1);
    let rect = Rect::new(mx, my, w, h);
    frame.render_widget(Clear, rect);
    let block = Block::default()
        .title(Span::styled(" Atom Menu ", Style::default().fg(t.atom_cyan).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(t.atom_cyan))
        .style(Style::default().bg(t.bg_elevated));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let sleep_lbl = if app.active_model().is_exhausted() {
        "☀ Wake Atom Up"
    } else {
        "☾ Quota Sleep (Zzz)"
    };
    let entries = [
        ("♪ Dance!", ClickAction::AtomCtxDance),
        ("⚗ Open Atom Lab…", ClickAction::AtomCtxOpenLab),
        ("⇄ Move Left / Right", ClickAction::AtomCtxFlipSide),
        ("◈ Cycle Skin", ClickAction::AtomCtxCycleSkin),
        (sleep_lbl, ClickAction::AtomCtxToggleSleep),
    ];

    for (i, (lbl, act)) in entries.iter().enumerate() {
        if i as u16 >= inner.height {
            break;
        }
        let r = Rect::new(inner.x, inner.y + i as u16, inner.width, 1);
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!(" {}", lbl),
                Style::default().fg(t.text_primary),
            ))),
            r,
        );
        hit(app, r, act.clone());
    }
}

fn render_input_modal(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let rect = centered_rect(area, 56, 36);
    frame.render_widget(Clear, rect);
    let is_proj = app.modal == ModalKind::NewProject;
    let title = if is_proj {
        " Open Workspace Project "
    } else {
        " Create Scheduled Task / Automation "
    };
    let block = Block::default()
        .title(Span::styled(title, Style::default().fg(t.atom_cyan).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(t.atom_cyan))
        .style(Style::default().bg(t.bg_card));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let f1 = Rect::new(inner.x + 1, inner.y + 1, inner.width.saturating_sub(2), 1);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(if is_proj { "Path: " } else { "Name/Prompt: " }, Style::default().fg(t.text_muted)),
            Span::styled(&app.modal_field_a, Style::default().fg(t.text_primary)),
        ])),
        f1,
    );
    hit(app, f1, ClickAction::SelectModalField(0));

    if !is_proj {
        let f2 = Rect::new(inner.x + 1, inner.y + 3, inner.width.saturating_sub(2), 1);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("Cron/Timer: ", Style::default().fg(t.text_muted)),
                Span::styled(&app.modal_field_b, Style::default().fg(t.hydrogen_mint)),
            ])),
            f2,
        );
        hit(app, f2, ClickAction::SelectModalField(1));
    }

    let ok_r = Rect::new(inner.x + 1, inner.y + inner.height.saturating_sub(2), 12, 1);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "[ Save ]",
            Style::default().fg(t.bg_deep).bg(t.atom_cyan).add_modifier(Modifier::BOLD),
        ))),
        ok_r,
    );
    hit(app, ok_r, ClickAction::SubmitModal);

    let cancel_r = Rect::new(inner.x + 15, inner.y + inner.height.saturating_sub(2), 10, 1);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled("[ Cancel ]", Style::default().fg(t.error)))),
        cancel_r,
    );
    hit(app, cancel_r, ClickAction::CloseModal);
}

fn render_help_modal(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let rect = centered_rect(area, 68, 70);
    frame.render_widget(Clear, rect);
    let block = Block::default()
        .title(Span::styled(
            " Graviton — Controls & Shortcuts ",
            Style::default().fg(t.atom_cyan).add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(t.atom_cyan))
        .style(Style::default().bg(t.bg_card));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let lines = vec![
        Line::from(Span::styled("Mouse Controls:", Style::default().fg(t.atom_cyan).add_modifier(Modifier::BOLD))),
        Line::from("  • Click any Sidebar tab, Conversation, Project, Skill, Setting, or Aux tab"),
        Line::from("  • Click Tool Call cards in Chat to expand/collapse output"),
        Line::from("  • Click [Approve] / [Deny] on Tool Approval gates"),
        Line::from("  • Scroll wheel over Chat Canvas to scroll history"),
        Line::from("  • Left-Click Atom -> Dance!  |  Right-Click Atom -> Atom Context Menu"),
        Line::from("  • Alt+Click Atom -> Flip Left/Right  |  Shift+Click Atom -> Cycle Skin"),
        Line::from(""),
        Line::from(Span::styled("Keyboard Shortcuts:", Style::default().fg(t.hydrogen_mint).add_modifier(Modifier::BOLD))),
        Line::from("  • Ctrl+K : Command Palette        • Ctrl+L : Open Atom Lab"),
        Line::from("  • Ctrl+N : New Conversation       • Ctrl+M : Model Selection & Quota"),
        Line::from("  • Ctrl+P : Provider & API Backend (llama-server / Gemini / OpenAI / agy)"),
        Line::from("  • Ctrl+T : Theme Picker & Install Custom .conf Themes"),
        Line::from("  • Ctrl+B or F2 : Toggle Left Sidebar"),
        Line::from("  • Ctrl+E, Ctrl+], Ctrl+\\, or F3 : Toggle Right Auxiliary Pane"),
        Line::from("  • Ctrl+O : Cycle Agent Mode       • Alt+1..6 : Switch Auxiliary Pane Tabs"),
        Line::from("  • Alt+A  : Flip Atom Left/Right   • Alt+S : Cycle Atom Skin"),
        Line::from("  • Tab    : Cycle Focus Panes      • F1 : Toggle Help   • Ctrl+Q : Quit"),
        Line::from(""),
        Line::from(Span::styled("Try Slash Commands in Prompt Bar:", Style::default().fg(t.purple).add_modifier(Modifier::BOLD))),
        Line::from("  `/swarm`, `/plan`, `/provider`, `/theme`, `/run ls -la`, `/sleep`, `/atom`, `/split`"),
    ];

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
    let close_r = Rect::new(inner.x + inner.width.saturating_sub(10), inner.y + inner.height - 1, 9, 1);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled("[ Close ]", Style::default().fg(t.error).add_modifier(Modifier::BOLD)))),
        close_r,
    );
    hit(app, close_r, ClickAction::CloseModal);
}

fn render_provider_modal(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let rect = centered_rect(area, 70, 62);
    frame.render_widget(Clear, rect);
    let block = Block::default()
        .title(Span::styled(
            " Provider & Native Rust Agent Backend (Ctrl+P) ",
            Style::default().fg(t.atom_cyan).add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(t.atom_cyan))
        .style(Style::default().bg(t.bg_card));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Provider kind buttons
            Constraint::Length(7), // URL, Model, API Key fields
            Constraint::Length(2), // Test / Save buttons + status
            Constraint::Min(1),    // Info
        ])
        .split(inner);

    // Provider tabs row
    let mut px = chunks[0].x + 1;
    let py = chunks[0].y + 1;
    for kind in ProviderKind::ALL {
        let active = app.provider.kind == kind;
        let lbl = format!(" {} ", kind.short_label());
        let w = lbl.chars().count() as u16;
        if px + w >= chunks[0].x + chunks[0].width {
            break;
        }
        let r = Rect::new(px, py, w, 1);
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                lbl,
                Style::default()
                    .fg(if active { t.atom_cyan } else { t.text_secondary })
                    .bg(if active { t.bg_selected } else { t.bg_elevated })
                    .add_modifier(if active { Modifier::BOLD } else { Modifier::empty() }),
            ))),
            r,
        );
        hit(app, r, ClickAction::SelectProviderKind(kind));
        px += w + 1;
    }

    // Input fields: 0 Base URL, 1 Model ID, 2 API Key
    let masked_key = if app.provider.api_key.is_empty() {
        "(optional for local llama-server; or uses GEMINI_API_KEY / ~/.config/llama-server/api-key)".to_string()
    } else if app.provider.api_key.len() <= 6 {
        "*".repeat(app.provider.api_key.len())
    } else {
        format!(
            "{}***{}",
            &app.provider.api_key[..3],
            &app.provider.api_key[app.provider.api_key.len() - 3..]
        )
    };
    let fields = [
        ("Base URL", app.provider.base_url.clone()),
        ("Model ID", app.provider.model.clone()),
        ("API Key ", masked_key),
    ];
    let focused_field = app.provider_field;
    for (idx, (lbl, val)) in fields.iter().enumerate() {
        let y = chunks[1].y + (idx as u16) * 2;
        if y >= chunks[1].y + chunks[1].height {
            break;
        }
        let focused = focused_field == idx;
        let r = Rect::new(chunks[1].x + 1, y, chunks[1].width.saturating_sub(2), 1);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{}: ", lbl),
                    Style::default()
                        .fg(if focused { t.atom_cyan } else { t.text_muted })
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    val.clone(),
                    Style::default()
                        .fg(t.text_primary)
                        .bg(if focused { t.bg_selected } else { t.bg_input }),
                ),
            ])),
            r,
        );
        hit(app, r, ClickAction::SelectProviderField(idx));
    }

    // Action buttons
    let test_r = Rect::new(chunks[2].x + 1, chunks[2].y, 19, 1);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "[ Test Connection ]",
            Style::default().fg(t.hydrogen_mint).bg(t.bg_elevated).add_modifier(Modifier::BOLD),
        ))),
        test_r,
    );
    hit(app, test_r, ClickAction::TestProviderConnection);

    let save_r = Rect::new(chunks[2].x + 22, chunks[2].y, 10, 1);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "[ Save ]",
            Style::default().fg(t.atom_cyan).bg(t.bg_elevated).add_modifier(Modifier::BOLD),
        ))),
        save_r,
    );
    hit(app, save_r, ClickAction::SaveProviderConfig);

    let close_r = Rect::new(chunks[2].x + chunks[2].width.saturating_sub(10), chunks[2].y, 9, 1);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled("[ Close ]", Style::default().fg(t.error)))),
        close_r,
    );
    hit(app, close_r, ClickAction::CloseModal);

    let info_text = if app.provider_test_status.is_empty() {
        format!(
            "Selected: {}\n\
             Auto mode checks in order:\n\
               1. Local llama-server (http://127.0.0.1:8080/v1, reads ~/.config/llama-server/api-key)\n\
               2. GEMINI_API_KEY / GOOGLE_API_KEY (native Gemini tool-calling)\n\
               3. OPENAI_BASE_URL / OPENAI_API_KEY\n\
               4. Local Ollama (http://127.0.0.1:11434/v1)\n\
               5. agy CLI fallback\n\
             Tab: Next field · Left/Right: Switch provider · Enter: Save",
            app.provider.kind.label()
        )
    } else {
        format!("Status: {}", app.provider_test_status)
    };
    frame.render_widget(
        Paragraph::new(info_text)
            .style(Style::default().fg(t.text_secondary))
            .wrap(Wrap { trim: false }),
        chunks[3],
    );
}

fn render_theme_picker_modal(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let rect = centered_rect(area, 68, 66);
    frame.render_widget(Clear, rect);
    let block = Block::default()
        .title(Span::styled(
            " Theme Studio — Built-in & Custom (~/.config/graviton/themes/*.conf) ",
            Style::default().fg(t.atom_cyan).add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(t.atom_cyan))
        .style(Style::default().bg(t.bg_card));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(6),    // Theme list
            Constraint::Length(4), // Install / template controls
            Constraint::Length(1), // Footer
        ])
        .split(inner);

    for i in 0..app.themes.len() {
        let y = chunks[0].y + (i as u16) * 2;
        if y + 1 >= chunks[0].y + chunks[0].height {
            break;
        }
        let active = i == app.active_theme_idx;
        let bg = if active { t.bg_selected } else { t.bg_card };
        let r = Rect::new(chunks[0].x, y, chunks[0].width, 2);
        frame.render_widget(Block::default().style(Style::default().bg(bg)), r);
        let name = app.themes[i].name.clone();
        let id = app.themes[i].id.clone();
        let src = app.themes[i].source.clone();
        let preview_t = app.themes[i].theme;
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(if active { " ▸ " } else { "   " }, Style::default().fg(t.atom_cyan)),
                Span::styled("■ ", Style::default().fg(preview_t.bg_elevated)),
                Span::styled("■ ", Style::default().fg(preview_t.border_focus)),
                Span::styled("■ ", Style::default().fg(preview_t.atom_cyan)),
                Span::styled(name, Style::default().fg(t.text_primary).add_modifier(Modifier::BOLD)),
                Span::styled(format!("  ({})", id), Style::default().fg(t.text_muted)),
            ])),
            Rect::new(chunks[0].x, y, chunks[0].width, 1),
        );
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!("     {}", src),
                Style::default().fg(t.text_muted),
            ))),
            Rect::new(chunks[0].x, y + 1, chunks[0].width, 1),
        );
        hit(app, r, ClickAction::SelectTheme(i));
    }

    // Install from path or create template box
    let box_b = Block::default()
        .title(Span::styled(
            " Install .conf Path or New Template Name (Tab to type) ",
            Style::default().fg(if app.theme_input_focused { t.border_focus } else { t.text_muted }),
        ))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if app.theme_input_focused { t.border_focus } else { t.border_subtle }))
        .style(Style::default().bg(t.bg_input));
    let bi = box_b.inner(chunks[1]);
    frame.render_widget(box_b, chunks[1]);
    let input_r = Rect::new(bi.x, bi.y, bi.width, 1);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            if app.theme_input.is_empty() {
                "~/my-theme.conf  (or type a name & click [New Template])"
            } else {
                app.theme_input.as_str()
            },
            Style::default().fg(if app.theme_input.is_empty() { t.text_muted } else { t.text_primary }),
        ))),
        input_r,
    );
    hit(app, chunks[1], ClickAction::InstallThemeFromInput);

    if bi.height >= 2 {
        let inst_r = Rect::new(bi.x, bi.y + 1, 16, 1);
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "[ Install .conf ]",
                Style::default().fg(t.atom_cyan).bg(t.bg_elevated).add_modifier(Modifier::BOLD),
            ))),
            inst_r,
        );
        hit(app, inst_r, ClickAction::InstallThemeFromInput);

        let tmpl_r = Rect::new(bi.x + 18, bi.y + 1, 17, 1);
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "[ New Template ]",
                Style::default().fg(t.hydrogen_mint).bg(t.bg_elevated).add_modifier(Modifier::BOLD),
            ))),
            tmpl_r,
        );
        hit(app, tmpl_r, ClickAction::CreateThemeTemplate);
    }

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            " Up/Down:Preview · Enter:Equip · Tab:Path Input · /theme install <path> ",
            Style::default().fg(t.text_muted),
        ))),
        chunks[2],
    );
    let close_r = Rect::new(chunks[2].x + chunks[2].width.saturating_sub(9), chunks[2].y, 9, 1);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled("[ Close ]", Style::default().fg(t.error).add_modifier(Modifier::BOLD)))),
        close_r,
    );
    hit(app, close_r, ClickAction::CloseModal);
}
