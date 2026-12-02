//! Specflow Stage 3 frozen acceptance tests for reliability pack (AC3 & AC6).

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use conjure_app::r#gen::{GenCommand, spawn};
use conjure_app::pixels::{CHECKER_DARK, CHECKER_LIGHT, compose_rgba};
use conjure_app::state::{AppState, Provider, RunState};
use conjure_core::style::Dimensions;
use conjure_core::{Asset, AssetKind, AssetRequest, starter_card};
use conjure_export::{ExportOpts, decode_indexed_png, export_png};
use conjure_store::Store;
use rune::App;
use rune::tooling::{Args, headless};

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
        "conjure-app-reliability-pack-{}-{}-{label}",
        std::process::id(),
        nonce()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    TempRoot(dir)
}

#[test]
fn ac3_gameboy_preview_and_png_export_keep_four_shades_opaque() {
    let card = starter_card("gameboy-4color").unwrap();
    let asset = Asset {
        style_card_id: card.id.clone(),
        width: 5,
        height: 1,
        pixels: vec![0, 1, 2, 3, 4],
    };

    let rgba = compose_rgba(&asset, &card, 1).unwrap();
    let p0 = [rgba[0], rgba[1], rgba[2], rgba[3]];
    assert!(
        p0 == CHECKER_LIGHT || p0 == CHECKER_DARK,
        "pixel 0 should be checker background, got {p0:?}"
    );
    let expected_rgba = [
        [0xe0, 0xf8, 0xd0, 255],
        [0x88, 0xc0, 0x70, 255],
        [0x34, 0x68, 0x56, 255],
        [0x0f, 0x38, 0x0f, 255],
    ];
    for (idx, expected) in expected_rgba.iter().enumerate() {
        let off = (idx + 1) * 4;
        let actual = [rgba[off], rgba[off + 1], rgba[off + 2], rgba[off + 3]];
        assert_eq!(actual, *expected, "pixel {} mismatch", idx + 1);
    }

    let bytes = export_png(&card, &[asset], &ExportOpts::default()).unwrap();
    let decoded = decode_indexed_png(&bytes).unwrap();
    assert_eq!(decoded.trns, Some(vec![0]));
    assert_eq!(decoded.palette.len(), 5);
    assert_eq!(
        &decoded.palette[1..=4],
        &[
            [0xe0, 0xf8, 0xd0],
            [0x88, 0xc0, 0x70],
            [0x34, 0x68, 0x56],
            [0x0f, 0x38, 0x0f],
        ]
    );
}

#[test]
fn ac6_studio_discovery_does_not_block_generation() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut buf = [0u8; 1024];
            let _ = stream.read(&mut buf);
            std::thread::sleep(Duration::from_millis(1500));
            let body = r#"{"data":[]}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(resp.as_bytes());
        }
    });

    let root = temp_root("ac6");
    let store = Store::create(&root.0).unwrap();
    let card = starter_card("gameboy-4color").unwrap();
    store.save_card(&card).unwrap();

    let root_path = root.0.clone();
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    let dtx = done_tx.clone();
    let app = App::new(conjure_app::spec()).init(move || AppState::init_from(&root_path));
    let handle = app.handle();
    let tx = spawn(handle.clone());

    let started = Instant::now();
    tx.send(GenCommand::Discover {
        custom_base_url: Some(format!("http://{addr}/v1")),
    })
    .unwrap();
    tx.send(GenCommand::Start {
        run_id: 0,
        provider: Provider::Offline,
        model: String::new(),
        base_url: String::new(),
        request: AssetRequest {
            name: "small potion".into(),
            prompt: Some("small potion".into()),
            kind: AssetKind::Sprite {
                size: Dimensions { w: 16, h: 16 },
            },
            style_card: card,
        },
        context: conjure_agent::GenContext::default(),
    })
    .unwrap();

    // Schedule a check after a few frames; `app.run` drains `handle.update` each frame.
    let checker = std::thread::spawn(move || {
        for _ in 0..40 {
            let tx_c = dtx.clone();
            handle.update(move |s, _| {
                if s.r#gen.state == RunState::Passed {
                    let _ = tx_c.send(Instant::now());
                }
            });
            std::thread::sleep(Duration::from_millis(15));
        }
    });

    let args = Args::parse_from(vec![
        "--frames".into(),
        "30".into(),
        "--fps".into(),
        "30".into(),
        "--realtime".into(),
    ]);
    headless(app, args);
    let _ = checker.join();

    let passed_at = done_rx
        .try_recv()
        .expect("generation did not reach RunState::Passed");
    let elapsed = passed_at.duration_since(started);
    assert!(
        elapsed < Duration::from_millis(800),
        "generation took {elapsed:?}, expected < 800ms"
    );

    drop(tx);
    let _ = server.join();
}
