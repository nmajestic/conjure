use std::path::{Path, PathBuf};

pub const SESSION_FILE: &str = "studio-session.json";
pub const DEFAULT_BASE_URL: &str = "http://localhost:11434/v1";

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StudioSession {
    pub selected_hash: Option<String>,
    pub zoom: u32,
    pub backdrop: String,
    pub pixel_grid: bool,
    pub tile_3x3: bool,
    pub search_query: String,
    pub tag_filter: Option<String>,
    pub provider: String,
    pub model: String,
    pub base_url: String,
    pub check_quality: bool,
    pub critique: bool,
    pub tab: String,
}

impl Default for StudioSession {
    fn default() -> Self {
        Self {
            selected_hash: None,
            zoom: 8,
            backdrop: "checker".to_string(),
            pixel_grid: false,
            tile_3x3: false,
            search_query: String::new(),
            tag_filter: None,
            provider: String::new(),
            model: String::new(),
            base_url: DEFAULT_BASE_URL.to_string(),
            check_quality: false,
            critique: false,
            tab: String::new(),
        }
    }
}

pub fn session_path(_root: &Path) -> PathBuf {
    todo!()
}

pub fn load_session(_root: &Path) -> Option<StudioSession> {
    todo!()
}

pub fn save_session(_root: &Path, _session: &StudioSession) -> Result<(), String> {
    todo!()
}

pub fn is_safe_base_url(_url: &str) -> bool {
    todo!()
}
