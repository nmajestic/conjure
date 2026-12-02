//! Specflow Stage 3 frozen acceptance and edge-case tests for
//! `0006-studio-style-card-creator`.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use conjure_core::{
    AssetKind, AssetRequest, Dimensions, Outline, Shading, Style, StyleCard, StyleCardRequest,
    generate,
};
use conjure_store::{ListFilter, Store};
use httpmock::{Method, MockServer};
use rune::tooling::{Args, headless};
use rune::{App, AppSpec, Env, Runtime, Tx};

use conjure_app::r#gen::{GenCommand, apply_discovery, run_offline_card};
use conjure_app::state::{AppState, GenMode, Provider, RunState};
use conjure_app::store_io;

fn nonce() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_nanos())
        .unwrap_or(0)
}

struct TempRoot(PathBuf);

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn temp_root(label: &str) -> TempRoot {
    let dir = std::env::temp_dir().join(format!(
        "conjure-app-style-card-{}-{}-{label}",
        std::process::id(),
        nonce()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    Store::create(&dir).unwrap();
    TempRoot(dir)
}

struct TempScript(PathBuf);

impl Drop for TempScript {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn script_file(body: &str) -> TempScript {
    let path = std::env::temp_dir().join(format!(
        "conjure-app-style-card-script-{}-{}",
        std::process::id(),
        nonce()
    ));
    std::fs::write(&path, body).unwrap();
    TempScript(path)
}

static HEADLESS_LOCK: Mutex<()> = Mutex::new(());

fn headless_lock() -> MutexGuard<'static, ()> {
    HEADLESS_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[derive(Clone, Debug)]
struct Snapshot {
    state: RunState,
    events: Vec<String>,
    note: Option<String>,
    pending_card: Option<StyleCard>,
}

static TRACE: Mutex<Vec<Snapshot>> = Mutex::new(Vec::new());

fn record(s: &mut AppState, _clock: f64, _tx: &mut Tx) -> bool {
    let mut trace = TRACE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    trace.push(Snapshot {
        state: s.r#gen.state,
        events: s.r#gen.events.clone(),
        note: s.r#gen.note.clone(),
        pending_card: s.r#gen.pending_card.clone(),
    });
    false
}

fn runtime_for(root: &Path) -> Runtime<AppState> {
    Runtime::new(
        AppState::init_from(root),
        conjure_app::ui::view,
        (1280.0, 1100.0),
        Env::new(true, 1.0),
    )
}

fn is_inert(rt: &Runtime<AppState>, key: &str) -> bool {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("no element keyed {key:?}"))
        .inert
}

fn element_text(rt: &Runtime<AppState>, key: &str) -> String {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .and_then(|e| e.text)
        .unwrap_or_default()
}

fn has_element(rt: &Runtime<AppState>, key: &str) -> bool {
    rt.elements()
        .into_iter()
        .any(|e| e.key.as_deref() == Some(key))
}

fn tap(rt: &mut Runtime<AppState>, key: &str) {
    let (x, y) = rt
        .find(key)
        .unwrap_or_else(|| panic!("no element keyed {key:?}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
}

fn run_headless(app: App<AppState>, script: &str, frames: usize) -> Vec<Snapshot> {
    TRACE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clear();
    let script = script_file(script);
    let args = Args::parse_from(vec![
        "--script".into(),
        script.0.to_string_lossy().into_owned(),
        "--frames".into(),
        frames.to_string(),
        "--fps".into(),
        "30".into(),
        "--realtime".into(),
        "--scale".into(),
        "1".into(),
    ]);
    headless(app, args);
    TRACE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

fn sample_card_json(id: &str, name: &str, notes: &str) -> String {
    serde_json::json!({
        "id": id,
        "name": name,
        "palette": [
            { "name": "transparent", "hex": "#000000" },
            { "name": "brass", "hex": "#b08d57" },
            { "name": "amber", "hex": "#ffbf00" },
            { "name": "soot", "hex": "#1e1b18" }
        ],
        "grid": { "tile_size": { "w": 16, "h": 16 }, "unit_scale": 1 },
        "style": {
            "outline": "one",
            "outline_color": "#1e1b18",
            "shading": "two_tone",
            "proportions": "chibi_2_head",
            "era": "victorian",
            "theme": "steampunk",
            "notes": notes
        }
    })
    .to_string()
}

fn chat_completion_body(content: &str) -> String {
    serde_json::json!({
        "id": "chatcmpl-test",
        "object": "chat.completion",
        "choices": [{
            "index": 0,
            "message": { "role": "assistant", "content": content },
            "finish_reason": "stop"
        }]
    })
    .to_string()
}

#[test]
fn ac1_mode_toggle_and_new_card_button_preserve_provider_state() {
    let root = temp_root("ac1");
    let mut rt = runtime_for(&root.0);
    {
        let s = &mut rt.state;
        s.r#gen.provider = Provider::Http;
        s.r#gen.set_base_url("http://localhost:1234/v1");
        apply_discovery(
            &mut s.r#gen,
            vec![("http://localhost:1234/v1".into(), "qwen2.5-coder".into())],
            vec![],
        );
        s.r#gen.model = "qwen2.5-coder".into();
    }
    rt.frame(1.0 / 60.0);

    assert_eq!(rt.state.r#gen.mode, GenMode::Asset);
    tap(&mut rt, "library-new-card");
    assert_eq!(rt.state.r#gen.mode, GenMode::StyleCard);
    assert!(has_element(&rt, "card-prompt"));
    assert!(has_element(&rt, "card-gen-run"));
    assert_eq!(rt.state.r#gen.provider, Provider::Http);
    assert_eq!(rt.state.r#gen.base_url, "http://localhost:1234/v1");
    assert_eq!(rt.state.r#gen.model, "qwen2.5-coder");

    tap(&mut rt, "gen-mode-asset");
    assert_eq!(rt.state.r#gen.mode, GenMode::Asset);
    assert!(has_element(&rt, "gen-run"));
    assert_eq!(rt.state.r#gen.provider, Provider::Http);
    assert_eq!(rt.state.r#gen.base_url, "http://localhost:1234/v1");
    assert_eq!(rt.state.r#gen.model, "qwen2.5-coder");

    tap(&mut rt, "gen-mode-card");
    assert_eq!(rt.state.r#gen.mode, GenMode::StyleCard);
    assert!(has_element(&rt, "card-prompt"));
}

#[test]
fn ac2_offline_card_generation_renders_in_inspector() {
    let root = temp_root("ac2");
    let mut rt = runtime_for(&root.0);
    {
        let s = &mut rt.state;
        s.r#gen.provider = Provider::Offline;
        s.r#gen.mode = GenMode::StyleCard;
        s.r#gen.set_card_prompt("steampunk brass clockwork");
        s.r#gen.card_palette_size = 6;
        s.r#gen.card_tile_w = 16;
        s.r#gen.card_tile_h = 16;
    }
    rt.frame(1.0 / 60.0);

    tap(&mut rt, "card-gen-run");

    let pending = rt
        .state
        .r#gen
        .pending_card
        .clone()
        .expect("offline generation should stage pending_card");
    assert_eq!(pending.palette.len(), 6);
    assert_eq!(pending.grid.tile_size.w, 16);
    assert_eq!(pending.grid.tile_size.h, 16);
    assert!(has_element(&rt, "card-inspector"));
    assert_eq!(element_text(&rt, "card-inspector-name"), pending.name);
    assert_eq!(element_text(&rt, "card-inspector-id"), pending.id);
    assert!(element_text(&rt, "card-inspector-status").contains("unsaved preview"));
    assert!(element_text(&rt, "card-inspector-grid").contains("16×16"));
    assert!(
        element_text(&rt, "card-inspector-color-0")
            .to_lowercase()
            .contains("transparent")
    );
    for i in 0..6 {
        assert!(has_element(&rt, &format!("card-inspector-color-{i}")));
    }
    assert!(has_element(&rt, "card-inspector-style"));
    assert!(element_text(&rt, "card-inspector-notes").contains("steampunk brass clockwork"));
}

#[test]
fn ac3_http_card_generation_streams_events_and_handles_failure() {
    let _guard = headless_lock();
    let root = temp_root("ac3");

    // First: 1st reply invalid JSON, 2nd reply valid StyleCard JSON.
    let server = MockServer::start();
    let call_count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = call_count.clone();
    let valid_json = sample_card_json(
        "victorian-steampunk",
        "Victorian Steampunk",
        "Victorian steampunk with brass",
    );
    let _mock_first = server.mock(move |when, then| {
        when.method(Method::POST)
            .path("/chat/completions")
            .is_true(move |_| counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0);
        then.status(200)
            .header("content-type", "application/json")
            .body(chat_completion_body("{not valid json"));
    });
    let _mock = server.mock(move |when, then| {
        when.method(Method::POST).path("/chat/completions");
        then.status(200)
            .header("content-type", "application/json")
            .body(chat_completion_body(&valid_json));
    });

    let root_path = root.0.clone();
    let base_url = server.base_url();
    let spec = AppSpec {
        poll: Some(record),
        ..AppSpec::new(
            "Conjure",
            (1280.0, 1100.0),
            AppState::init,
            conjure_app::ui::view,
        )
    };
    let app = App::new(spec).init(move || {
        let mut s = AppState::init_from(&root_path);
        s.r#gen.provider = Provider::Http;
        s.r#gen.set_base_url(base_url.clone());
        apply_discovery(
            &mut s.r#gen,
            vec![(base_url.clone(), "qwen2.5-coder".into())],
            vec![],
        );
        s.r#gen.model = "qwen2.5-coder".into();
        s.r#gen.mode = GenMode::StyleCard;
        s.r#gen.card_palette_size = 4;
        s.r#gen.set_card_prompt("Victorian steampunk");
        s
    });
    let tx = conjure_app::r#gen::spawn(app.handle());
    app.handle().update(move |s, _| {
        s.gen_tx = Some(tx);
    });

    let trace = run_headless(app, r#"[{"t":0.1,"key":"card-gen-run"}]"#, 120);
    let last = trace.last().expect("trace should have snapshots");
    assert_eq!(last.state, RunState::Passed);
    assert!(last.pending_card.is_some());
    assert!(last.events.iter().any(|e| e.contains("model call")));
    assert!(last.events.iter().any(|e| e.contains("repair turn 1")));
    assert!(last.events.iter().any(|e| e.contains("spec parsed")));
    assert!(last.events.iter().any(|e| e.contains("passed")));

    // Second: mock server returns invalid JSON on every attempt -> Failed, no pending card.
    let fail_server = MockServer::start();
    let _fail_mock = fail_server.mock(|when, then| {
        when.method(Method::POST).path("/chat/completions");
        then.status(200)
            .header("content-type", "application/json")
            .body(chat_completion_body("{still invalid json"));
    });

    let root_path2 = root.0.clone();
    let fail_url = fail_server.base_url();
    let spec2 = AppSpec {
        poll: Some(record),
        ..AppSpec::new(
            "Conjure",
            (1280.0, 1100.0),
            AppState::init,
            conjure_app::ui::view,
        )
    };
    let app2 = App::new(spec2).init(move || {
        let mut s = AppState::init_from(&root_path2);
        s.r#gen.provider = Provider::Http;
        s.r#gen.set_base_url(fail_url.clone());
        apply_discovery(
            &mut s.r#gen,
            vec![(fail_url.clone(), "qwen2.5-coder".into())],
            vec![],
        );
        s.r#gen.model = "qwen2.5-coder".into();
        s.r#gen.mode = GenMode::StyleCard;
        s.r#gen.card_palette_size = 4;
        s.r#gen.set_card_prompt("Victorian steampunk");
        s
    });
    let tx2 = conjure_app::r#gen::spawn(app2.handle());
    app2.handle().update(move |s, _| {
        s.gen_tx = Some(tx2);
    });

    let trace2 = run_headless(app2, r#"[{"t":0.1,"key":"card-gen-run"}]"#, 150);
    let last2 = trace2.last().expect("trace2 should have snapshots");
    assert_eq!(last2.state, RunState::Failed);
    assert!(last2.pending_card.is_none());
    assert!(last2.note.as_deref().is_some_and(|n| !n.is_empty()));
}

#[test]
fn ac4_save_pending_card_syncs_library_generate_and_is_idempotent() {
    let root = temp_root("ac4");
    let mut rt = runtime_for(&root.0);
    run_offline_card(
        &mut rt.state,
        StyleCardRequest {
            prompt: "coral reef".into(),
            palette_size: Some(4),
            tile_size: Some(Dimensions { w: 16, h: 16 }),
        },
    );
    rt.frame(1.0 / 60.0);

    let pending_id = rt.state.r#gen.pending_card.as_ref().unwrap().id.clone();
    tap(&mut rt, "card-inspector-save");

    assert!(rt.state.r#gen.pending_card.is_none());
    assert_eq!(rt.state.r#gen.mode, GenMode::Asset);
    assert_eq!(rt.state.cards.len(), 1);
    assert_eq!(rt.state.cards[0].id, pending_id);
    assert_eq!(
        rt.state.selected_card.as_deref(),
        Some(rt.state.cards[0].hash.as_str())
    );
    assert_eq!(
        rt.state.r#gen.card_hash.as_deref(),
        Some(rt.state.cards[0].hash.as_str())
    );
    assert!(element_text(&rt, "card-inspector-status").contains("saved"));

    // Saving an identical card again is idempotent (no duplicate card row).
    let saved_card = rt.state.cards[0].card.clone();
    rt.state.r#gen.pending_card = Some(saved_card);
    store_io::save_pending_card(&mut rt.state);
    assert_eq!(rt.state.cards.len(), 1);
    let store = Store::open(&root.0).unwrap();
    assert_eq!(store.list_cards().unwrap().len(), 1);
}

#[test]
fn ac5_saved_card_inspector_and_asset_preview_switching() {
    let root = temp_root("ac5");
    let store = Store::open(&root.0).unwrap();
    let card: StyleCard = serde_json::from_str(&sample_card_json(
        "brass-guild",
        "Brass Guild",
        "Warm brass and amber glow",
    ))
    .unwrap();
    let card_hash = store.save_card(&card).unwrap();
    let request = AssetRequest {
        kind: AssetKind::Sprite {
            size: Dimensions { w: 16, h: 16 },
        },
        name: "gear".into(),
        prompt: None,
        style_card: card.clone(),
    };
    let assets = generate(&request, 42);
    let asset_hash = store.save_assets(&request, &assets).unwrap()[0].clone();
    drop(store);

    let mut rt = runtime_for(&root.0);
    rt.frame(1.0 / 60.0);

    tap(&mut rt, &format!("browse-card-{}", &card_hash[..8]));
    assert!(has_element(&rt, "card-inspector"));
    assert_eq!(element_text(&rt, "card-inspector-name"), "Brass Guild");
    assert!(
        element_text(&rt, "card-inspector-color-0")
            .to_lowercase()
            .contains("transparent")
    );
    assert!(element_text(&rt, "card-inspector-color-1").contains("#b08d57"));
    assert!(element_text(&rt, "card-inspector-notes").contains("Warm brass and amber glow"));

    tap(&mut rt, &format!("browse-asset-{}", &asset_hash[..8]));
    assert!(!has_element(&rt, "card-inspector"));
    assert!(rt.state.preview.is_some());
}

#[test]
fn ac6_cancel_discard_and_project_switch_clear_pending_card() {
    let root_a = temp_root("ac6-a");
    let root_b = temp_root("ac6-b");
    let mut rt = runtime_for(&root_a.0);

    // Discard clears pending card.
    run_offline_card(
        &mut rt.state,
        StyleCardRequest {
            prompt: "desert oasis".into(),
            palette_size: Some(4),
            tile_size: Some(Dimensions { w: 16, h: 16 }),
        },
    );
    rt.frame(1.0 / 60.0);
    assert!(rt.state.r#gen.pending_card.is_some());
    tap(&mut rt, "card-inspector-discard");
    assert!(rt.state.r#gen.pending_card.is_none());
    assert!(!has_element(&rt, "card-inspector"));

    // Cancel aborts in-flight card generation and returns to Idle.
    let (tx, _rx) = std::sync::mpsc::channel();
    {
        let s = &mut rt.state;
        s.r#gen.mode = GenMode::StyleCard;
        s.r#gen.state = RunState::Running;
        s.r#gen.note = Some("running".into());
        s.gen_tx = Some(tx);
    }
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    tap(&mut rt, "gen-cancel");
    assert_eq!(rt.state.r#gen.state, RunState::Idle);
    assert!(rt.state.r#gen.pending_card.is_none());

    // Project switch clears pending_card, events, and note.
    run_offline_card(
        &mut rt.state,
        StyleCardRequest {
            prompt: "project a card".into(),
            palette_size: Some(4),
            tile_size: Some(Dimensions { w: 16, h: 16 }),
        },
    );
    assert!(rt.state.r#gen.pending_card.is_some());
    store_io::open_project(&mut rt.state, &root_b.0);
    assert!(rt.state.r#gen.pending_card.is_none());
    assert!(rt.state.r#gen.events.is_empty());
    assert!(rt.state.r#gen.note.is_none());
    let store_b = Store::open(&root_b.0).unwrap();
    assert!(store_b.list_cards().unwrap().is_empty());
    assert!(
        store_b
            .list_assets(&ListFilter { tag: None })
            .unwrap()
            .is_empty()
    );
}

#[test]
fn e1_blank_style_prompt_shows_notice_without_calling_model() {
    let root = temp_root("e1");
    let mut rt = runtime_for(&root.0);
    {
        let s = &mut rt.state;
        s.r#gen.provider = Provider::Offline;
        s.r#gen.mode = GenMode::StyleCard;
        s.r#gen.set_card_prompt("   ");
    }
    rt.frame(1.0 / 60.0);

    tap(&mut rt, "card-gen-run");
    assert_eq!(rt.state.notice.as_deref(), Some("style prompt is required"));
    assert!(rt.state.r#gen.pending_card.is_none());
    assert_eq!(rt.state.r#gen.state, RunState::Idle);
}

#[test]
fn e2_empty_models_disables_generate_card_until_offline() {
    let root = temp_root("e2");
    let mut rt = runtime_for(&root.0);
    {
        let s = &mut rt.state;
        s.r#gen.mode = GenMode::StyleCard;
        s.r#gen.provider = Provider::Http;
        apply_discovery(&mut s.r#gen, vec![], vec![]);
    }
    rt.frame(1.0 / 60.0);

    assert!(is_inert(&rt, "card-gen-run"));
    assert!(has_element(&rt, "gen-setup-help"));

    tap(&mut rt, "gen-provider-opencode");
    assert!(is_inert(&rt, "card-gen-run"));

    tap(&mut rt, "gen-provider-offline");
    assert!(!is_inert(&rt, "card-gen-run"));
}

#[test]
fn e3_e4_card_steppers_clamp_and_regenerate_replaces_pending() {
    let root = temp_root("e3-e4");
    let mut rt = runtime_for(&root.0);
    {
        let s = &mut rt.state;
        s.r#gen.provider = Provider::Offline;
        s.r#gen.mode = GenMode::StyleCard;
        s.r#gen.card_palette_size = 2;
        s.r#gen.card_tile_w = 1;
        s.r#gen.card_tile_h = 128;
    }
    rt.frame(1.0 / 60.0);

    tap(&mut rt, "card-palette-minus");
    assert_eq!(rt.state.r#gen.card_palette_size, 2);
    rt.state.r#gen.card_palette_size = 32;
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    tap(&mut rt, "card-palette-plus");
    assert_eq!(rt.state.r#gen.card_palette_size, 32);

    tap(&mut rt, "card-w-minus");
    assert_eq!(rt.state.r#gen.card_tile_w, 1);
    tap(&mut rt, "card-h-plus");
    assert_eq!(rt.state.r#gen.card_tile_h, 128);

    // E-4: regenerating replaces pending_card without saving the prior card.
    rt.state.r#gen.set_card_prompt("first theme");
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    tap(&mut rt, "card-gen-run");
    let first_id = rt.state.r#gen.pending_card.as_ref().unwrap().id.clone();

    rt.state.r#gen.set_card_prompt("second theme");
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    tap(&mut rt, "card-gen-run");
    let second_id = rt.state.r#gen.pending_card.as_ref().unwrap().id.clone();

    assert_ne!(first_id, second_id);
    assert!(rt.state.cards.is_empty());
    let _ = (
        Outline::One,
        Shading::TwoTone,
        Style {
            outline: Outline::One,
            outline_color: "#1e1b18".to_string(),
            shading: Shading::TwoTone,
            proportions: "chibi".to_string(),
            era: "16-bit".to_string(),
            theme: "test".to_string(),
            notes: None,
        },
    );
    let _ = GenCommand::Cancel;
}
