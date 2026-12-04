use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir(prefix: &str) -> PathBuf {
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "conjure-cli-pack-anim-{prefix}-{}-{id}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_conjure-cli"))
}

fn style_card_json() -> serde_json::Value {
    serde_json::json!({
        "id": "test-card",
        "name": "Test Card",
        "grid": { "tile_size": { "w": 8, "h": 8 }, "unit_scale": 1 },
        "style": {
            "outline": "one",
            "outline_color": "#1a1410",
            "shading": "two_tone",
            "proportions": "chibi",
            "era": "medieval",
            "theme": "fantasy",
            "notes": "crisp"
        },
        "palette": [
            { "name": "transparent", "hex": "#000000" },
            { "name": "moss", "hex": "#4a6b3b" },
            { "name": "stone", "hex": "#7a7a7a" }
        ]
    })
}

type MockServerHandle = (
    String,
    Arc<AtomicUsize>,
    Arc<Mutex<Vec<String>>>,
    thread::JoinHandle<()>,
);

fn spawn_mock_http_sequence(responses: Vec<Option<String>>) -> MockServerHandle {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let count = Arc::new(AtomicUsize::new(0));
    let bodies = Arc::new(Mutex::new(Vec::new()));
    let count_clone = Arc::clone(&count);
    let bodies_clone = Arc::clone(&bodies);

    let handle = thread::spawn(move || {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while std::time::Instant::now() < deadline {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let idx = count_clone.fetch_add(1, Ordering::SeqCst);
                    let mut req_buf = Vec::new();
                    let mut chunk = [0u8; 4096];
                    let mut header_end = None;
                    loop {
                        let n = stream.read(&mut chunk).unwrap_or(0);
                        if n == 0 {
                            break;
                        }
                        req_buf.extend_from_slice(&chunk[..n]);
                        if header_end.is_none() {
                            header_end = req_buf.windows(4).position(|w| w == b"\r\n\r\n");
                        }
                        if let Some(pos) = header_end {
                            let headers = String::from_utf8_lossy(&req_buf[..pos]);
                            let content_len = headers
                                .lines()
                                .find_map(|line| {
                                    let (k, v) = line.split_once(':')?;
                                    k.trim()
                                        .eq_ignore_ascii_case("content-length")
                                        .then(|| v.trim().parse::<usize>().ok())
                                        .flatten()
                                })
                                .unwrap_or(0);
                            if req_buf.len() >= pos + 4 + content_len {
                                let body = String::from_utf8_lossy(
                                    &req_buf[pos + 4..pos + 4 + content_len],
                                )
                                .to_string();
                                bodies_clone.lock().unwrap().push(body);
                                break;
                            }
                        }
                    }
                    let resp_opt = responses
                        .get(idx)
                        .cloned()
                        .unwrap_or_else(|| responses.last().cloned().flatten());
                    match resp_opt {
                        Some(content) => {
                            let body = serde_json::json!({
                                "choices": [{
                                    "message": { "content": content }
                                }]
                            })
                            .to_string();
                            let resp = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                                body.len(),
                                body
                            );
                            let _ = stream.write_all(resp.as_bytes());
                        }
                        None => {
                            let body = r#"{"error":{"message":"mock server failure"}}"#;
                            let resp = format!(
                                "HTTP/1.1 500 Internal Server Error\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                                body.len(),
                                body
                            );
                            let _ = stream.write_all(resp.as_bytes());
                        }
                    }
                    let _ = stream.flush();
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(std::time::Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });

    (format!("http://{addr}/v1"), count, bodies, handle)
}

fn write_json(path: &Path, val: &serde_json::Value) {
    fs::write(path, serde_json::to_string_pretty(val).unwrap()).unwrap();
}

#[test]
fn cli_animation_expand_validate_save_and_export_manifest_parity() {
    let dir = temp_dir("anim-parity");
    let req_path = dir.join("request.json");
    let spec_path = dir.join("spec.json");
    let assets_path = dir.join("assets.json");
    let export_dir = dir.join("export");

    let req = serde_json::json!({
        "name": "torch",
        "prompt": "flickering torch",
        "kind": {
            "type": "animation",
            "size": { "w": 8, "h": 8 },
            "frames": 4,
            "fps": 12,
            "looping": true
        },
        "style_card": style_card_json()
    });
    write_json(&req_path, &req);

    let frame_a = vec![
        "00000000", "00111100", "01222210", "01211210", "01211210", "01222210", "00111100",
        "00000000",
    ];
    let frame_b = vec![
        "00000000", "00122100", "01211210", "01222210", "01222210", "01211210", "00111100",
        "00000000",
    ];
    let spec = serde_json::json!({
        "type": "animation",
        "frames": [frame_a, frame_b, frame_a, frame_b]
    });
    write_json(&spec_path, &spec);

    let expand_out = cli()
        .current_dir(&dir)
        .args([
            "expand",
            req_path.to_str().unwrap(),
            spec_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        expand_out.status.success(),
        "expand failed: {}",
        String::from_utf8_lossy(&expand_out.stderr)
    );
    fs::write(&assets_path, &expand_out.stdout).unwrap();

    let val_out = cli()
        .current_dir(&dir)
        .args([
            "validate",
            req_path.to_str().unwrap(),
            assets_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        val_out.status.success(),
        "validate failed: {}",
        String::from_utf8_lossy(&val_out.stderr)
    );

    let save_out = cli()
        .current_dir(&dir)
        .args([
            "save",
            req_path.to_str().unwrap(),
            assets_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        save_out.status.success(),
        "save failed: {}",
        String::from_utf8_lossy(&save_out.stderr)
    );

    let store = conjure_store::Store::open(&dir).unwrap();
    let cards = store.list_cards().unwrap();
    assert_eq!(cards.len(), 1);

    let assets = store
        .list_assets(&conjure_store::ListFilter { tag: None })
        .unwrap();
    assert_eq!(assets.len(), 4);
    let mut frame_hashes = Vec::with_capacity(4);
    for (i, meta) in assets.iter().enumerate() {
        assert_eq!(meta.kind, "animation");
        assert_eq!(meta.name, format!("torch#{i}"));
        let anim = store
            .animation_meta(&meta.hash)
            .unwrap()
            .expect("animation meta stored");
        assert_eq!(anim.fps, 12);
        assert!(anim.looping);
        frame_hashes.push(meta.hash.clone());
    }

    let mut export_args: Vec<&str> = vec!["export"];
    for h in &frame_hashes {
        export_args.push(h.as_str());
    }
    export_args.push("--out");
    export_args.push(export_dir.to_str().unwrap());

    let export_out = cli().current_dir(&dir).args(&export_args).output().unwrap();
    assert!(
        export_out.status.success(),
        "export failed: {}",
        String::from_utf8_lossy(&export_out.stderr)
    );

    let manifest_raw = fs::read_to_string(export_dir.join("torch.json")).unwrap();
    let manifest: serde_json::Value = serde_json::from_str(&manifest_raw).unwrap();
    assert_eq!(manifest["animation"]["fps"], 12);
    assert_eq!(manifest["animation"]["looping"], true);

    // Non-animation sprite export omits `animation`
    let sprite_req_path = dir.join("sprite_req.json");
    let sprite_assets_path = dir.join("sprite_assets.json");
    let sprite_export_dir = dir.join("sprite_export");
    write_json(
        &sprite_req_path,
        &serde_json::json!({
            "name": "coin",
            "kind": { "type": "sprite", "size": { "w": 2, "h": 2 } },
            "style_card": style_card_json()
        }),
    );
    write_json(
        &sprite_assets_path,
        &serde_json::json!([{
            "style_card_id": "test-card",
            "width": 2,
            "height": 2,
            "pixels": [1, 2, 2, 1]
        }]),
    );
    let save_sprite = cli()
        .current_dir(&dir)
        .args([
            "save",
            sprite_req_path.to_str().unwrap(),
            sprite_assets_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(save_sprite.status.success());
    let saved_sprite: serde_json::Value = serde_json::from_slice(&save_sprite.stdout).unwrap();
    let sprite_hash = saved_sprite["asset_hashes"][0].as_str().unwrap();
    let export_sprite = cli()
        .current_dir(&dir)
        .args([
            "export",
            sprite_hash,
            "--out",
            sprite_export_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(export_sprite.status.success());
    let sprite_manifest_raw = fs::read_to_string(sprite_export_dir.join("coin.json")).unwrap();
    let sprite_manifest: serde_json::Value = serde_json::from_str(&sprite_manifest_raw).unwrap();
    assert!(sprite_manifest.get("animation").is_none());
}

#[test]
fn cli_pack_generates_chains_exemplars_saves_to_set_and_prints_summary() {
    let dir = temp_dir("pack-ok");
    let pack_path = dir.join("pack.json");

    let sprite_spec = serde_json::json!({
        "type": "sprite",
        "rows": ["12", "21"]
    })
    .to_string();
    let tileset_spec = serde_json::json!({
        "type": "tileset",
        "tiles": [["12", "21"], ["21", "12"]]
    })
    .to_string();
    let anim_frame0 = serde_json::json!({
        "type": "sprite",
        "rows": ["12", "21"]
    })
    .to_string();
    let anim_frame1 = serde_json::json!({
        "type": "sprite",
        "rows": ["21", "12"]
    })
    .to_string();

    let (base_url, _count, bodies, _handle) = spawn_mock_http_sequence(vec![
        Some(sprite_spec),
        Some(tileset_spec),
        Some(anim_frame0),
        Some(anim_frame1),
    ]);

    let pack = serde_json::json!({
        "style_card": style_card_json(),
        "items": [
            {
                "name": "hero",
                "prompt": "tiny hero",
                "kind": { "type": "sprite", "size": { "w": 2, "h": 2 } }
            },
            {
                "name": "ground",
                "prompt": "stone ground",
                "kind": { "type": "tileset", "tile_size": { "w": 2, "h": 2 }, "count": 2 }
            },
            {
                "name": "idle",
                "prompt": "hero idle",
                "kind": { "type": "animation", "size": { "w": 2, "h": 2 }, "frames": 2, "fps": 8, "looping": true }
            }
        ]
    });
    write_json(&pack_path, &pack);

    let out = cli()
        .current_dir(&dir)
        .args([
            "pack",
            pack_path.to_str().unwrap(),
            "--base-url",
            &base_url,
            "--model",
            "mock-model",
            "--set",
            "dungeon-pack",
        ])
        .output()
        .unwrap();

    assert!(
        out.status.success(),
        "pack failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let summary: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(summary["completed"], 3);
    assert_eq!(summary["failed"], 0);
    assert_eq!(summary["set"], "dungeon-pack");
    assert_eq!(summary["items"].as_array().unwrap().len(), 3);
    for item in summary["items"].as_array().unwrap() {
        assert_eq!(item["status"], "ok");
    }

    let recorded_bodies = bodies.lock().unwrap();
    assert!(recorded_bodies.len() >= 3);
    assert!(
        recorded_bodies[1].contains("exemplar") || recorded_bodies[1].contains("Reference"),
        "second item should receive earlier pack asset as reference exemplar"
    );

    let store = conjure_store::Store::open(&dir).unwrap();
    let set_assets = store.list_set_assets("dungeon-pack", None).unwrap();
    assert_eq!(set_assets.len(), 5);
}

#[test]
fn cli_pack_empty_invalid_and_mid_pack_failure_stop_vs_keep_going() {
    let dir = temp_dir("pack-errors");

    let empty_pack_path = dir.join("empty.json");
    write_json(
        &empty_pack_path,
        &serde_json::json!({
            "style_card": style_card_json(),
            "items": []
        }),
    );

    let empty_out = cli()
        .current_dir(&dir)
        .args([
            "pack",
            empty_pack_path.to_str().unwrap(),
            "--base-url",
            "http://127.0.0.1:1/v1",
            "--model",
            "mock",
        ])
        .output()
        .unwrap();
    assert_eq!(empty_out.status.code(), Some(2));
    assert!(!dir.join(".conjure").exists());

    let sprite_spec = serde_json::json!({ "type": "sprite", "rows": ["12", "21"] }).to_string();
    let (base_url_stop, _c1, _b1, _h1) =
        spawn_mock_http_sequence(vec![Some(sprite_spec.clone()), None, None, None, None]);

    let two_item_pack = dir.join("two.json");
    write_json(
        &two_item_pack,
        &serde_json::json!({
            "style_card": style_card_json(),
            "items": [
                {
                    "name": "ok_item",
                    "kind": { "type": "sprite", "size": { "w": 2, "h": 2 } }
                },
                {
                    "name": "bad_item",
                    "kind": { "type": "sprite", "size": { "w": 2, "h": 2 } }
                },
                {
                    "name": "after_bad",
                    "kind": { "type": "sprite", "size": { "w": 2, "h": 2 } }
                }
            ]
        }),
    );

    let stop_dir = dir.join("stop-run");
    fs::create_dir_all(&stop_dir).unwrap();
    let stop_out = cli()
        .current_dir(&stop_dir)
        .args([
            "pack",
            two_item_pack.to_str().unwrap(),
            "--base-url",
            &base_url_stop,
            "--model",
            "mock",
        ])
        .output()
        .unwrap();
    assert_eq!(stop_out.status.code(), Some(1));
    let stop_summary: serde_json::Value = serde_json::from_slice(&stop_out.stdout).unwrap();
    assert_eq!(stop_summary["completed"], 1);
    assert_eq!(stop_summary["failed"], 1);
    assert_eq!(stop_summary["items"].as_array().unwrap().len(), 2);

    let (base_url_kg, _c2, _b2, _h2) = spawn_mock_http_sequence(vec![
        Some(sprite_spec.clone()),
        None,
        None,
        None,
        Some(sprite_spec),
    ]);
    let kg_dir = dir.join("keep-going-run");
    fs::create_dir_all(&kg_dir).unwrap();
    let kg_out = cli()
        .current_dir(&kg_dir)
        .args([
            "pack",
            two_item_pack.to_str().unwrap(),
            "--base-url",
            &base_url_kg,
            "--model",
            "mock",
            "--keep-going",
        ])
        .output()
        .unwrap();
    assert_eq!(kg_out.status.code(), Some(1));
    let kg_summary: serde_json::Value = serde_json::from_slice(&kg_out.stdout).unwrap();
    assert_eq!(kg_summary["completed"], 2);
    assert_eq!(kg_summary["failed"], 1);
    assert_eq!(kg_summary["items"].as_array().unwrap().len(), 3);
    assert_eq!(kg_summary["items"][0]["status"], "ok");
    assert_eq!(kg_summary["items"][1]["status"], "error");
    assert_eq!(kg_summary["items"][2]["status"], "ok");
}
