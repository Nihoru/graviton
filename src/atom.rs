use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

pub type Rgb = (u8, u8, u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtomSkinId {
    V2,
    Classic,
    Chibi,
    BaseQt,
    NeonCat,
}

impl AtomSkinId {
    pub const ALL: [AtomSkinId; 5] = [
        AtomSkinId::V2,
        AtomSkinId::Classic,
        AtomSkinId::Chibi,
        AtomSkinId::BaseQt,
        AtomSkinId::NeonCat,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::V2 => "v2",
            Self::Classic => "atom",
            Self::Chibi => "chibi",
            Self::BaseQt => "base-qt",
            Self::NeonCat => "neon-cat",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::V2 => "Atom V2",
            Self::Classic => "Atom Classic",
            Self::Chibi => "Cozy Chibi",
            Self::BaseQt => "base qt.",
            Self::NeonCat => "Atomic Neon Cat",
        }
    }

    pub fn tagline(self) -> &'static str {
        match self {
            Self::V2 => "Glowing pom-pom & rainbow beanie",
            Self::Classic => "Original 8-bit rainbow crown",
            Self::Chibi => "Warm cream sweater & ear muffs",
            Self::BaseQt => "Minimal pure blue companion",
            Self::NeonCat => "Cyber hoodie & lavender headset",
        }
    }

    pub fn variants(self) -> &'static [&'static str] {
        match self {
            Self::V2 => &["hydrogen", "neon", "carbon", "orchestrator"],
            Self::Classic => &["hydrogen", "carbon"],
            Self::Chibi => &["hydrogen", "neon"],
            Self::BaseQt => &["carbon"],
            Self::NeonCat => &["neon", "hydrogen"],
        }
    }

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&s| s == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "v2" | "atom-v2" => Some(Self::V2),
            "atom" | "classic" => Some(Self::Classic),
            "chibi" | "cozy-chibi" => Some(Self::Chibi),
            "base-qt" | "baseqt" | "qt" => Some(Self::BaseQt),
            "neon-cat" | "neoncat" | "cat" => Some(Self::NeonCat),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtomState {
    Idle,
    Thinking,
    Typing,
    Running,
    Exploring,
    Working,
    Reviewing,
    Delegating,
    Watching,
    Approval,
    Asking,
    Waking,
    Sleeping,
    Done,
    Happy,
    Error,
    Canceled,
    Tired,
    Angry,
    Sad,
    Dance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EyeShape {
    Open,
    Up,
    Down,
    Left,
    Right,
    Closed,
    Sleepy,
    Happy,
    Cross,
    Angry,
    Sad,
    Wide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TintMode {
    None,
    Sleep,
    Dim,
    Angry,
    Sad,
    Error,
    Approval,
    Orchestrator,
    Hydrogen,
    Neon,
    Carbon,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtomAlign {
    Left,
    Right,
}

impl AtomAlign {
    pub fn toggle(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SwarmMiniAtom {
    pub name: String,
    pub model_variant: TintMode,
    pub state: AtomState,
    pub progress: f32,
}

impl AtomState {
    pub fn eye_shape(self) -> EyeShape {
        match self {
            Self::Idle | Self::Working => EyeShape::Open,
            Self::Thinking => EyeShape::Up,
            Self::Typing | Self::Reviewing => EyeShape::Down,
            Self::Exploring | Self::Watching => EyeShape::Left,
            Self::Running | Self::Delegating => EyeShape::Right,
            Self::Approval | Self::Asking => EyeShape::Wide,
            Self::Waking | Self::Tired => EyeShape::Sleepy,
            Self::Sleeping | Self::Canceled => EyeShape::Closed,
            Self::Done | Self::Happy | Self::Dance => EyeShape::Happy,
            Self::Error => EyeShape::Cross,
            Self::Angry => EyeShape::Angry,
            Self::Sad => EyeShape::Sad,
        }
    }

    pub fn tint(self) -> TintMode {
        match self {
            Self::Sleeping => TintMode::Sleep,
            Self::Waking | Self::Tired => TintMode::Dim,
            Self::Angry => TintMode::Angry,
            Self::Sad => TintMode::Sad,
            Self::Error => TintMode::Error,
            Self::Approval | Self::Asking => TintMode::Approval,
            Self::Delegating => TintMode::Orchestrator,
            _ => TintMode::None,
        }
    }

    pub fn label_color(self) -> Color {
        let rgb = match self {
            Self::Idle | Self::Watching => (150, 200, 255),
            Self::Thinking | Self::Reviewing => (190, 160, 255),
            Self::Typing | Self::Running | Self::Working => (110, 220, 160),
            Self::Exploring | Self::Delegating => (90, 200, 240),
            Self::Approval | Self::Asking => (250, 214, 70),
            Self::Waking | Self::Sleeping | Self::Canceled => (150, 160, 180),
            Self::Done => (96, 214, 120),
            Self::Happy | Self::Dance => (255, 140, 180),
            Self::Error | Self::Angry => (255, 96, 96),
            Self::Tired => (250, 170, 80),
            Self::Sad => (150, 170, 220),
        };
        Color::Rgb(rgb.0, rgb.1, rgb.2)
    }

    pub fn label(self, skin: AtomSkinId) -> &'static str {
        if skin == AtomSkinId::NeonCat {
            return match self {
                Self::Typing => "batting at the keys…",
                Self::Running => "chasing the cursor…",
                Self::Exploring => "sniffing around…",
                Self::Working => "making biscuits…",
                Self::Reviewing => "grooming the diff…",
                Self::Delegating => "herding kittens…",
                Self::Watching => "watching the red dot…",
                Self::Asking => "meow? (question)",
                Self::Waking => "stretching…",
                Self::Sleeping => "quota 0% · catnap zzz",
                Self::Done => "purrfect!",
                Self::Happy => "purrrr ♥",
                Self::Dance => "vibing to lo-fi ~",
                Self::Error => "hissed at an error",
                Self::Canceled => "knocked off table",
                Self::Tired => "out of lives",
                Self::Angry => "hsss…",
                Self::Sad => "mew…",
                _ => "purring · ready",
            };
        }
        match self {
            Self::Idle => "ready",
            Self::Thinking => "thinking…",
            Self::Typing => "writing code…",
            Self::Running => "running command…",
            Self::Exploring => "exploring files…",
            Self::Working => "working…",
            Self::Reviewing => "reviewing diff…",
            Self::Delegating => "orchestrating swarm…",
            Self::Watching => "keeping watch…",
            Self::Approval => "needs your OK!",
            Self::Asking => "has a question",
            Self::Waking => "waking up…",
            Self::Sleeping => "out of quota · zzz",
            Self::Done => "done!",
            Self::Happy => "aw, thanks! ♥",
            Self::Error => "hit an error",
            Self::Canceled => "stopped",
            Self::Tired => "step limit reached",
            Self::Angry => "hmph! >:(",
            Self::Sad => "aww… :(",
            Self::Dance => "grooving! ♪",
        }
    }

    pub fn compact_face(self) -> &'static str {
        match self.eye_shape() {
            EyeShape::Open => "■ ■",
            EyeShape::Up => "▀ ▀",
            EyeShape::Down => "▄ ▄",
            EyeShape::Left => "■  ",
            EyeShape::Right => "  ■",
            EyeShape::Closed => "– –",
            EyeShape::Sleepy => "─ ─",
            EyeShape::Happy => "^ ^",
            EyeShape::Cross => "× ×",
            EyeShape::Angry => "╲ ╱",
            EyeShape::Sad => "╥ ╥",
            EyeShape::Wide => "◼ ◼",
        }
    }
}

const ATOM_RAINBOW: [Rgb; 7] = [
    (255, 84, 84),
    (255, 150, 60),
    (250, 214, 70),
    (96, 214, 120),
    (60, 196, 232),
    (112, 124, 255),
    (196, 96, 232),
];

const BEANIE_RAINBOW: [Rgb; 7] = [
    (146, 148, 251),
    (62, 224, 236),
    (84, 240, 154),
    (252, 228, 104),
    (254, 150, 88),
    (254, 118, 148),
    (220, 110, 220),
];

const PINK: Rgb = (255, 140, 180);
const WATER: Rgb = (150, 220, 255);
const EYE_RGB: Rgb = (10, 14, 20);

struct SkinSpec {
    grid: &'static [&'static str],
    crown: &'static [Rgb],
    eyes: [(usize, usize); 2],
    blush: &'static [(usize, usize, Rgb)],
    tear: &'static [(usize, usize, Rgb)],
    sweat: &'static [(usize, usize, Rgb)],
}

fn skin_spec(skin: AtomSkinId) -> SkinSpec {
    match skin {
        AtomSkinId::V2 => SkinSpec {
            grid: &[
                ".......PP.......",
                ".....cccccc.....",
                "...cccccccccc...",
                "..cccccccccccc..",
                "..KKKKKKKKKKKK..",
                "..BBBBBBBBBBBB..",
                "..BBBBBBBBBBBB..",
                "..BBBBBBBBBBBB..",
                ".DBBBBBBBBBBBBD.",
                ".DBBBBBBBBBBBBD.",
                "..BBBBBBBBBBBB..",
                "...BBBBBBBBBB...",
                "....BBBBBBBB....",
            ],
            crown: &BEANIE_RAINBOW,
            eyes: [(4, 6), (10, 6)],
            blush: &[(3, 8, PINK), (12, 8, PINK)],
            tear: &[(4, 9, WATER)],
            sweat: &[(14, 2, WATER), (14, 3, WATER)],
        },
        AtomSkinId::Classic => SkinSpec {
            grid: &[
                "..cccccccccccc..",
                "..BBBBBBBBBBBB..",
                "..BBBBBBBBBBBB..",
                "..BBBBBBBBBBBB..",
                "..BBBBBBBBBBBB..",
                ".BBBBBBBBBBBBBB.",
                "BB.BBBBBBBBBB.BB",
                "...DDDDDDDDDD...",
                "...DDD....DDD...",
                "...DDD....DDD...",
            ],
            crown: &ATOM_RAINBOW,
            eyes: [(4, 2), (10, 2)],
            blush: &[(3, 4, PINK), (12, 4, PINK)],
            tear: &[(4, 5, WATER)],
            sweat: &[(14, 1, WATER), (14, 2, WATER)],
        },
        AtomSkinId::Chibi => SkinSpec {
            grid: &[
                ".......PP.......",
                "..E..cccccc..E..",
                "..EEcccccccccEE.",
                "..cccccccccccc..",
                "..KKKKKKKKKKKK..",
                ".WWWBBBBBBBBWWW.",
                ".WWBBBBBBBBBBWW.",
                ".WWBBBBBBBBBBWW.",
                ".WWWBBBBBBBBWWW.",
                "..CCCCCCCCCCCC..",
                ".CCCCCCCCCCCCCC.",
                ".BCCCGGGGGGCCCB.",
                "..CCCCCCCCCCCC..",
                "...DD......DD...",
            ],
            crown: &BEANIE_RAINBOW,
            eyes: [(5, 6), (9, 6)],
            blush: &[(4, 8, PINK), (11, 8, PINK)],
            tear: &[(4, 8, WATER)],
            sweat: &[(15, 3, WATER), (15, 4, WATER)],
        },
        AtomSkinId::BaseQt => SkinSpec {
            grid: &[
                "..BBBBBBBBBBBB..",
                "..BBBBBBBBBBBB..",
                "..BBBBBBBBBBBB..",
                "..BBBBBBBBBBBB..",
                ".BBBBBBBBBBBBBB.",
                "BB.BBBBBBBBBB.BB",
                "...BBBBBBBBBB...",
                "...DDDDDDDDDD...",
            ],
            crown: &[],
            eyes: [(4, 1), (10, 1)],
            blush: &[(3, 3, PINK), (12, 3, PINK)],
            tear: &[(4, 4, WATER)],
            sweat: &[(14, 0, WATER), (14, 1, WATER)],
        },
        AtomSkinId::NeonCat => SkinSpec {
            grid: &[
                "..B..........B..",
                ".BEB........BEB.",
                ".BEEBBBSSBBBEEB.",
                ".BBBBBBBSBBBBBB.",
                "BBBBBBBBBBBBBBBB",
                "BBBBBBBNNBBBBBBB",
                ".BBBBBBBBBBBBBB.",
                "..LLBBBBBBBBLL..",
                ".HLLHHHHHHHHLLH.",
                "SHHHHHHAAHHHHHH.",
                "BHHHHHAAAAHHHHH.",
                "SHHHHHHAAHHHHHH.",
                ".BHHHHHHHHHHHHH.",
                "..BBB......BBB..",
            ],
            crown: &[],
            eyes: [(4, 4), (10, 4)],
            blush: &[(3, 6, PINK), (12, 6, PINK)],
            tear: &[(4, 6, WATER)],
            sweat: &[(15, 1, WATER), (15, 2, WATER)],
        },
    }
}

fn palette_color(skin: AtomSkinId, ch: char) -> Option<(Rgb, bool)> {
    match skin {
        AtomSkinId::V2 => match ch {
            'B' => Some(((40, 186, 248), true)),
            'D' => Some(((32, 108, 168), true)),
            'K' => Some(((32, 108, 168), false)),
            'P' => Some(((100, 248, 255), false)),
            _ => None,
        },
        AtomSkinId::Classic | AtomSkinId::BaseQt => match ch {
            'B' => Some(((44, 140, 232), true)),
            'D' => Some(((30, 104, 196), true)),
            _ => None,
        },
        AtomSkinId::Chibi => match ch {
            'B' => Some(((40, 186, 248), true)),
            'D' => Some(((32, 108, 168), true)),
            'K' => Some(((40, 120, 150), false)),
            'P' => Some(((100, 248, 255), false)),
            'E' => Some(((205, 210, 222), false)),
            'W' => Some(((226, 230, 240), false)),
            'C' => Some(((250, 236, 200), false)),
            'G' => Some(((226, 206, 160), false)),
            _ => None,
        },
        AtomSkinId::NeonCat => match ch {
            'B' => Some(((70, 178, 240), true)),
            'S' => Some(((40, 124, 206), true)),
            'E' => Some(((255, 140, 180), false)),
            'N' => Some(((255, 140, 180), false)),
            'H' => Some(((36, 42, 96), false)),
            'L' => Some(((196, 160, 246), false)),
            'A' => Some(((80, 230, 245), false)),
            _ => None,
        },
    }
}

fn mix_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let lerp = |x: u8, y: u8| -> u8 {
        ((x as f32) + ((y as f32) - (x as f32)) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    (lerp(a.0, b.0), lerp(a.1, b.1), lerp(a.2, b.2))
}

fn crown_color(colours: &[Rgb], col: usize, first: usize, last: usize) -> Rgb {
    if colours.is_empty() {
        return (56, 189, 248);
    }
    if colours.len() == 1 {
        return colours[0];
    }
    let span = last.saturating_sub(first).max(1) as f32;
    let pos = (((col.saturating_sub(first)) as f32) / span).clamp(0.0, 1.0)
        * ((colours.len() - 1) as f32);
    let i = (pos.floor() as usize).min(colours.len() - 2);
    mix_rgb(colours[i], colours[i + 1], pos - (i as f32))
}

fn tinted(rgb: Rgb, tint: TintMode, is_body: bool, is_crown: bool) -> Rgb {
    match tint {
        TintMode::None => rgb,
        TintMode::Sleep => mix_rgb(rgb, (20, 24, 34), 0.52),
        TintMode::Dim => mix_rgb(rgb, (20, 24, 34), 0.30),
        TintMode::Angry => {
            if is_body {
                mix_rgb(rgb, (230, 60, 70), 0.48)
            } else {
                rgb
            }
        }
        TintMode::Sad => {
            if is_body {
                let lum = ((rgb.0 as u16 + rgb.1 as u16 + rgb.2 as u16) / 3) as u8;
                let grey = (lum, lum, lum);
                mix_rgb(mix_rgb(rgb, grey, 0.6), (70, 90, 140), 0.25)
            } else {
                rgb
            }
        }
        TintMode::Error => {
            if is_crown {
                (235, 70, 70)
            } else if is_body {
                mix_rgb(rgb, (120, 40, 60), 0.25)
            } else {
                rgb
            }
        }
        TintMode::Approval => {
            if is_crown {
                (250, 214, 70)
            } else {
                rgb
            }
        }
        TintMode::Orchestrator => {
            if is_crown {
                (248, 198, 58)
            } else if is_body {
                mix_rgb(rgb, (248, 198, 58), 0.22)
            } else {
                rgb
            }
        }
        TintMode::Hydrogen => {
            if is_body {
                mix_rgb(rgb, (94, 226, 186), 0.45)
            } else {
                rgb
            }
        }
        TintMode::Neon => {
            if is_body {
                mix_rgb(rgb, (255, 58, 182), 0.45)
            } else {
                rgb
            }
        }
        TintMode::Carbon => {
            if is_body {
                mix_rgb(rgb, (148, 163, 184), 0.55)
            } else {
                rgb
            }
        }
    }
}

fn eye_offsets(shape: EyeShape) -> (&'static [(isize, isize)], &'static [(isize, isize)]) {
    const OPEN: &[(isize, isize)] = &[(0, 0), (1, 0), (0, 1), (1, 1)];
    const UP: &[(isize, isize)] = &[(0, -1), (1, -1), (0, 0), (1, 0)];
    const DOWN: &[(isize, isize)] = &[(0, 1), (1, 1), (0, 2), (1, 2)];
    const LEFT: &[(isize, isize)] = &[(-1, 0), (0, 0), (-1, 1), (0, 1)];
    const RIGHT: &[(isize, isize)] = &[(1, 0), (2, 0), (1, 1), (2, 1)];
    const CLOSED: &[(isize, isize)] = &[(0, 1), (1, 1)];
    const SLEEPY: &[(isize, isize)] = &[(-1, 1), (0, 1), (1, 1), (2, 1)];
    const HAPPY: &[(isize, isize)] = &[(-1, 1), (0, 0), (1, 0), (2, 1)];
    const CROSS_L: &[(isize, isize)] = &[(-1, 0), (1, 0), (0, 1), (-1, 2), (1, 2)];
    const CROSS_R: &[(isize, isize)] = &[(0, 0), (2, 0), (1, 1), (0, 2), (2, 2)];
    const ANGRY_L: &[(isize, isize)] = &[(0, 0), (1, 0), (0, 1), (1, 1), (1, -1), (2, -1)];
    const ANGRY_R: &[(isize, isize)] = &[(0, 0), (1, 0), (0, 1), (1, 1), (0, -1), (-1, -1)];
    const SAD_L: &[(isize, isize)] = &[(0, 1), (1, 1), (0, 2), (1, 2), (-1, 0)];
    const SAD_R: &[(isize, isize)] = &[(0, 1), (1, 1), (0, 2), (1, 2), (2, 0)];
    const WIDE: &[(isize, isize)] = &[(0, -1), (1, -1), (0, 0), (1, 0), (0, 1), (1, 1)];

    match shape {
        EyeShape::Open => (OPEN, OPEN),
        EyeShape::Up => (UP, UP),
        EyeShape::Down => (DOWN, DOWN),
        EyeShape::Left => (LEFT, LEFT),
        EyeShape::Right => (RIGHT, RIGHT),
        EyeShape::Closed => (CLOSED, CLOSED),
        EyeShape::Sleepy => (SLEEPY, SLEEPY),
        EyeShape::Happy => (HAPPY, HAPPY),
        EyeShape::Cross => (CROSS_L, CROSS_R),
        EyeShape::Angry => (ANGRY_L, ANGRY_R),
        EyeShape::Sad => (SAD_L, SAD_R),
        EyeShape::Wide => (WIDE, WIDE),
    }
}

/// Build the 2D RGBA-like pixel grid for Atom in the given skin, state, and animation frame.
pub fn sprite_pixels(
    skin: AtomSkinId,
    state: AtomState,
    tick: u64,
    override_tint: Option<TintMode>,
) -> Vec<Vec<Option<Rgb>>> {
    let spec = skin_spec(skin);
    let height = spec.grid.len();
    let width = spec.grid[0].len();

    let mut first_crown = usize::MAX;
    let mut last_crown = 0usize;
    for row in spec.grid {
        for (x, ch) in row.chars().enumerate() {
            if ch == 'c' {
                first_crown = first_crown.min(x);
                last_crown = last_crown.max(x);
            }
        }
    }
    if first_crown == usize::MAX {
        first_crown = 0;
    }

    let tint = override_tint.unwrap_or_else(|| state.tint());
    let rainbow_shift = if state == AtomState::Dance || state == AtomState::Happy {
        (tick / 2) as usize
    } else {
        0
    };

    let mut grid = vec![vec![None; width]; height];
    for (y, row) in spec.grid.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            if ch == 'c' && !spec.crown.is_empty() {
                let c = crown_color(spec.crown, x + rainbow_shift, first_crown, last_crown + rainbow_shift);
                grid[y][x] = Some(tinted(c, tint, false, true));
            } else if let Some((rgb, is_body)) = palette_color(skin, ch) {
                grid[y][x] = Some(tinted(rgb, tint, is_body, false));
            }
        }
    }

    // Periodic natural blink in idle/working states.
    let mut eye_shape = state.eye_shape();
    if matches!(state, AtomState::Idle | AtomState::Working) && (tick % 46 == 44 || tick % 46 == 45) {
        eye_shape = EyeShape::Closed;
    } else if state == AtomState::Dance {
        eye_shape = match (tick / 4) % 4 {
            0 => EyeShape::Happy,
            1 => EyeShape::Right,
            2 => EyeShape::Happy,
            _ => EyeShape::Left,
        };
    } else if state == AtomState::Thinking {
        eye_shape = if (tick / 6) % 2 == 0 {
            EyeShape::Up
        } else {
            EyeShape::Left
        };
    } else if state == AtomState::Running {
        eye_shape = if (tick / 4) % 2 == 0 {
            EyeShape::Right
        } else {
            EyeShape::Open
        };
    }

    let (left_off, right_off) = eye_offsets(eye_shape);
    for (origin, offsets) in [(spec.eyes[0], left_off), (spec.eyes[1], right_off)] {
        for &(dx, dy) in offsets {
            let x = origin.0 as isize + dx;
            let y = origin.1 as isize + dy;
            if x >= 0 && y >= 0 {
                let (ux, uy) = (x as usize, y as usize);
                if uy < height && ux < width && grid[uy][ux].is_some() {
                    grid[uy][ux] = Some(EYE_RGB);
                }
            }
        }
    }

    // Extras: blush, sweat, tear.
    if matches!(state, AtomState::Done | AtomState::Happy | AtomState::Dance) {
        for &(x, y, rgb) in spec.blush {
            if y < height && x < width {
                grid[y][x] = Some(rgb);
            }
        }
    }
    if matches!(state, AtomState::Approval | AtomState::Tired) {
        for &(x, y, rgb) in spec.sweat {
            if y < height && x < width {
                grid[y][x] = Some(rgb);
            }
        }
    }
    if state == AtomState::Sad {
        for &(x, y, rgb) in spec.tear {
            if y < height && x < width {
                grid[y][x] = Some(rgb);
            }
        }
    }

    grid
}

/// Render Atom sprite as Ratatui `Line`s using Unicode half-blocks (`▀` / `▄`).
pub fn sprite_lines(
    skin: AtomSkinId,
    state: AtomState,
    tick: u64,
    override_tint: Option<TintMode>,
    bg_color: Option<Color>,
) -> Vec<Line<'static>> {
    let grid = sprite_pixels(skin, state, tick, override_tint);
    let height = grid.len();
    let width = grid.first().map(|r| r.len()).unwrap_or(0);
    let mut lines = Vec::with_capacity(height.div_ceil(2));

    let bounce_row = match state {
        AtomState::Dance => ((tick / 2) % 2) as usize,
        AtomState::Happy | AtomState::Running => ((tick / 3) % 2) as usize,
        _ => 0,
    };

    if bounce_row > 0 {
        let mut pad = String::new();
        for _ in 0..width {
            pad.push(' ');
        }
        let s = if let Some(bg) = bg_color {
            Style::default().bg(bg)
        } else {
            Style::default()
        };
        lines.push(Line::from(Span::styled(pad, s)));
    }

    let mut y = 0;
    while y < height {
        let top_row = &grid[y];
        let bot_row = if y + 1 < height {
            Some(&grid[y + 1])
        } else {
            None
        };
        let mut spans = Vec::with_capacity(width);
        for x in 0..width {
            let t = top_row[x];
            let b = bot_row.and_then(|r| r[x]);
            let span = match (t, b) {
                (None, None) => {
                    let mut st = Style::default();
                    if let Some(bg) = bg_color {
                        st = st.bg(bg);
                    }
                    Span::styled(" ", st)
                }
                (Some(tc), None) => {
                    let mut st = Style::default().fg(Color::Rgb(tc.0, tc.1, tc.2));
                    if let Some(bg) = bg_color {
                        st = st.bg(bg);
                    }
                    Span::styled("▀", st)
                }
                (None, Some(bc)) => {
                    let mut st = Style::default().fg(Color::Rgb(bc.0, bc.1, bc.2));
                    if let Some(bg) = bg_color {
                        st = st.bg(bg);
                    }
                    Span::styled("▄", st)
                }
                (Some(tc), Some(bc)) => Span::styled(
                    "▀",
                    Style::default()
                        .fg(Color::Rgb(tc.0, tc.1, tc.2))
                        .bg(Color::Rgb(bc.0, bc.1, bc.2)),
                ),
            };
            spans.push(span);
        }
        lines.push(Line::from(spans));
        y += 2;
    }

    lines
}

