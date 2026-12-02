//! Specflow Stage 3 frozen acceptance and edge-case tests for
//! `0009-consistency-and-refinement`.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use conjure_core::{
    AssetKind, AssetRequest, Dimensions, Grid, Outline, PaletteColor, Shading, Style, StyleCard,
    generate,
};
use conjure_store::{ListFilter, Store};
use httpmock::{Method, MockServer};
use rune::tooling::{Args, headless};
use rune::{App, AppSpec, Env, Runtime, Tx};

use conjure_app::r#gen::apply_discovery;
use conjure_app::pixels::compose;
use conjure_app::state::{AppState, Generated, Provider, RunState};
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
        "conjure-app-consistency-refine-{}-{}-{label}",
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
        "conjure-app-consistency-script-{}-{}",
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
    refine_prompt: String,
    has_pending: bool,
    pending_pixels: Option<Vec<u8>>,
}

static TRACE: Mutex<Vec<Snapshot>> = Mutex::new(Vec::new());

fn record(s: &mut AppState, _clock: f64, _tx: &mut Tx) -> bool {
    let mut trace = TRACE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    trace.push(Snapshot {
        state: s.r#gen.state,
        refine_prompt: s.r#gen.refine_prompt.clone(),
        has_pending: s.r#gen.pending.is_some(),
        pending_pixels: s
            .r#gen
            .pending
            .as_ref()
            .and_then(|p| p.assets.first())
            .map(|a| a.pixels.clone()),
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

fn has_element(rt: &Runtime<AppState>, key: &str) -> bool {
    rt.elements()
        .into_iter()
        .any(|e| e.key.as_deref() == Some(key))
}

fn element_text(rt: &Runtime<AppState>, key: &str) -> String {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .and_then(|e| e.text)
        .unwrap_or_default()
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

fn run_headless(app: App<AppState>, script_json: &str, frames: u64) -> Vec<Snapshot> {
    TRACE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clear();
    let script = script_file(script_json);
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

fn sample_card(name: &str, w: u32, h: u32) -> StyleCard {
    StyleCard {
        id: name.to_string(),
        name: name.to_string(),
        palette: vec![
            PaletteColor {
                hex: "#0f380f".into(),
                name: "dark".into(),
            },
            PaletteColor {
                hex: "#306230".into(),
                name: "mid".into(),
            },
            PaletteColor {
                hex: "#8bac0f".into(),
                name: "light".into(),
            },
            PaletteColor {
                hex: "#9bbc0f".into(),
                name: "bright".into(),
            },
        ],
        grid: Grid {
            tile_size: Dimensions { w, h },
            unit_scale: 1,
        },
        style: Style {
            outline: Outline::None,
            outline_color: "#0f380f".into(),
            shading: Shading::Flat,
            proportions: "chibi".into(),
            era: "8-bit".into(),
            theme: "retro".into(),
            notes: None,
        },
    }
}

fn chat_completion_body(content: &str) -> String {
    serde_json::json!({
        "choices": [
            {
                "message": {
                    "content": content
                }
            }
        ]
    })
    .to_string()
}

fn compact_spec_json_4x4(id: &str, row0: &str) -> String {
    serde_json::json!({
        "id": id,
        "kind": "sprite",
        "size": { "w": 4, "h": 4 },
        "palette": ["#0f380f", "#306230", "#8bac0f", "#9bbc0f"],
        "pixels": [row0, "0123", "0123", "0000"],
        "tags": ["hero"]
    })
    .to_string()
}

fn compact_spec_json_16x16(id: &str) -> String {
    let row = "0123012301230123";
    let pixels = vec![row; 16];
    serde_json::json!({
        "id": id,
        "kind": "sprite",
        "size": { "w": 16, "h": 16 },
        "palette": ["#0f380f", "#306230", "#8bac0f", "#9bbc0f"],
        "pixels": pixels,
        "tags": ["hero"]
    })
    .to_string()
}

fn make_pending_4x4(card: &StyleCard, prompt: &str, used_fallback: bool) -> Generated {
    let req = AssetRequest {
        name: prompt.into(),
        prompt: Some(prompt.into()),
        kind: AssetKind::Sprite {
            size: Dimensions { w: 4, h: 4 },
        },
        style_card: card.clone(),
    };
    let assets = generate(&req, 7);
    Generated {
        request: req,
        assets,
        used_fallback,
    }
}

#[test]
fn ac6_auto_style_exemplars_toggle_filters_card_and_size_and_respects_off() {
    let _guard = headless_lock();
    let root = temp_root("ac6");
    let store = Store::open(&root.0).unwrap();

    let card_a = sample_card("card-a", 16, 16);
    let card_b = sample_card("card-b", 8, 8);
    let card_a_hash = store.save_card(&card_a).unwrap();
    let card_b_hash = store.save_card(&card_b).unwrap();

    let req_a1 = AssetRequest {
        name: "hero-a1".into(),
        prompt: Some("hero-a1".into()),
        kind: AssetKind::Sprite {
            size: Dimensions { w: 16, h: 16 },
        },
        style_card: card_a.clone(),
    };
    let req_a2 = AssetRequest {
        name: "hero-a2".into(),
        prompt: Some("hero-a2".into()),
        kind: AssetKind::Sprite {
            size: Dimensions { w: 16, h: 16 },
        },
        style_card: card_a.clone(),
    };
    let req_a_big = AssetRequest {
        name: "hero-a-big".into(),
        prompt: Some("hero-a-big".into()),
        kind: AssetKind::Sprite {
            size: Dimensions { w: 64, h: 64 },
        },
        style_card: card_a.clone(),
    };
    let req_b1 = AssetRequest {
        name: "slime-b1".into(),
        prompt: Some("slime-b1".into()),
        kind: AssetKind::Sprite {
            size: Dimensions { w: 8, h: 8 },
        },
        style_card: card_b.clone(),
    };

    store.save_assets(&req_a1, &generate(&req_a1, 1)).unwrap();
    store.save_assets(&req_a2, &generate(&req_a2, 2)).unwrap();
    store
        .save_assets(&req_a_big, &generate(&req_a_big, 3))
        .unwrap();
    store.save_assets(&req_b1, &generate(&req_b1, 4)).unwrap();

    let mut rt = runtime_for(&root.0);
    store_io::select_gen_card(&mut rt.state, &card_a_hash);
    rt.frame(1.0 / 60.0);

    assert!(rt.state.r#gen.use_exemplars);
    let toggle_text = element_text(&rt, "gen-use-exemplars");
    assert!(
        toggle_text.contains('2'),
        "expected gen-use-exemplars to show 2 eligible exemplars, got {toggle_text:?}"
    );
    let _ = card_b_hash;

    let captured_bodies: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let captured_clone = captured_bodies.clone();
    let server = MockServer::start();
    let reply_json = compact_spec_json_16x16("new-hero");
    let _mock = server.mock(move |when, then| {
        when.method(Method::POST)
            .path("/chat/completions")
            .is_true(move |req| {
                let body = req.body().to_string();
                captured_clone
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .push(body);
                true
            });
        then.status(200)
            .header("content-type", "application/json")
            .body(chat_completion_body(&reply_json));
    });

    // Run 1: use_exemplars == true -> sends both 16x16 exemplars from card-a, not 64x64 or card-b.
    let root_path = root.0.clone();
    let base_url = server.base_url();
    let card_a_hash_1 = card_a_hash.clone();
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
        store_io::select_gen_card(&mut s, &card_a_hash_1);
        s.r#gen.provider = Provider::Http;
        s.r#gen.set_base_url(base_url.clone());
        apply_discovery(
            &mut s.r#gen,
            vec![(base_url.clone(), "qwen2.5-coder".into())],
            vec![],
        );
        s.r#gen.model = "qwen2.5-coder".into();
        s.r#gen.set_prompt("tiny knight");
        s
    });
    let tx = conjure_app::r#gen::spawn(app.handle());
    app.handle().update(move |s, _| {
        s.gen_tx = Some(tx);
    });
    let trace = run_headless(app, r#"[{"t":0.1,"key":"gen-run"}]"#, 90);
    assert_eq!(trace.last().unwrap().state, RunState::Passed);

    {
        let bodies = captured_bodies.lock().unwrap_or_else(|p| p.into_inner());
        assert_eq!(bodies.len(), 1);
        let req_body = &bodies[0];
        assert!(req_body.contains("reference exemplars"));
        assert!(req_body.contains("hero-a1"));
        assert!(req_body.contains("hero-a2"));
        assert!(!req_body.contains("hero-a-big"));
        assert!(!req_body.contains("slime-b1"));
    }

    // Tap gen-use-exemplars in Runtime to verify toggle off.
    tap(&mut rt, "gen-use-exemplars");
    assert!(!rt.state.r#gen.use_exemplars);

    // Run 2: use_exemplars == false -> sends NO "reference exemplars" section.
    let root_path2 = root.0.clone();
    let base_url2 = server.base_url();
    let card_a_hash_2 = card_a_hash;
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
        store_io::select_gen_card(&mut s, &card_a_hash_2);
        s.r#gen.use_exemplars = false;
        s.r#gen.provider = Provider::Http;
        s.r#gen.set_base_url(base_url2.clone());
        apply_discovery(
            &mut s.r#gen,
            vec![(base_url2.clone(), "qwen2.5-coder".into())],
            vec![],
        );
        s.r#gen.model = "qwen2.5-coder".into();
        s.r#gen.set_prompt("tiny knight");
        s
    });
    let tx2 = conjure_app::r#gen::spawn(app2.handle());
    app2.handle().update(move |s, _| {
        s.gen_tx = Some(tx2);
    });
    let trace2 = run_headless(app2, r#"[{"t":0.1,"key":"gen-run"}]"#, 90);
    assert_eq!(trace2.last().unwrap().state, RunState::Passed);

    let bodies = captured_bodies.lock().unwrap_or_else(|p| p.into_inner());
    assert_eq!(bodies.len(), 2);
    assert!(!bodies[1].contains("reference exemplars"));
}

#[test]
fn ac7_and_e4_refine_pending_and_saved_assets_and_offline_determinism() {
    let _guard = headless_lock();
    let root = temp_root("ac7-e4");
    let store = Store::open(&root.0).unwrap();
    let card = sample_card("retro", 4, 4);
    let card_hash = store.save_card(&card).unwrap();

    // Part 1: Mock HTTP pending refine + chained 2nd refine.
    let captured_bodies: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let captured_clone = captured_bodies.clone();
    let call_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter_first = call_count.clone();
    let server = MockServer::start();

    let turn1_json = compact_spec_json_4x4("staged-sprite", "3333");
    let turn2_json = compact_spec_json_4x4("staged-sprite", "2222");

    let _mock_first = server.mock(move |when, then| {
        when.method(Method::POST)
            .path("/chat/completions")
            .is_true(move |req| {
                let idx = counter_first.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if idx == 0 {
                    captured_clone
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .push(req.body().to_string());
                    true
                } else {
                    false
                }
            });
        then.status(200)
            .header("content-type", "application/json")
            .body(chat_completion_body(&turn1_json));
    });

    let captured_clone2 = captured_bodies.clone();
    let _mock_second = server.mock(move |when, then| {
        when.method(Method::POST)
            .path("/chat/completions")
            .is_true(move |req| {
                captured_clone2
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .push(req.body().to_string());
                true
            });
        then.status(200)
            .header("content-type", "application/json")
            .body(chat_completion_body(&turn2_json));
    });

    let initial_gen = make_pending_4x4(&card, "staged-sprite", false);
    let initial_pixels = initial_gen.assets[0].pixels.clone();

    let root_path = root.0.clone();
    let base_url = server.base_url();
    let card_hash_1 = card_hash.clone();
    let card_1 = card.clone();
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
        store_io::select_gen_card(&mut s, &card_hash_1);
        s.r#gen.provider = Provider::Http;
        s.r#gen.set_base_url(base_url.clone());
        apply_discovery(
            &mut s.r#gen,
            vec![(base_url.clone(), "qwen2.5-coder".into())],
            vec![],
        );
        s.r#gen.model = "qwen2.5-coder".into();
        let g = make_pending_4x4(&card_1, "staged-sprite", false);
        s.r#gen.pending_preview = compose(&g.assets[0], &card_1, 1);
        s.r#gen.pending = Some(g);
        s.r#gen.set_refine_prompt("make the eyes glow gold");
        s
    });
    let tx = conjure_app::r#gen::spawn(app.handle());
    app.handle().update(move |s, _| {
        s.gen_tx = Some(tx);
    });

    let trace1 = run_headless(app, r#"[{"t":0.1,"key":"refine-run"}]"#, 90);
    let last1 = trace1.last().unwrap();
    assert_eq!(last1.state, RunState::Passed);
    assert_ne!(
        last1.pending_pixels.as_ref().unwrap(),
        &initial_pixels,
        "pending pixels should update after turn 1"
    );
    assert_eq!(
        store.list_assets(&ListFilter { tag: None }).unwrap().len(),
        0,
        "0 assets should be written to .conjure/ during pending refine"
    );

    // Chained 2nd refine: set "add a crown" and tap refine-run again.
    let root_path2 = root.0.clone();
    let base_url2 = server.base_url();
    let card_hash_2 = card_hash.clone();
    let card_2 = card.clone();
    let turn1_pixels = last1.pending_pixels.clone().unwrap();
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
        store_io::select_gen_card(&mut s, &card_hash_2);
        s.r#gen.provider = Provider::Http;
        s.r#gen.set_base_url(base_url2.clone());
        apply_discovery(
            &mut s.r#gen,
            vec![(base_url2.clone(), "qwen2.5-coder".into())],
            vec![],
        );
        s.r#gen.model = "qwen2.5-coder".into();
        let mut g = make_pending_4x4(&card_2, "staged-sprite", false);
        g.assets[0].pixels = turn1_pixels.clone();
        s.r#gen.pending_preview = compose(&g.assets[0], &card_2, 1);
        s.r#gen.pending = Some(g);
        s.r#gen.set_refine_prompt("add a crown");
        s
    });
    let tx2 = conjure_app::r#gen::spawn(app2.handle());
    app2.handle().update(move |s, _| {
        s.gen_tx = Some(tx2);
    });
    let trace2 = run_headless(app2, r#"[{"t":0.1,"key":"refine-run"}]"#, 90);
    assert_eq!(trace2.last().unwrap().state, RunState::Passed);

    {
        let bodies = captured_bodies.lock().unwrap_or_else(|p| p.into_inner());
        assert_eq!(bodies.len(), 2);
        assert!(bodies[0].contains("make the eyes glow gold"));
        assert!(bodies[1].contains("add a crown"));
        assert!(bodies[1].contains("3333"));
    }

    // Part 2: Saved asset refine on offline.
    let saved_req = AssetRequest {
        name: "saved-knight".into(),
        prompt: Some("saved-knight".into()),
        kind: AssetKind::Sprite {
            size: Dimensions { w: 4, h: 4 },
        },
        style_card: card.clone(),
    };
    let saved_assets = generate(&saved_req, 11);
    let saved_hash = store.save_assets(&saved_req, &saved_assets).unwrap()[0].clone();

    let mut rt = runtime_for(&root.0);
    store_io::select(&mut rt.state, &saved_hash, "saved-knight");
    rt.frame(1.0 / 60.0);
    assert!(rt.state.preview.is_some());
    assert!(has_element(&rt, "refine-bar"));
    assert!(has_element(&rt, "refine-prompt"));
    assert!(has_element(&rt, "refine-run"));

    rt.state.r#gen.set_refine_prompt("add golden visor");
    tap(&mut rt, "refine-run");

    assert!(has_element(&rt, "pending-asset-preview"));
    assert!(element_text(&rt, "pending-asset-status").contains("unsaved preview"));
    assert!(has_element(&rt, "pending-asset-save"));
    assert!(has_element(&rt, "pending-asset-discard"));
    assert_eq!(
        store.list_assets(&ListFilter { tag: None }).unwrap().len(),
        1
    );

    tap(&mut rt, "pending-asset-save");
    assert_eq!(
        store.list_assets(&ListFilter { tag: None }).unwrap().len(),
        2
    );

    // Part 3: Offline refine determinism (E-4).
    let mut rt_det = runtime_for(&root.0);
    let g1 = make_pending_4x4(&card, "staged-sprite", false);
    rt_det.state.r#gen.pending_preview = compose(&g1.assets[0], &card, 1);
    rt_det.state.r#gen.pending = Some(g1);
    rt_det.state.r#gen.set_refine_prompt("make eyes gold");
    rt_det.frame(1.0 / 60.0);
    tap(&mut rt_det, "refine-run");
    assert!(element_text(&rt_det, "pending-asset-fallback").contains("placeholder fallback"));
    let pixels_gold_1 = rt_det.state.r#gen.pending.as_ref().unwrap().assets[0]
        .pixels
        .clone();

    let g2 = make_pending_4x4(&card, "staged-sprite", false);
    rt_det.state.r#gen.pending_preview = compose(&g2.assets[0], &card, 1);
    rt_det.state.r#gen.pending = Some(g2);
    rt_det.state.r#gen.set_refine_prompt("add blue cape");
    rt_det.frame(1.0 / 60.0);
    tap(&mut rt_det, "refine-run");
    let pixels_cape = rt_det.state.r#gen.pending.as_ref().unwrap().assets[0]
        .pixels
        .clone();
    assert_ne!(pixels_gold_1, pixels_cape);

    let g3 = make_pending_4x4(&card, "staged-sprite", false);
    rt_det.state.r#gen.pending_preview = compose(&g3.assets[0], &card, 1);
    rt_det.state.r#gen.pending = Some(g3);
    rt_det.state.r#gen.set_refine_prompt("make eyes gold");
    rt_det.frame(1.0 / 60.0);
    tap(&mut rt_det, "refine-run");
    let pixels_gold_2 = rt_det.state.r#gen.pending.as_ref().unwrap().assets[0]
        .pixels
        .clone();
    assert_eq!(pixels_gold_1, pixels_gold_2);
}

#[test]
fn e1_and_e5_blank_refine_guard_cancel_and_project_switch_isolation() {
    let _guard = headless_lock();
    let root_a = temp_root("e1-e5-a");
    let root_b = temp_root("e1-e5-b");
    let store_a = Store::open(&root_a.0).unwrap();
    let card = sample_card("retro", 4, 4);
    let card_hash = store_a.save_card(&card).unwrap();

    let staged_gen = make_pending_4x4(&card, "staged", false);
    let staged_pixels = staged_gen.assets[0].pixels.clone();
    let staged_preview = compose(&staged_gen.assets[0], &card, 1).unwrap();

    // 1. Blank refine prompt guard.
    let mut rt = runtime_for(&root_a.0);
    rt.state.r#gen.pending = Some(make_pending_4x4(&card, "staged", false));
    rt.state.r#gen.pending_preview = Some(staged_preview);
    rt.state.r#gen.set_refine_prompt("   ");
    rt.frame(1.0 / 60.0);
    tap(&mut rt, "refine-run");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("refine prompt is required")
    );
    assert_eq!(
        rt.state.r#gen.pending.as_ref().unwrap().assets[0].pixels,
        staged_pixels
    );

    // 2. Slow mock HTTP stub (sleeping 30s) -> gen-cancel aborts run and clears refine state.
    let server = MockServer::start();
    let _slow_mock = server.mock(|when, then| {
        when.method(Method::POST).path("/chat/completions");
        then.status(200)
            .delay(std::time::Duration::from_secs(30))
            .header("content-type", "application/json")
            .body(chat_completion_body(&compact_spec_json_4x4(
                "staged", "1111",
            )));
    });

    let root_path = root_a.0.clone();
    let base_url = server.base_url();
    let card_for_cancel = card.clone();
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
        store_io::select_gen_card(&mut s, &card_hash);
        s.r#gen.provider = Provider::Http;
        s.r#gen.set_base_url(base_url.clone());
        apply_discovery(
            &mut s.r#gen,
            vec![(base_url.clone(), "qwen2.5-coder".into())],
            vec![],
        );
        s.r#gen.model = "qwen2.5-coder".into();
        let g = make_pending_4x4(&card_for_cancel, "staged", false);
        s.r#gen.pending_preview = compose(&g.assets[0], &card_for_cancel, 1);
        s.r#gen.pending = Some(g);
        s.r#gen.set_refine_prompt("make it glow");
        s
    });
    let tx = conjure_app::r#gen::spawn(app.handle());
    app.handle().update(move |s, _| {
        s.gen_tx = Some(tx);
    });
    let trace = run_headless(
        app,
        r#"[{"t":0.1,"key":"refine-run"},{"t":0.4,"key":"gen-cancel"}]"#,
        40,
    );
    let last = trace.last().unwrap();
    assert_eq!(last.state, RunState::Idle);
    assert!(last.refine_prompt.is_empty());
    assert!(!last.has_pending);

    // 3. Project switch isolation (E-5).
    let mut rt_switch = runtime_for(&root_a.0);
    rt_switch.state.r#gen.pending_preview = compose(&staged_gen.assets[0], &card, 1);
    rt_switch.state.r#gen.pending = Some(staged_gen);
    rt_switch.state.r#gen.set_refine_prompt("make it glow");
    store_io::open_project(&mut rt_switch.state, &root_b.0);
    assert!(rt_switch.state.r#gen.refine_prompt.is_empty());
    assert!(rt_switch.state.r#gen.pending.is_none());
    assert!(rt_switch.state.r#gen.pending_preview.is_none());
    let store_b = Store::open(&root_b.0).unwrap();
    assert_eq!(
        store_b
            .list_assets(&ListFilter { tag: None })
            .unwrap()
            .len(),
        0
    );
}
