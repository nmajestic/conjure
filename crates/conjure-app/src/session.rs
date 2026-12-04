use std::path::{Path, PathBuf};

pub const SESSION_FILE: &str = "studio-session.json";
pub const DEFAULT_BASE_URL: &str = "http://localhost:11434/v1";

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StudioSession {
    pub provider: String,
    pub base_url: String,
    pub model: String,
    pub selected_card: Option<String>,
    pub zoom: u32,
    pub backdrop: String,
    pub pixel_grid: bool,
    pub tile_3x3: bool,
    pub export_grid: bool,
    pub export_columns: u32,
    pub export_scale: u32,
    pub export_format: String,
    pub export_extrude: u32,
    pub export_padding: u32,
    pub check_quality: bool,
    pub critique: bool,
}

impl Default for StudioSession {
    fn default() -> Self {
        Self {
            provider: "http".to_string(),
            base_url: DEFAULT_BASE_URL.to_string(),
            model: String::new(),
            selected_card: None,
            zoom: 1,
            backdrop: "checker".to_string(),
            pixel_grid: false,
            tile_3x3: false,
            export_grid: false,
            export_columns: 4,
            export_scale: 1,
            export_format: "conjure".to_string(),
            export_extrude: 0,
            export_padding: 0,
            check_quality: false,
            critique: false,
        }
    }
}

pub fn session_path(project_root: &Path) -> PathBuf {
    project_root.join(".conjure").join(SESSION_FILE)
}

pub fn is_safe_base_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return true;
    }
    let authority = if let Some((_, rest)) = trimmed.split_once("://") {
        rest.split(['/', '?', '#']).next().unwrap_or("")
    } else {
        trimmed.split(['/', '?', '#']).next().unwrap_or("")
    };
    !authority.contains('@')
}

pub fn load_session(project_root: &Path) -> StudioSession {
    let mut session = StudioSession::default();
    let path = session_path(project_root);
    let Ok(raw) = std::fs::read_to_string(path) else {
        return session;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return session;
    };
    let Some(obj) = value.as_object() else {
        return session;
    };

    if let Some(p) = obj.get("provider").and_then(|v| v.as_str())
        && matches!(p, "http" | "opencode" | "offline")
    {
        session.provider = p.to_string();
    }

    if let Some(url) = obj.get("base_url").and_then(|v| v.as_str())
        && is_safe_base_url(url)
    {
        session.base_url = url.to_string();
    }

    if let Some(m) = obj.get("model").and_then(|v| v.as_str()) {
        session.model = m.to_string();
    }

    if let Some(v) = obj.get("selected_card") {
        if v.is_null() {
            session.selected_card = None;
        } else if let Some(s) = v.as_str() {
            session.selected_card = Some(s.to_string());
        }
    }

    if let Some(z) = obj.get("zoom").and_then(|v| v.as_u64())
        && (1..=8).contains(&z)
    {
        session.zoom = z as u32;
    }

    if let Some(b) = obj.get("backdrop").and_then(|v| v.as_str())
        && matches!(b, "checker" | "dark" | "light" | "magenta")
    {
        session.backdrop = b.to_string();
    }

    if let Some(pg) = obj.get("pixel_grid").and_then(|v| v.as_bool()) {
        session.pixel_grid = pg;
    }

    if let Some(t3) = obj.get("tile_3x3").and_then(|v| v.as_bool()) {
        session.tile_3x3 = t3;
    }

    if let Some(eg) = obj.get("export_grid").and_then(|v| v.as_bool()) {
        session.export_grid = eg;
    }

    if let Some(ec) = obj.get("export_columns").and_then(|v| v.as_u64())
        && (1..=64).contains(&ec)
    {
        session.export_columns = ec as u32;
    }

    if let Some(es) = obj.get("export_scale").and_then(|v| v.as_u64())
        && (1..=16).contains(&es)
    {
        session.export_scale = es as u32;
    }

    if let Some(ef) = obj.get("export_format").and_then(|v| v.as_str())
        && matches!(ef, "conjure" | "godot" | "aseprite" | "unity")
    {
        session.export_format = ef.to_string();
    }

    if let Some(ee) = obj.get("export_extrude").and_then(|v| v.as_u64())
        && (0..=4).contains(&ee)
    {
        session.export_extrude = ee as u32;
    }

    if let Some(ep) = obj.get("export_padding").and_then(|v| v.as_u64())
        && (0..=16).contains(&ep)
    {
        session.export_padding = ep as u32;
    }

    if let Some(cq) = obj.get("check_quality").and_then(|v| v.as_bool()) {
        session.check_quality = cq;
    }

    if let Some(cr) = obj.get("critique").and_then(|v| v.as_bool()) {
        session.critique = cr;
    }

    session
}

