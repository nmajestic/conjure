use std::path::{Path, PathBuf};

use conjure_core::{Asset, AssetRequest};

use crate::r#gen::GenCommand;
use crate::pixels::Preview;

pub enum Screen {
    NoLibrary,
    Browse,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GenMode {
    Asset,
    StyleCard,
}

pub struct CardRow {
    pub hash: String,
    pub id: String,
    pub name: String,
    pub palette: Vec<[u8; 4]>,
    pub card: conjure_core::StyleCard,
}

pub struct AssetRow {
    pub hash: String,
    pub name: String,
    pub kind: String,
    pub w: u32,
    pub h: u32,
    pub tags: Vec<String>,
    pub card_hash: String,
    pub thumbnail: Option<crate::pixels::Thumbnail>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RunState {
    Idle,
    Running,
    Passed,
    Failed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Provider {
    Http,
    OpenCode,
    Offline,
}

impl Provider {
    pub fn as_str(self) -> &'static str {
        match self {
            Provider::Http => "http",
            Provider::OpenCode => "opencode",
            Provider::Offline => "offline",
        }
    }
}

pub const ANIM_FPS_PRESETS: [u32; 5] = [4, 8, 12, 16, 24];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PlaybackMode {
    #[default]
    Loop,
    PingPong,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum GenAssetKind {
    #[default]
    Sprite,
    Tileset,
    Animation,
}

#[derive(Clone, Debug, Default)]
pub struct AnimPlayer {
    pub frames: Vec<conjure_core::Asset>,
    pub frame_names: Vec<String>,
    pub frame_index: usize,
    pub playing: bool,
    pub fps: u32,
    pub mode: PlaybackMode,
    pub direction_forward: bool,
    pub onion_skin: bool,
    pub accum_secs: f64,
    pub last_clock: Option<f64>,
}

impl AnimPlayer {
    pub fn can_play(&self) -> bool {
        self.frames.len() >= 2
    }
    pub fn prev_frame_index(&self) -> Option<usize> {
        if !self.can_play() {
            return None;
        }
        if self.frame_index == 0 {
            Some(self.frames.len() - 1)
        } else {
            Some(self.frame_index - 1)
        }
    }
    pub fn step_next(&mut self) {
        if !self.can_play() {
            return;
        }
        self.frame_index = (self.frame_index + 1) % self.frames.len();
    }
    pub fn step_prev(&mut self) {
        if !self.can_play() {
            return;
        }
        self.frame_index = if self.frame_index == 0 {
            self.frames.len() - 1
        } else {
            self.frame_index - 1
        };
    }
    pub fn tick(&mut self, dt: f64) -> bool {
        if !self.playing || !self.can_play() || dt <= 0.0 {
            return false;
        }
        let fps = self.fps.max(1) as f64;
        let frame_dur = 1.0 / fps;
        self.accum_secs += dt;
        if self.accum_secs < frame_dur {
            return false;
        }
        let mut advanced = false;
        while self.accum_secs >= frame_dur {
            self.accum_secs -= frame_dur;
            advanced = true;
            match self.mode {
                PlaybackMode::Loop => {
                    self.frame_index = (self.frame_index + 1) % self.frames.len();
                }
                PlaybackMode::PingPong => {
                    if self.direction_forward {
                        if self.frame_index + 1 < self.frames.len() {
                            self.frame_index += 1;
                        } else {
                            self.direction_forward = false;
                            if self.frame_index > 0 {
                                self.frame_index -= 1;
                            }
                        }
                    } else if self.frame_index > 0 {
                        self.frame_index -= 1;
                    } else {
                        self.direction_forward = true;
                        if self.frame_index + 1 < self.frames.len() {
                            self.frame_index += 1;
                        }
                    }
                }
            }
        }
        advanced
    }
    pub fn reset_playback(&mut self) {
        self.playing = false;
        self.frame_index = 0;
        self.direction_forward = true;
        self.accum_secs = 0.0;
        self.last_clock = None;
    }
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

pub struct WallTile {
    pub hash: String,
    pub name: String,
    pub kind: String,
    pub w: u32,
    pub h: u32,
    pub zoom: u32,
    pub pixels: rune::Pixels,
    pub rgba: Vec<u8>,
}

pub struct GenPanel {
    pub mode: GenMode,
    pub provider: Provider,
    pub base_url: String,
    pub base_url_edit: rune::TextEdit,
    pub model: String,
    pub models: Vec<(String, String)>,
    pub opencode_models: Vec<String>,
    pub card_hash: Option<String>,
    pub prompt: String,
    pub prompt_edit: rune::TextEdit,
    pub name: String,
    pub name_edit: rune::TextEdit,
    pub name_custom: bool,
    pub is_sprite: bool,
    pub asset_kind: GenAssetKind,
    pub sprite_w: u32,
    pub sprite_h: u32,
    pub tile_w: u32,
    pub tile_h: u32,
    pub tile_count: u32,
    pub anim_w: u32,
    pub anim_h: u32,
    pub anim_frames: u32,
    pub anim_fps: u32,
    pub anim_looping: bool,
    pub card_prompt: String,
    pub card_prompt_edit: rune::TextEdit,
    pub card_palette_size: u32,
    pub card_tile_w: u32,
    pub card_tile_h: u32,
    pub pending_card: Option<conjure_core::StyleCard>,
    pub state: RunState,
    pub events: Vec<String>,
    pub note: Option<String>,
    pub used_fallback: bool,
    pub pending: Option<Generated>,
    pub pending_tile: usize,
    pub pending_preview: Option<Preview>,
    pub run_id: u64,
    pub check_quality: bool,
    pub critique: bool,
    pub event_timings_ms: Vec<u64>,
    pub last_elapsed_ms: Option<u64>,
    pub pending_provenance: Option<conjure_store::Provenance>,
    pub use_exemplars: bool,
    pub refine_prompt: String,
    pub refine_prompt_edit: rune::TextEdit,
}

impl GenPanel {
    pub fn provider_name(&self) -> &str {
        self.provider.as_str()
    }

    pub fn set_base_url(&mut self, url: impl Into<String>) {
        self.base_url = url.into();
        self.base_url_edit = rune::TextEdit::new(&self.base_url);
    }

    pub fn set_prompt(&mut self, prompt: impl Into<String>) {
        self.prompt = prompt.into();
        self.prompt_edit = rune::TextEdit::new(&self.prompt);
        if !self.name_custom {
            self.name = if self.prompt.trim().is_empty() {
                String::new()
            } else {
                conjure_core::slugify_asset_name(&self.prompt)
            };
            self.name_edit = rune::TextEdit::new(&self.name);
        }
    }

    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = name.into();
        self.name_edit = rune::TextEdit::new(&self.name);
        self.name_custom = !self.name.trim().is_empty();
    }

    pub fn sync_dims_from_card(&mut self, card: &conjure_core::StyleCard) {
        let w = card.grid.tile_size.w.clamp(1, 128);
        let h = card.grid.tile_size.h.clamp(1, 128);
        self.sprite_w = w;
        self.sprite_h = h;
        self.tile_w = w;
        self.tile_h = h;
    }

    pub fn set_card_prompt(&mut self, prompt: impl Into<String>) {
        self.card_prompt = prompt.into();
        self.card_prompt_edit = rune::TextEdit::new(&self.card_prompt);
    }

    pub fn set_refine_prompt(&mut self, prompt: impl Into<String>) {
        self.refine_prompt = prompt.into();
        self.refine_prompt_edit = rune::TextEdit::new(&self.refine_prompt);
    }
}

pub struct Generated {
    pub request: AssetRequest,
    pub assets: Vec<Asset>,
    pub used_fallback: bool,
}

pub struct ExportPanel {
    pub grid: bool,
    pub columns: u32,
    pub scale: u32,
    pub format: conjure_export::ExportFormat,
    pub extrude: u32,
    pub padding: u32,
    pub message: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ActivePaletteSwap {
    CardSwap {
        card_hash: String,
        swap_name: String,
    },
    OtherCard {
        card_hash: String,
        card_name: String,
    },
}

pub struct AppState {
    pub root: PathBuf,
    pub screen: Screen,
    pub notice: Option<String>,
    pub cards: Vec<CardRow>,
    pub assets: Vec<AssetRow>,
    pub selected_card: Option<String>,
    pub selection: Vec<(String, String)>,
    pub preview: Option<Preview>,
    pub zoom: u32,
    pub backdrop: crate::pixels::PreviewBackdrop,
    pub pixel_grid: bool,
    pub tile_3x3: bool,
    pub search_query: String,
    pub search_edit: rune::TextEdit,
    pub tag_filter: Option<String>,
    pub new_tag: String,
    pub new_tag_edit: rune::TextEdit,
    pub export: ExportPanel,
    pub r#gen: GenPanel,
    pub gen_tx: Option<std::sync::mpsc::Sender<GenCommand>>,
    pub card_editor: Option<crate::card_editor::CardEditorState>,
    pub active_swap: Option<ActivePaletteSwap>,
    pub preview_max_index: Option<u8>,
    pub player: AnimPlayer,
    pub preview_rgba: Option<Vec<u8>>,
    pub wall_mode: bool,
    pub wall_tiles: Vec<WallTile>,
    pub selected_pivot: Option<conjure_core::Pivot>,
    pub ui_dirty: bool,
}

impl GenPanel {
    pub fn set_asset_kind(&mut self, kind: GenAssetKind) {
        self.asset_kind = kind;
        self.is_sprite = kind == GenAssetKind::Sprite;
    }

    pub fn effective_asset_kind(&self) -> GenAssetKind {
        if self.asset_kind == GenAssetKind::Animation {
            GenAssetKind::Animation
        } else if self.is_sprite {
            GenAssetKind::Sprite
        } else {
            GenAssetKind::Tileset
        }
    }
}

impl AppState {
    pub fn init() -> Self {
        Self::init_from(&std::env::current_dir().unwrap_or_default())
    }

    pub fn init_from(root: &Path) -> Self {
        let mut state = Self {
            root: root.to_path_buf(),
            screen: Screen::NoLibrary,
            notice: None,
            cards: Vec::new(),
            assets: Vec::new(),
            selected_card: None,
            selection: Vec::new(),
            preview: None,
            zoom: 1,
            backdrop: crate::pixels::PreviewBackdrop::default(),
            pixel_grid: false,
            tile_3x3: false,
            search_query: String::new(),
            search_edit: rune::TextEdit::new(""),
            tag_filter: None,
            new_tag: String::new(),
            new_tag_edit: rune::TextEdit::new(""),
            export: ExportPanel {
                grid: false,
                columns: 4,
                scale: 1,
                format: conjure_export::ExportFormat::Conjure,
                extrude: 0,
                padding: 0,
                message: None,
            },
            r#gen: GenPanel {
                mode: GenMode::Asset,
                provider: Provider::Http,
                base_url: "http://localhost:11434/v1".to_string(),
                base_url_edit: rune::TextEdit::new("http://localhost:11434/v1"),
                model: String::new(),
                models: Vec::new(),
                opencode_models: Vec::new(),
                card_hash: None,
                prompt: String::new(),
                prompt_edit: rune::TextEdit::new(""),
                name: String::new(),
                name_edit: rune::TextEdit::new(""),
                name_custom: false,
                is_sprite: true,
                asset_kind: GenAssetKind::Sprite,
                sprite_w: 16,
                sprite_h: 16,
                tile_w: 8,
                tile_h: 8,
                tile_count: 3,
                anim_w: 16,
                anim_h: 16,
                anim_frames: 4,
                anim_fps: 8,
                anim_looping: true,
                card_prompt: String::new(),
                card_prompt_edit: rune::TextEdit::new(""),
                card_palette_size: 8,
                card_tile_w: 16,
                card_tile_h: 16,
                pending_card: None,
                state: RunState::Idle,
                events: Vec::new(),
                note: None,
                used_fallback: false,
                pending: None,
                pending_tile: 0,
                pending_preview: None,
                run_id: 0,
                use_exemplars: true,
                refine_prompt: String::new(),
                refine_prompt_edit: rune::TextEdit::new(""),
                check_quality: false,
                critique: false,
                event_timings_ms: Vec::new(),
                last_elapsed_ms: None,
                pending_provenance: None,
            },
            gen_tx: None,
            card_editor: None,
            active_swap: None,
            preview_max_index: None,
            player: AnimPlayer::default(),
            preview_rgba: None,
            wall_mode: false,
            wall_tiles: Vec::new(),
            selected_pivot: None,
            ui_dirty: false,
        };
        if conjure_store::locate(root).is_ok() {
            state.screen = Screen::Browse;
            crate::store_io::refresh(&mut state);
            crate::store_io::apply_session(&mut state);
        }
        state
    }

    pub fn preview_opts(&self) -> crate::pixels::PreviewOpts {
        crate::pixels::PreviewOpts {
            backdrop: self.backdrop,
            pixel_grid: self.pixel_grid,
            tile_3x3: self.tile_3x3,
        }
    }

    pub fn set_search_query(&mut self, q: impl Into<String>) {
        self.search_query = q.into();
        self.search_edit = rune::TextEdit::new(&self.search_query);
    }

    pub fn set_new_tag(&mut self, t: impl Into<String>) {
        self.new_tag = t.into();
        self.new_tag_edit = rune::TextEdit::new(&self.new_tag);
    }

    pub fn visible_assets(&self) -> Vec<&AssetRow> {
        let q = self.search_query.trim().to_ascii_lowercase();
        self.assets
            .iter()
            .filter(|a| {
                if let Some(card) = &self.selected_card
                    && &a.card_hash != card
                {
                    return false;
                }
                if let Some(tag) = &self.tag_filter
                    && !a.tags.iter().any(|t| t == tag)
                {
                    return false;
                }
                if !q.is_empty() {
                    let name_match = a.name.to_ascii_lowercase().contains(&q);
                    let tag_match = a.tags.iter().any(|t| t.to_ascii_lowercase().contains(&q));
                    if !name_match && !tag_match {
                        return false;
                    }
                }
                true
            })
            .collect()
    }

    pub fn all_tags(&self) -> Vec<String> {
        let mut set = std::collections::BTreeSet::new();
        for a in &self.assets {
            for t in &a.tags {
                set.insert(t.clone());
            }
        }
        let mut tags: Vec<String> = set.into_iter().collect();
        tags.sort_by(|a, b| conjure_store::natural_cmp(a, b));
        tags
    }

    pub fn to_session(&self) -> crate::session::StudioSession {
        crate::session::StudioSession {
            provider: self.r#gen.provider.as_str().to_string(),
            base_url: self.r#gen.base_url.clone(),
            model: self.r#gen.model.clone(),
            selected_card: self.selected_card.clone(),
            zoom: self.zoom,
            backdrop: self.backdrop.as_str().to_string(),
            pixel_grid: self.pixel_grid,
            tile_3x3: self.tile_3x3,
            export_grid: self.export.grid,
            export_columns: self.export.columns,
            export_scale: self.export.scale,
            export_format: self.export.format.as_str().to_string(),
            export_extrude: self.export.extrude,
            export_padding: self.export.padding,
            check_quality: self.r#gen.check_quality,
            critique: self.r#gen.critique,
        }
    }

    pub fn apply_loaded_session(&mut self, session: &crate::session::StudioSession) {
        self.r#gen.provider = match session.provider.as_str() {
            "opencode" => Provider::OpenCode,
            "offline" => Provider::Offline,
            _ => Provider::Http,
        };
        self.r#gen.set_base_url(&session.base_url);
        self.r#gen.model = session.model.clone();
        if let Some(card_hash) = &session.selected_card {
            if let Some(card_row) = self.cards.iter().find(|c| &c.hash == card_hash) {
                self.selected_card = Some(card_hash.clone());
                self.r#gen.card_hash = Some(card_hash.clone());
                self.r#gen.sync_dims_from_card(&card_row.card);
            } else {
                self.selected_card = None;
            }
        } else {
            self.selected_card = None;
        }
        self.zoom = session.zoom.clamp(1, 8);
        self.backdrop =
            crate::pixels::PreviewBackdrop::parse(&session.backdrop).unwrap_or_default();
        self.pixel_grid = session.pixel_grid;
        self.tile_3x3 = session.tile_3x3;
        self.export.grid = session.export_grid;
        self.export.columns = session.export_columns.max(1);
        self.export.scale = session.export_scale.max(1);
        self.export.format = conjure_export::ExportFormat::parse(&session.export_format)
            .unwrap_or(conjure_export::ExportFormat::Conjure);
        self.export.extrude = session.export_extrude.min(4);
        self.export.padding = session.export_padding.min(16);
        self.r#gen.check_quality = session.check_quality;
        self.r#gen.critique = session.critique;
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use conjure_store::Store;

    use super::*;

    struct TempRoot(PathBuf);

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn temp_root(label: &str) -> TempRoot {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|since| since.as_nanos())
            .unwrap_or(0);
        TempRoot(std::env::temp_dir().join(format!(
            "conjure-app-state-test-{}-{nanos}-{label}",
            std::process::id()
        )))
    }

    #[test]
    fn init_from_without_a_store_lands_on_no_library() {
        let bare = temp_root("bare");
        std::fs::create_dir_all(&bare.0).unwrap();

        let state = AppState::init_from(&bare.0);

        assert!(matches!(state.screen, Screen::NoLibrary));
        assert_eq!(state.root, bare.0);
        assert!(state.cards.is_empty());
        assert!(state.assets.is_empty());
        assert!(state.gen_tx.is_none());
    }

    #[test]
    fn init_from_with_a_store_lands_on_browse() {
        let root = temp_root("store");
        Store::create(&root.0).unwrap();

        let state = AppState::init_from(&root.0);

        assert!(matches!(state.screen, Screen::Browse));
        assert!(state.cards.is_empty());
        assert!(state.assets.is_empty());
    }

    #[test]
    fn defaults_match_the_panel_contract() {
        let bare = temp_root("defaults");
        std::fs::create_dir_all(&bare.0).unwrap();
        let state = AppState::init_from(&bare.0);

        assert_eq!(state.zoom, 1);
        assert_eq!(state.r#gen.provider, Provider::Http);
        assert_eq!(state.r#gen.base_url, "http://localhost:11434/v1");
        assert_eq!(state.r#gen.model, "");
        assert!(state.r#gen.is_sprite);
        assert_eq!((state.r#gen.sprite_w, state.r#gen.sprite_h), (16, 16));
        assert_eq!((state.r#gen.tile_w, state.r#gen.tile_h), (8, 8));
        assert_eq!(state.r#gen.tile_count, 3);
        assert_eq!(state.r#gen.state, RunState::Idle);
        assert!(state.r#gen.events.is_empty());
        assert_eq!(state.r#gen.note, None);
        assert!(!state.r#gen.used_fallback);
        assert!(state.r#gen.pending.is_none());
        assert!(!state.export.grid);
        assert_eq!(state.export.scale, 1);
        assert_eq!(state.export.message, None);
    }
}