/// Render a mini half-size (8x5 -> 8x3 terminal rows) Atom sprite for Swarm crew members!
pub fn render_mini_atom(
    buf: &mut Buffer,
    area: Rect,
    variant: TintMode,
    state: AtomState,
    tick: u64,
) {
    if area.width < 8 || area.height < 3 {
        return;
    }
    let body = tinted((40, 186, 248), variant, true, false);
    let crown = tinted((100, 248, 255), variant, false, true);
    let eye = EYE_RGB;
    let blink = (tick % 32) > 29;

    // 8x6 logical pixel mini-sprite (3 terminal rows)
    let rows: [[Option<Rgb>; 8]; 6] = [
        [None, None, Some(crown), Some(crown), Some(crown), Some(crown), None, None],
        [None, Some(body), Some(body), Some(body), Some(body), Some(body), Some(body), None],
        [
            Some(body),
            Some(body),
            Some(if blink { body } else { eye }),
            Some(body),
            Some(body),
            Some(if blink { body } else { eye }),
            Some(body),
            Some(body),
        ],
        [Some(body), Some(body), Some(body), Some(body), Some(body), Some(body), Some(body), Some(body)],
        [None, Some(body), Some(body), Some(body), Some(body), Some(body), Some(body), None],
        [None, Some(body), None, None, None, None, Some(body), None],
    ];

    let bob = if matches!(state, AtomState::Working | AtomState::Running | AtomState::Thinking)
        && ((tick / 3) % 2 == 1)
    {
        1u16
    } else {
        0u16
    };

    for row_pair in 0..3 {
        let ty = area.y + (row_pair as u16) + bob.min(area.height.saturating_sub(3));
        if ty >= area.y + area.height {
            break;
        }
        for x in 0..8usize {
            let tx = area.x + x as u16;
            if tx >= area.x + area.width {
                break;
            }
            let top = rows[row_pair * 2][x];
            let bot = rows[row_pair * 2 + 1][x];
            let cell = &mut buf[(tx, ty)];
            match (top, bot) {
                (None, None) => {}
                (Some(t), None) => {
                    cell.set_symbol("▀");
                    cell.set_fg(Color::Rgb(t.0, t.1, t.2));
                }
                (None, Some(b)) => {
                    cell.set_symbol("▄");
                    cell.set_fg(Color::Rgb(b.0, b.1, b.2));
                }
                (Some(t), Some(b)) => {
                    cell.set_symbol("▀");
                    cell.set_fg(Color::Rgb(t.0, t.1, t.2));
                    cell.set_bg(Color::Rgb(b.0, b.1, b.2));
                }
            }
        }
    }
}

