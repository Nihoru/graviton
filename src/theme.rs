use ratatui::style::{Color, Modifier, Style};

/// Calm, low-glare Antigravity 2.0 midnight-slate palette inspired by Atom Lab.
#[derive(Debug, Clone, Copy)]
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

pub const ATOM_THEME: Theme = Theme {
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

/// Muted pastel beanie dots for the brand header.
pub const BEANIE_RAINBOW: [Color; 7] = [
    Color::Rgb(138, 144, 214),
    Color::Rgb(98, 192, 204),
    Color::Rgb(112, 204, 156),
    Color::Rgb(218, 200, 124),
    Color::Rgb(222, 154, 112),
    Color::Rgb(218, 128, 152),
    Color::Rgb(186, 124, 194),
];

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
