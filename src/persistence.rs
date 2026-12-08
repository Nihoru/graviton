use crate::atom::{AtomAlign, AtomSkinId};
use crate::model::{AuxTab, SidebarSection};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedUiState {
    pub show_sidebar: bool,
    pub show_aux: bool,
    pub split_chat: bool,
    pub show_overview: bool,
    pub sidebar_section: SidebarSection,
    pub aux_tab: AuxTab,
    pub skin: AtomSkinId,
    pub atom_align: AtomAlign,
    pub live_agy_backend: bool,
    pub active_model: usize,
    pub theme_id: String,
}

impl Default for SavedUiState {
    fn default() -> Self {
        Self {
            show_sidebar: true,
            show_aux: true,
            split_chat: false,
            show_overview: true,
            sidebar_section: SidebarSection::Conversations,
            aux_tab: AuxTab::Artifacts,
            skin: AtomSkinId::V2,
            atom_align: AtomAlign::Right,
            live_agy_backend: false,
            active_model: 0,
            theme_id: "monochrome".into(),
        }
    }
}

pub fn default_state_path() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
        && !xdg.trim().is_empty()
    {
        return Some(PathBuf::from(xdg).join("graviton").join("state.conf"));
    }
    let home = std::env::var("HOME").ok()?;
    Some(PathBuf::from(home).join(".config").join("graviton").join("state.conf"))
}

pub fn load_state(path: &Path) -> SavedUiState {
    let mut st = SavedUiState::default();
    let Ok(raw) = fs::read_to_string(path) else {
        return st;
    };
    for line in raw.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "show_sidebar" => st.show_sidebar = parse_bool(val, st.show_sidebar),
            "show_aux" => st.show_aux = parse_bool(val, st.show_aux),
            "split_chat" => st.split_chat = parse_bool(val, st.split_chat),
            "show_overview" => st.show_overview = parse_bool(val, st.show_overview),
            "live_agy_backend" => st.live_agy_backend = parse_bool(val, st.live_agy_backend),
            "sidebar_section" => {
                st.sidebar_section = match val {
                    "Conversations" => SidebarSection::Conversations,
                    "Projects" => SidebarSection::Projects,
                    "Automations" => SidebarSection::Automations,
                    "Skills" => SidebarSection::Skills,
                    "Settings" => SidebarSection::Settings,
                    _ => st.sidebar_section,
                };
            }
            "aux_tab" => {
                st.aux_tab = match val {
                    "Subagents" => AuxTab::Subagents,
                    "Tasks" => AuxTab::Tasks,
                    "Artifacts" => AuxTab::Artifacts,
                    "Review" => AuxTab::Review,
                    "Terminals" => AuxTab::Terminals,
                    "Swarm" => AuxTab::Swarm,
                    _ => st.aux_tab,
                };
            }
            "skin" => {
                if let Some(s) = AtomSkinId::from_str(val) {
                    st.skin = s;
                }
            }
            "atom_align" => {
                st.atom_align = match val {
                    "left" => AtomAlign::Left,
                    "right" => AtomAlign::Right,
                    _ => st.atom_align,
                };
            }
            "active_model" => {
                if let Ok(idx) = val.parse::<usize>() {
                    st.active_model = idx;
                }
            }
            "theme" => {
                if !val.is_empty() {
                    st.theme_id = val.to_string();
                }
            }
            _ => {}
        }
    }
    st
}

pub fn save_state(path: &Path, st: &SavedUiState) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let sidebar_str = match st.sidebar_section {
        SidebarSection::Conversations => "Conversations",
        SidebarSection::Projects => "Projects",
        SidebarSection::Automations => "Automations",
        SidebarSection::Skills => "Skills",
        SidebarSection::Settings => "Settings",
    };
    let aux_str = match st.aux_tab {
        AuxTab::Subagents => "Subagents",
        AuxTab::Tasks => "Tasks",
        AuxTab::Artifacts => "Artifacts",
        AuxTab::Review => "Review",
        AuxTab::Terminals => "Terminals",
        AuxTab::Swarm => "Swarm",
    };
    let align_str = match st.atom_align {
        AtomAlign::Left => "left",
        AtomAlign::Right => "right",
    };

    let body = format!(
        "show_sidebar={}\n\
         show_aux={}\n\
         split_chat={}\n\
         show_overview={}\n\
         sidebar_section={}\n\
         aux_tab={}\n\
         skin={}\n\
         atom_align={}\n\
         live_agy_backend={}\n\
         active_model={}\n\
         theme={}\n",
        st.show_sidebar,
        st.show_aux,
        st.split_chat,
        st.show_overview,
        sidebar_str,
        aux_str,
        st.skin.id(),
        align_str,
        st.live_agy_backend,
        st.active_model,
        st.theme_id,
    );
    let _ = fs::write(path, body);
}

fn parse_bool(val: &str, default: bool) -> bool {
    match val {
        "true" | "1" | "yes" => true,
        "false" | "0" | "no" => false,
        _ => default,
    }
}