/// Compact inline mascot pill for narrow panels or top title bar.
pub fn inline_atom_spans(state: AtomState, tick: u64) -> Vec<Span<'static>> {
    let zzz = if state == AtomState::Sleeping {
        match (tick / 5) % 3 {
            0 => " z",
            1 => " zZ",
            _ => " zZz",
        }
    } else {
        ""
    };
    let face = if matches!(state, AtomState::Idle | AtomState::Working) && (tick % 46 >= 44) {
        "– –"
    } else {
        state.compact_face()
    };
    vec![
        Span::styled("(", Style::default().fg(Color::Rgb(56, 189, 248)).add_modifier(Modifier::BOLD)),
        Span::styled(face, Style::default().fg(state.label_color()).add_modifier(Modifier::BOLD)),
        Span::styled(")", Style::default().fg(Color::Rgb(56, 189, 248)).add_modifier(Modifier::BOLD)),
        Span::styled(zzz, Style::default().fg(Color::Rgb(148, 163, 184))),
    ]
}

/// Detect emotional mood reaction from user prompt (Russian + English).
pub fn detect_user_mood(text: &str) -> Option<AtomState> {
    let lower = text.to_lowercase();
    if lower.contains("спасиб")
        || lower.contains("круто")
        || lower.contains("молодец")
        || lower.contains("супер")
        || lower.contains("отлично")
        || lower.contains("thank")
        || lower.contains("awesome")
        || lower.contains("good job")
        || lower.contains("love you")
    {
        return Some(AtomState::Happy);
    }
    if lower.contains("тупой")
        || lower.contains("бесишь")
        || lower.contains("ужас")
        || lower.contains("дурак")
        || lower.contains("stupid")
        || lower.contains("idiot")
        || lower.contains("useless")
        || lower.contains("angry")
    {
        return Some(AtomState::Angry);
    }
    if lower.contains("грустн")
        || lower.contains("печаль")
        || lower.contains("сломал")
        || lower.contains("sad")
        || lower.contains("sorry")
    {
        return Some(AtomState::Sad);
    }
    None
}