pub fn save_session(project_root: &Path, session: &StudioSession) {
    let dir = project_root.join(".conjure");
    if !dir.is_dir() {
        return;
    }

    let safe_base_url = if is_safe_base_url(&session.base_url) {
        session.base_url.as_str()
    } else {
        DEFAULT_BASE_URL
    };

    let payload = serde_json::json!({
        "provider": session.provider,
        "base_url": safe_base_url,
        "model": session.model,
        "selected_card": session.selected_card,
        "zoom": session.zoom,
        "backdrop": session.backdrop,
        "pixel_grid": session.pixel_grid,
        "tile_3x3": session.tile_3x3,
        "export_grid": session.export_grid,
        "export_columns": session.export_columns,
        "export_scale": session.export_scale,
        "export_format": session.export_format,
        "export_extrude": session.export_extrude,
        "export_padding": session.export_padding,
        "check_quality": session.check_quality,
        "critique": session.critique,
    });

    let Ok(bytes) = serde_json::to_vec_pretty(&payload) else {
        return;
    };

    let tmp_path = dir.join(format!(".{SESSION_FILE}.tmp.{}", std::process::id()));
    if std::fs::write(&tmp_path, bytes).is_err() {
        let _ = std::fs::remove_file(&tmp_path);
        return;
    }

    let final_path = session_path(project_root);
    if std::fs::rename(&tmp_path, &final_path).is_err() {
        let _ = std::fs::remove_file(&tmp_path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "conjure_session_test_{name}_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn session_path_is_under_dot_conjure() {
        let root = Path::new("/tmp/my-project");
        assert_eq!(
            session_path(root),
            PathBuf::from("/tmp/my-project/.conjure/studio-session.json")
        );
    }

    #[test]
    fn is_safe_base_url_rejects_credentials() {
        assert!(is_safe_base_url(""));
        assert!(is_safe_base_url("http://localhost:11434/v1"));
        assert!(is_safe_base_url("https://api.openai.com/v1"));
        assert!(!is_safe_base_url("https://user:pass@api.openai.com/v1"));
        assert!(!is_safe_base_url("http://token@localhost:11434/v1"));
    }

    #[test]
    fn save_and_load_roundtrip_and_no_secrets() {
        let root = temp_dir("roundtrip");
        std::fs::create_dir_all(root.join(".conjure")).unwrap();

        let session = StudioSession {
            provider: "opencode".to_string(),
            base_url: "https://user:secret@api.openai.com/v1".to_string(),
            model: "gpt-4o".to_string(),
            selected_card: Some("fantasy-16".to_string()),
            zoom: 4,
            backdrop: "magenta".to_string(),
            pixel_grid: true,
            tile_3x3: true,
            export_grid: true,
            export_columns: 8,
            export_scale: 4,
            export_format: "godot".to_string(),
            export_extrude: 2,
            export_padding: 4,
            check_quality: true,
            critique: true,
        };

        save_session(&root, &session);
        let raw = std::fs::read_to_string(session_path(&root)).unwrap();
        assert!(!raw.contains("user:secret"));

        let loaded = load_session(&root);
        assert_eq!(loaded.provider, "opencode");
        assert_eq!(loaded.base_url, DEFAULT_BASE_URL);
        assert_eq!(loaded.model, "gpt-4o");
        assert_eq!(loaded.selected_card.as_deref(), Some("fantasy-16"));
        assert_eq!(loaded.zoom, 4);
        assert_eq!(loaded.backdrop, "magenta");
        assert!(loaded.pixel_grid);
        assert!(loaded.tile_3x3);
        assert!(loaded.export_grid);
        assert_eq!(loaded.export_columns, 8);
        assert_eq!(loaded.export_scale, 4);
        assert_eq!(loaded.export_format, "godot");
        assert_eq!(loaded.export_extrude, 2);
        assert_eq!(loaded.export_padding, 4);
        assert!(loaded.check_quality);
        assert!(loaded.critique);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn load_session_corrupt_json_returns_defaults() {
        let root = temp_dir("corrupt");
        std::fs::create_dir_all(root.join(".conjure")).unwrap();
        std::fs::write(session_path(&root), "{ not valid json").unwrap();

        assert_eq!(load_session(&root), StudioSession::default());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn load_session_lenient_field_fallback() {
        let root = temp_dir("lenient");
        std::fs::create_dir_all(root.join(".conjure")).unwrap();
        std::fs::write(
            session_path(&root),
            r#"{
                "zoom": 99,
                "export_columns": 65,
                "export_scale": 0,
                "backdrop": "neon",
                "provider": "unknown_provider",
                "base_url": "https://key@example.com/v1",
                "pixel_grid": true,
                "model": "qwen2.5"
            }"#,
        )
        .unwrap();

        let loaded = load_session(&root);
        let def = StudioSession::default();
        assert_eq!(loaded.zoom, def.zoom);
        assert_eq!(loaded.export_columns, def.export_columns);
        assert_eq!(loaded.export_scale, def.export_scale);
        assert_eq!(loaded.backdrop, def.backdrop);
        assert_eq!(loaded.provider, def.provider);
        assert_eq!(loaded.base_url, def.base_url);
        assert!(loaded.pixel_grid);
        assert_eq!(loaded.model, "qwen2.5");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn save_session_skips_when_dot_conjure_missing() {
        let root = temp_dir("no_dir");
        save_session(&root, &StudioSession::default());
        assert!(!session_path(&root).exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
