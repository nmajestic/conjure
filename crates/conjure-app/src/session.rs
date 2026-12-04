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

pub fn session_path(root: &Path) -> PathBuf {
    root.join(".conjure").join(SESSION_FILE)
}

pub fn is_safe_base_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return false;
    }
    let authority = if let Some((_, rest)) = trimmed.split_once("://") {
        rest.split(['/', '?', '#']).next().unwrap_or("")
    } else {
        trimmed.split(['/', '?', '#']).next().unwrap_or("")
    };
    !authority.contains('@')
}

pub fn load_session(root: &Path) -> Option<StudioSession> {
    let path = session_path(root);
    let raw = std::fs::read_to_string(path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let obj = value.as_object()?;

    let mut session = StudioSession::default();

    if let Some(v) = obj.get("selected_hash") {
        if v.is_null() {
            session.selected_hash = None;
        } else if let Some(s) = v.as_str() {
            session.selected_hash = Some(s.to_string());
        }
    }

    if let Some(z) = obj.get("zoom").and_then(|v| v.as_u64()) {
        if (1..=8).contains(&z) {
            session.zoom = z as u32;
        }
    }

    if let Some(b) = obj.get("backdrop").and_then(|v| v.as_str()) {
        if matches!(b, "checker" | "dark" | "light") {
            session.backdrop = b.to_string();
        }
    }

    if let Some(pg) = obj.get("pixel_grid").and_then(|v| v.as_bool()) {
        session.pixel_grid = pg;
    }

    if let Some(t3) = obj.get("tile_3x3").and_then(|v| v.as_bool()) {
        session.tile_3x3 = t3;
    }

    if let Some(sq) = obj.get("search_query").and_then(|v| v.as_str()) {
        session.search_query = sq.to_string();
    }

    if let Some(v) = obj.get("tag_filter") {
        if v.is_null() {
            session.tag_filter = None;
        } else if let Some(s) = v.as_str() {
            session.tag_filter = Some(s.to_string());
        }
    }

    if let Some(p) = obj.get("provider").and_then(|v| v.as_str()) {
        if matches!(
            p,
            "" | "ollama" | "openai" | "anthropic" | "gemini" | "openrouter" | "custom"
        ) {
            session.provider = p.to_string();
        }
    }

    if let Some(m) = obj.get("model").and_then(|v| v.as_str()) {
        session.model = m.to_string();
    }

    if let Some(url) = obj.get("base_url").and_then(|v| v.as_str()) {
        if is_safe_base_url(url) {
            session.base_url = url.to_string();
        }
    }

    if let Some(cq) = obj.get("check_quality").and_then(|v| v.as_bool()) {
        session.check_quality = cq;
    }

    if let Some(cr) = obj.get("critique").and_then(|v| v.as_bool()) {
        session.critique = cr;
    }

    if let Some(tab) = obj.get("tab").and_then(|v| v.as_str()) {
        session.tab = tab.to_string();
    }

    Some(session)
}

pub fn save_session(root: &Path, session: &StudioSession) -> Result<(), String> {
    let dir = root.join(".conjure");
    if !dir.is_dir() {
        return Ok(());
    }

    let safe_base_url = if is_safe_base_url(&session.base_url) {
        session.base_url.as_str()
    } else {
        DEFAULT_BASE_URL
    };

    let payload = serde_json::json!({
        "selected_hash": session.selected_hash,
        "zoom": session.zoom,
        "backdrop": session.backdrop,
        "pixel_grid": session.pixel_grid,
        "tile_3x3": session.tile_3x3,
        "search_query": session.search_query,
        "tag_filter": session.tag_filter,
        "provider": session.provider,
        "model": session.model,
        "base_url": safe_base_url,
        "check_quality": session.check_quality,
        "critique": session.critique,
        "tab": session.tab,
    });

    let Ok(bytes) = serde_json::to_vec_pretty(&payload) else {
        return Ok(());
    };

    let tmp_path = dir.join(format!(".{SESSION_FILE}.tmp.{}", std::process::id()));
    if std::fs::write(&tmp_path, bytes).is_err() {
        let _ = std::fs::remove_file(&tmp_path);
        return Ok(());
    }

    let final_path = session_path(root);
    if std::fs::rename(&tmp_path, &final_path).is_err() {
        let _ = std::fs::remove_file(&tmp_path);
    }

    Ok(())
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
        assert!(is_safe_base_url("http://localhost:11434/v1"));
        assert!(is_safe_base_url("https://api.openai.com/v1"));
        assert!(!is_safe_base_url("https://user:pass@api.openai.com/v1"));
        assert!(!is_safe_base_url("http://token@localhost:11434/v1"));
        assert!(!is_safe_base_url(""));
    }

    #[test]
    fn save_and_load_roundtrip_and_no_secrets() {
        let root = temp_dir("roundtrip");
        std::fs::create_dir_all(root.join(".conjure")).unwrap();

        let session = StudioSession {
            selected_hash: Some("abc123".to_string()),
            zoom: 4,
            backdrop: "dark".to_string(),
            pixel_grid: true,
            tile_3x3: true,
            search_query: "sword".to_string(),
            tag_filter: Some("weapon".to_string()),
            provider: "openai".to_string(),
            model: "gpt-4o".to_string(),
            base_url: "https://user:secret@api.openai.com/v1".to_string(),
            check_quality: true,
            critique: true,
            tab: "generate".to_string(),
        };

        save_session(&root, &session).unwrap();
        let raw = std::fs::read_to_string(session_path(&root)).unwrap();
        assert!(!raw.contains("user:secret"));

        let loaded = load_session(&root).unwrap();
        assert_eq!(loaded.selected_hash.as_deref(), Some("abc123"));
        assert_eq!(loaded.zoom, 4);
        assert_eq!(loaded.backdrop, "dark");
        assert!(loaded.pixel_grid);
        assert!(loaded.tile_3x3);
        assert_eq!(loaded.search_query, "sword");
        assert_eq!(loaded.tag_filter.as_deref(), Some("weapon"));
        assert_eq!(loaded.provider, "openai");
        assert_eq!(loaded.model, "gpt-4o");
        assert_eq!(loaded.base_url, DEFAULT_BASE_URL);
        assert!(loaded.check_quality);
        assert!(loaded.critique);
        assert_eq!(loaded.tab, "generate");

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
                "backdrop": "neon",
                "provider": "unknown_provider",
                "base_url": "https://key@example.com/v1",
                "pixel_grid": true,
                "model": "qwen2.5"
            }"#,
        )
        .unwrap();

        let loaded = load_session(&root).unwrap();
        let def = StudioSession::default();
        assert_eq!(loaded.zoom, def.zoom);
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
        save_session(&root, &StudioSession::default()).unwrap();
        assert!(!session_path(&root).exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
