//! Specflow Stage 3 frozen acceptance and edge-case tests for
//! `0003-starter-cards-and-offline-gen`.

use std::io::Write as _;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use conjure_core::verify_request;
use conjure_store::{ListFilter, Store};
use httpmock::{Method, MockServer};
use rune::tooling::{Args, headless};
use rune::{App, AppSpec, Env, Runtime, Tx};

use conjure_app::r#gen::{
    apply_discovery, discovery_urls, offline_seed, run_offline, spawn as spawn_gen,
};
use conjure_app::state::{AppState, RunState};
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
        "conjure-app-starter-offline-{}-{}-{label}",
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
        "conjure-app-starter-script-{}-{}",
        std::process::id(),
        nonce()
    ));
    std::fs::write(&path, body).unwrap();
    TempScript(path)
}

struct Stub {
    path: PathBuf,
    dir: PathBuf,
}

impl Drop for Stub {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn write_stub(label: &str, body: &str) -> Stub {
    let dir = std::env::temp_dir().join(format!(
        "conjure-app-starter-stub-{}-{}-{label}",
        std::process::id(),
        nonce()
    ));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("stub.sh");
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o755)
        .open(&path)
        .unwrap();
    file.write_all(body.as_bytes()).unwrap();
    file.sync_all().unwrap();
    drop(file);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    Stub { path, dir }
}

struct EnvVar {
    key: &'static str,
    original: Option<String>,
}

impl Drop for EnvVar {
    fn drop(&mut self) {
        match &self.original {
            Some(value) => unsafe { std::env::set_var(self.key, value) },
            None => unsafe { std::env::remove_var(self.key) },
        }
    }
}

fn set_env_var(key: &'static str, value: &str) -> EnvVar {
    let original = std::env::var(key).ok();
    unsafe { std::env::set_var(key, value) };
    EnvVar { key, original }
}

static GEN_LOCK: Mutex<()> = Mutex::new(());

fn gen_lock() -> MutexGuard<'static, ()> {
    GEN_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[derive(Clone, Debug)]
struct Snapshot {
    models: Vec<String>,
    opencode_models: Vec<String>,
}

mod support;

static TRACE: Mutex<Vec<Snapshot>> = Mutex::new(Vec::new());
static FRAME_TIMER: support::FrameTimer = support::FrameTimer::new();

fn record(s: &mut AppState, _clock: f64, _tx: &mut Tx) -> bool {
    FRAME_TIMER.mark_frame();
    let mut trace = TRACE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    trace.push(Snapshot {
        models: s.r#gen.models.iter().map(|m| m.1.clone()).collect(),
        opencode_models: s.r#gen.opencode_models.clone(),
    });
    false
}

