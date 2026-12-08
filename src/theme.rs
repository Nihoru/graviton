use ratatui::style::{Color, Modifier, Style};
use std::fs;
use std::path::{Path, PathBuf};

/// Dynamic UI theme palette for Graviton.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub bg_deep: Color,
    pub bg_panel: Color,
    pub bg_card: Color,
    pub bg_elevated: Color,
    pub bg_input: Color,
    pub bg_selected: Color,
    pub border_subtle: Color,
    pub border_focus: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub atom_cyan: Color,
    pub atom_glow: Color,
    pub hydrogen_mint: Color,
    pub neon_pink: Color,
    pub carbon_silver: Color,
    pub orchestrator_gold: Color,
    pub success: Color,
    pub warning: Color,
    pub error: Color,
    pub purple: Color,
}

/// Pure low-contrast graphite/zinc monochrome theme (default).
pub const MONOCHROME_THEME: Theme = Theme {
    bg_deep: Color::Rgb(11, 13, 16),
    bg_panel: Color::Rgb(16, 19, 24),
    bg_card: Color::Rgb(21, 25, 31),
    bg_elevated: Color::Rgb(29, 34, 42),
    bg_input: Color::Rgb(14, 17, 22),
    bg_selected: Color::Rgb(38, 44, 54),
    border_subtle: Color::Rgb(44, 50, 60),
    border_focus: Color::Rgb(156, 166, 182),
    text_primary: Color::Rgb(224, 228, 235),
    text_secondary: Color::Rgb(166, 174, 186),
    text_muted: Color::Rgb(104, 112, 126),
    atom_cyan: Color::Rgb(192, 200, 212),
    atom_glow: Color::Rgb(218, 224, 232),
    hydrogen_mint: Color::Rgb(168, 178, 190),
    neon_pink: Color::Rgb(182, 186, 196),
    carbon_silver: Color::Rgb(148, 156, 168),
    orchestrator_gold: Color::Rgb(204, 204, 196),
    success: Color::Rgb(176, 194, 180),
    warning: Color::Rgb(202, 194, 168),
    error: Color::Rgb(204, 152, 152),
    purple: Color::Rgb(178, 182, 198),
};

/// Calm midnight-slate palette with muted Atom accents.
pub const ATOM_SLATE_THEME: Theme = Theme {
    bg_deep: Color::Rgb(13, 17, 23),
    bg_panel: Color::Rgb(18, 22, 30),
    bg_card: Color::Rgb(22, 27, 36),
    bg_elevated: Color::Rgb(30, 37, 49),
    bg_input: Color::Rgb(16, 20, 28),
    bg_selected: Color::Rgb(29, 44, 64),
    border_subtle: Color::Rgb(46, 56, 72),
    border_focus: Color::Rgb(96, 165, 250),
    text_primary: Color::Rgb(220, 228, 238),
    text_secondary: Color::Rgb(165, 178, 196),
    text_muted: Color::Rgb(106, 118, 136),
    atom_cyan: Color::Rgb(108, 182, 240),
    atom_glow: Color::Rgb(142, 212, 246),
    hydrogen_mint: Color::Rgb(118, 206, 178),
    neon_pink: Color::Rgb(218, 134, 186),
    carbon_silver: Color::Rgb(148, 163, 184),
    orchestrator_gold: Color::Rgb(222, 188, 108),
    success: Color::Rgb(116, 198, 138),
    warning: Color::Rgb(226, 192, 104),
    error: Color::Rgb(226, 116, 116),
    purple: Color::Rgb(176, 158, 228),
};

/// Muted monochrome-friendly dots for the brand header.
pub const BEANIE_RAINBOW: [Color; 7] = [
    Color::Rgb(138, 144, 214),
    Color::Rgb(98, 192, 204),
    Color::Rgb(112, 204, 156),
    Color::Rgb(218, 200, 124),
    Color::Rgb(222, 154, 112),
    Color::Rgb(218, 128, 152),
    Color::Rgb(186, 124, 194),
];

#[derive(Debug, Clone)]
pub struct ThemeEntry {
    pub id: String,
    pub name: String,
    pub source: String,
    pub theme: Theme,
}

impl Theme {
    pub fn border_style(&self, focused: bool) -> Style {
        if focused {
            Style::default().fg(self.border_focus)
        } else {
            Style::default().fg(self.border_subtle)
        }
    }

    pub fn title_style(&self, focused: bool) -> Style {
        if focused {
            Style::default()
                .fg(self.atom_cyan)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(self.text_secondary)
                .add_modifier(Modifier::BOLD)
        }
    }
}

pub fn default_themes_dir() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
        && !xdg.trim().is_empty()
    {
        return Some(PathBuf::from(xdg).join("graviton").join("themes"));
    }
    let home = std::env::var("HOME").ok()?;
    Some(PathBuf::from(home).join(".config").join("graviton").join("themes"))
}

pub fn parse_hex_color(s: &str) -> Option<Color> {
    let hex = s.trim().strip_prefix('#').unwrap_or(s.trim());
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Color::Rgb(r, g, b))
}

pub fn parse_theme_file(path: &Path) -> Option<ThemeEntry> {
    let raw = fs::read_to_string(path).ok()?;
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())?;
    let mut name = stem.clone();
    let mut theme = MONOCHROME_THEME;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        if key == "name" && !val.is_empty() {
            name = val.to_string();
            continue;
        }
        let Some(col) = parse_hex_color(val) else {
            continue;
        };
        match key {
            "bg_deep" => theme.bg_deep = col,
            "bg_panel" => theme.bg_panel = col,
            "bg_card" => theme.bg_card = col,
            "bg_elevated" => theme.bg_elevated = col,
            "bg_input" => theme.bg_input = col,
            "bg_selected" => theme.bg_selected = col,
            "border_subtle" => theme.border_subtle = col,
            "border_focus" => theme.border_focus = col,
            "text_primary" => theme.text_primary = col,
            "text_secondary" => theme.text_secondary = col,
            "text_muted" => theme.text_muted = col,
            "atom_cyan" => theme.atom_cyan = col,
            "atom_glow" => theme.atom_glow = col,
            "hydrogen_mint" => theme.hydrogen_mint = col,
            "neon_pink" => theme.neon_pink = col,
            "carbon_silver" => theme.carbon_silver = col,
            "orchestrator_gold" => theme.orchestrator_gold = col,
            "success" => theme.success = col,
            "warning" => theme.warning = col,
            "error" => theme.error = col,
            "purple" => theme.purple = col,
            _ => {}
        }
    }

    Some(ThemeEntry {
        id: stem,
        name,
        source: path.display().to_string(),
        theme,
    })
}

pub fn discover_themes(custom_dir: Option<&Path>) -> Vec<ThemeEntry> {
    let mut list = vec![
        ThemeEntry {
            id: "monochrome".into(),
            name: "Monochrome".into(),
            source: "builtin".into(),
            theme: MONOCHROME_THEME,
        },
        ThemeEntry {
            id: "atom-slate".into(),
            name: "Atom Slate".into(),
            source: "builtin".into(),
            theme: ATOM_SLATE_THEME,
        },
    ];

    if let Some(dir) = custom_dir
        && let Ok(entries) = fs::read_dir(dir)
    {
        let mut files: Vec<_> = entries.flatten().collect();
        files.sort_by_key(|e| e.file_name());
        for entry in files {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("conf")
                && let Some(parsed) = parse_theme_file(&p)
                && !list.iter().any(|existing| existing.id == parsed.id)
            {
                list.push(parsed);
            }
        }
    }

    list
}

/// Install an external `.conf` theme file into the user's themes directory.
pub fn install_theme_file(src: &Path, themes_dir: &Path) -> Result<ThemeEntry, String> {
    if !src.is_file() {
        return Err(format!("Theme file not found: {}", src.display()));
    }
    let parsed = parse_theme_file(src)
        .ok_or_else(|| format!("Failed to parse theme file: {}", src.display()))?;
    fs::create_dir_all(themes_dir)
        .map_err(|e| format!("Failed to create themes dir: {}", e))?;
    let dest = themes_dir.join(format!("{}.conf", parsed.id));
    fs::copy(src, &dest).map_err(|e| format!("Failed to copy theme: {}", e))?;
    parse_theme_file(&dest).ok_or_else(|| "Failed to reload installed theme".into())
}

/// Create an editable template `.conf` file in the user's themes directory.
pub fn create_theme_template(name: &str, themes_dir: &Path) -> Result<ThemeEntry, String> {
    let id: String = name
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect();
    let id = id.trim_matches('-').to_string();
    let id = if id.is_empty() {
        "custom-mono".to_string()
    } else {
        id
    };
    fs::create_dir_all(themes_dir)
        .map_err(|e| format!("Failed to create themes dir: {}", e))?;
    let dest = themes_dir.join(format!("{}.conf", id));
    if !dest.exists() {
        let template = format!(
            "# Graviton custom theme\n\
             name={}\n\
             bg_deep=#0b0d10\n\
             bg_panel=#101318\n\
             bg_card=#15191f\n\
             bg_elevated=#1d222a\n\
             bg_input=#0e1116\n\
             bg_selected=#262c36\n\
             border_subtle=#2c323c\n\
             border_focus=#9ca6b6\n\
             text_primary=#e0e4eb\n\
             text_secondary=#a6aebc\n\
             text_muted=#68707e\n\
             atom_cyan=#c0c8d4\n\
             atom_glow=#dae0e8\n\
             hydrogen_mint=#a8b2be\n\
             neon_pink=#b6bac4\n\
             carbon_silver=#949ca8\n\
             orchestrator_gold=#ccccc4\n\
             success=#b0c2b4\n\
             warning=#cac2a8\n\
             error=#cc9898\n\
             purple=#b2b6c6\n",
            name.trim()
        );
        fs::write(&dest, template).map_err(|e| format!("Failed to write template: {}", e))?;
    }
    parse_theme_file(&dest).ok_or_else(|| "Failed to load created theme".into())
}