fn gen_app(root: &Path, base_url: &str) -> App<AppState> {
    let spec = AppSpec {
        poll: Some(record),
        ..AppSpec::new(
            "Conjure",
            (1100.0, 760.0),
            AppState::init,
            conjure_app::ui::view,
        )
    };
    let root = root.to_path_buf();
    let base_url = base_url.to_string();
    App::new(spec).init(move || {
        let mut state = AppState::init_from(&root);
        state.r#gen.set_base_url(base_url.clone());
        state
    })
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
    FRAME_TIMER.reset();
    headless(app, args);
    let trace = TRACE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    assert!(!trace.is_empty(), "the poll recorder saw no frames");
    support::check_frame_loop_bound(
        FRAME_TIMER.elapsed_since_first_frame(Instant::now()),
        Duration::from_secs(10),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    trace
}

fn hash8(hash: &str) -> &str {
    &hash[..hash.len().min(8)]
}

fn runtime_for(root: &Path) -> Runtime<AppState> {
    Runtime::new(
        AppState::init_from(root),
        conjure_app::ui::view,
        (1100.0, 760.0),
        Env::new(true, 1.0),
    )
}

fn is_inert(rt: &Runtime<AppState>, key: &str) -> bool {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .expect("element should exist")
        .inert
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

#[test]
fn ac2_starter_card_button_saves_selects_and_syncs_generate() {
    let root = temp_root("ac2");
    let mut rt = runtime_for(&root.0);
    rt.frame(0.0);

    tap(&mut rt, "starter-card-dungeon-16bit");

    let store = Store::open(&root.0).unwrap();
    let stored_cards = store.list_cards().unwrap();
    assert_eq!(stored_cards.len(), 1);
    let hash = stored_cards[0].hash.clone();

    assert_eq!(rt.state.cards.len(), 1);
    assert!(!rt.state.cards[0].palette.is_empty());
    assert!(
        rt.find(&format!("browse-card-{}", hash8(&hash))).is_some(),
        "Library should render browse-card-<hash8>"
    );
    assert_eq!(rt.state.selected_card.as_deref(), Some(hash.as_str()));
    assert_eq!(rt.state.r#gen.card_hash.as_deref(), Some(hash.as_str()));
}

#[test]
fn ac3_provider_switching_preserves_http_base_url() {
    let root = temp_root("ac3");
    let mut rt = runtime_for(&root.0);
    rt.state.r#gen.set_base_url("http://localhost:1234/v1");
    rt.frame(0.0);

    tap(&mut rt, "gen-provider-opencode");
    assert_eq!(rt.state.r#gen.provider_name(), "opencode");

    tap(&mut rt, "gen-provider-offline");
    assert_eq!(rt.state.r#gen.provider_name(), "offline");

    tap(&mut rt, "gen-provider-http");
    assert_eq!(rt.state.r#gen.provider_name(), "http");
    assert_eq!(rt.state.r#gen.base_url, "http://localhost:1234/v1");
}

#[test]
fn ac4_editable_http_url_probed_on_refresh_models() {
    let _guard = gen_lock();
    let root = temp_root("ac4");
    let mut rt = runtime_for(&root.0);
    rt.state.r#gen.set_base_url("");
    rt.frame(0.0);
    tap(&mut rt, "gen-baseurl");
    rt.paste("http://127.0.0.1:4321/v1");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.r#gen.base_url, "http://127.0.0.1:4321/v1");

    let server = MockServer::start();
    let models_mock = server.mock(|when, then| {
        when.method(Method::GET).path("/v1/models");
        then.status(200)
            .header("content-type", "application/json")
            .body(r#"{"data":[{"id":"custom-local-model"}]}"#);
    });
    let custom_url = format!("{}/v1", server.base_url());

    let stub = write_stub("ac4-no-opencode", "#!/bin/sh\nexit 1\n");
    let _env = set_env_var("CONJURE_OPENCODE_BIN", &stub.path.to_string_lossy());

    let app = gen_app(&root.0, &custom_url);
    let handle = app.handle();
    let tx = spawn_gen(handle.clone());
    handle.update(move |s, _| {
        s.gen_tx = Some(tx);
    });

    let trace = run_headless(app, r#"[{"t":0.1,"key":"gen-refresh-models"}]"#, 90);
    models_mock.assert();
    assert!(
        trace
            .iter()
            .any(|s| s.models.iter().any(|id| id == "custom-local-model")),
        "expected custom-local-model in discovered models"
    );

    let urls = discovery_urls(Some("http://user:pass@127.0.0.1:9999/v1"));
    assert!(
        !urls.iter().any(|u| u.contains("user:pass")),
        "credentialed URL must not be included in discovery_urls"
    );
}

#[test]
fn ac5_discovery_auto_selects_model_without_hijacking_offline() {
    let root = temp_root("ac5");
    let mut rt = runtime_for(&root.0);
    rt.state.r#gen.set_base_url("http://127.0.0.1:11434/v1");
    rt.state.r#gen.note = Some("no local model servers and no opencode models found".into());
    rt.frame(0.0);

    // (a) HTTP models matching base_url preferred & auto-selected, stale note cleared.
    let http_models = vec![
        ("http://127.0.0.1:9999/v1".into(), "other-model".into()),
        ("http://127.0.0.1:11434/v1".into(), "preferred-model".into()),
    ];
    apply_discovery(&mut rt.state.r#gen, http_models, vec![]);
    assert_eq!(rt.state.r#gen.provider_name(), "http");
    assert_eq!(rt.state.r#gen.model, "preferred-model");
    assert_eq!(rt.state.r#gen.base_url, "http://127.0.0.1:11434/v1");
    assert!(rt.state.r#gen.note.is_none());

    // (b) Fallback to OpenCode when 0 HTTP models while preserving base_url.
    rt.state.r#gen.model.clear();
    rt.state.r#gen.set_base_url("http://127.0.0.1:1234/v1");
    apply_discovery(
        &mut rt.state.r#gen,
        vec![],
        vec!["opencode/pixel-model".into()],
    );
    assert_eq!(rt.state.r#gen.provider_name(), "opencode");
    assert_eq!(rt.state.r#gen.model, "opencode/pixel-model");
    assert_eq!(rt.state.r#gen.base_url, "http://127.0.0.1:1234/v1");

    // (c) When on "offline", apply_discovery leaves provider_name() == "offline".
    tap(&mut rt, "gen-provider-offline");
    assert_eq!(rt.state.r#gen.provider_name(), "offline");
    apply_discovery(
        &mut rt.state.r#gen,
        vec![("http://127.0.0.1:11434/v1".into(), "http-model".into())],
        vec!["opencode/pixel-model".into()],
    );
    assert_eq!(rt.state.r#gen.provider_name(), "offline");
}

#[test]
fn ac6_empty_discovery_shows_setup_guidance_and_disables_run() {
    let root = temp_root("ac6");
    let mut rt = runtime_for(&root.0);
    rt.state.r#gen.set_base_url("");
    rt.state.r#gen.models.clear();
    rt.state.r#gen.opencode_models.clear();
    rt.frame(0.0);

    assert!(rt.find("gen-setup-help").is_some());
    assert!(rt.find("gen-run").is_some());
    assert!(is_inert(&rt, "gen-run"));

    let help_text = element_text(&rt, "gen-setup-help").to_lowercase();
    assert!(
        help_text.contains("ollama") || help_text.contains("lm studio"),
        "setup guidance should mention Ollama or LM Studio: {help_text:?}"
    );
    assert!(
        help_text.contains("opencode"),
        "setup guidance should mention OpenCode: {help_text:?}"
    );
    assert!(
        help_text.contains("offline"),
        "setup guidance should mention Offline: {help_text:?}"
    );

    tap(&mut rt, "gen-provider-opencode");
    assert!(rt.find("gen-setup-help").is_some());
    assert!(is_inert(&rt, "gen-run"));
}

#[test]
fn ac7_offline_provider_generates_deterministic_verified_assets_and_saves() {
    let root = temp_root("ac7");
    let mut rt = runtime_for(&root.0);
    rt.state.r#gen.set_base_url("");
    rt.state.r#gen.models.clear();
    rt.state.r#gen.opencode_models.clear();
    store_io::add_starter_card(&mut rt.state, "dungeon-16bit");
    rt.frame(0.0);

    tap(&mut rt, "gen-provider-offline");
    rt.state.r#gen.name = "slime".into();
    rt.frame(0.0);

    assert!(!is_inert(&rt, "gen-run"));
    tap(&mut rt, "gen-run");

    assert_eq!(rt.state.r#gen.state, RunState::Passed);
    let pending = rt
        .state
        .r#gen
        .pending
        .as_ref()
        .expect("offline run should populate pending");
    assert!(pending.used_fallback);
    let note = rt
        .state
        .r#gen
        .note
        .as_deref()
        .unwrap_or_default()
        .to_lowercase();
    assert!(
        note.contains("placeholder"),
        "offline note should mention placeholder: {note:?}"
    );
    assert!(verify_request(&pending.request, &pending.assets).passed);

    let seed = offline_seed(&pending.request);
    assert_eq!(seed, offline_seed(&pending.request));
    let mut second = AppState::init_from(&root.0);
    run_offline(&mut second, pending.request.clone());
    assert_eq!(
        pending.assets,
        second.r#gen.pending.as_ref().unwrap().assets
    );

    tap(&mut rt, "gen-save");
    let store = Store::open(&root.0).unwrap();
    let stored_assets = store.list_assets(&ListFilter { tag: None }).unwrap();
    assert!(!stored_assets.is_empty());
    assert!(!rt.state.assets.is_empty());
}

#[test]
fn e1_readding_existing_starter_card_is_idempotent() {
    let root = temp_root("e1");
    let mut rt = runtime_for(&root.0);
    rt.frame(0.0);

    tap(&mut rt, "starter-card-gameboy-4color");
    let first_hash = rt.state.selected_card.clone().unwrap();

    tap(&mut rt, "starter-card-gameboy-4color");

    let store = Store::open(&root.0).unwrap();
    assert_eq!(store.list_cards().unwrap().len(), 1);
    assert_eq!(rt.state.cards.len(), 1);
    assert_eq!(rt.state.selected_card.as_deref(), Some(first_hash.as_str()));
    assert_eq!(
        rt.state.r#gen.card_hash.as_deref(),
        Some(first_hash.as_str())
    );
}

#[test]
fn e2_refresh_with_empty_or_unreachable_custom_url_is_safe() {
    let _guard = gen_lock();
    let default_urls = discovery_urls(None);
    assert_eq!(discovery_urls(Some("")), default_urls);
    assert_eq!(discovery_urls(Some("   ")), default_urls);
    assert_eq!(discovery_urls(Some("not-a-url")), default_urls);

    let root = temp_root("e2");
    let stub = write_stub("e2-no-opencode", "#!/bin/sh\nexit 1\n");
    let _env = set_env_var("CONJURE_OPENCODE_BIN", &stub.path.to_string_lossy());

    let app = gen_app(&root.0, "http://127.0.0.1:9/v1");
    let handle = app.handle();
    let tx = spawn_gen(handle.clone());
    handle.update(move |s, _| {
        s.gen_tx = Some(tx);
    });

    let trace = run_headless(app, r#"[{"t":0.1,"key":"gen-refresh-models"}]"#, 90);
    let last = trace.last().unwrap();
    assert!(last.models.is_empty());
    assert!(last.opencode_models.is_empty());

    let mut rt = runtime_for(&root.0);
    rt.state.r#gen.set_base_url("http://127.0.0.1:9/v1");
    rt.frame(0.0);
    assert!(rt.find("gen-setup-help").is_some());
}
