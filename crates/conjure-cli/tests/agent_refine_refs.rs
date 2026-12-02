use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use conjure_core::Asset;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir(prefix: &str) -> PathBuf {
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "conjure-cli-agent-refine-refs-{prefix}-{}-{id}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_conjure-cli"))
}

fn write_request_json(dir: &Path, prompt: &str) -> PathBuf {
    let path = dir.join("request.json");
    let req = serde_json::json!({
        "name": "chest",
        "prompt": prompt,
        "kind": {
            "type": "sprite",
            "size": { "w": 2, "h": 2 }
        },
        "style_card": {
            "id": "test-card",
            "name": "Test Card",
            "grid": { "tile_size": { "w": 16, "h": 16 }, "unit_scale": 1 },
            "style": {
                "outline": "one",
                "outline_color": "#1a1410",
                "shading": "two_tone",
                "proportions": "chibi",
                "era": "medieval",
                "theme": "fantasy",
                "notes": "mossy"
            },
            "palette": [
                { "name": "moss", "hex": "#4a6b3b" },
                { "name": "stone", "hex": "#7a7a7a" }
            ]
        }
    });
    fs::write(&path, serde_json::to_string_pretty(&req).unwrap()).unwrap();
    path
}

fn write_assets_json(
    dir: &Path,
    filename: &str,
    style_card_id: &str,
    w: u32,
    h: u32,
    pixels: Vec<Vec<Option<u8>>>,
) -> PathBuf {
    let path = dir.join(filename);
    let assets = serde_json::json!([{
        "id": format!("asset-{filename}"),
        "name": filename,
        "kind": "sprite",
        "style_card_id": style_card_id,
        "size": { "w": w, "h": h },
        "pixels": pixels
    }]);
    fs::write(&path, serde_json::to_string_pretty(&assets).unwrap()).unwrap();
    path
}

type MockServerHandle = (
    String,
    Arc<AtomicUsize>,
    Arc<Mutex<Vec<String>>>,
    thread::JoinHandle<()>,
);

fn spawn_mock_http(response_content: String) -> MockServerHandle {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let count = Arc::new(AtomicUsize::new(0));
    let bodies = Arc::new(Mutex::new(Vec::new()));
    let count_clone = Arc::clone(&count);
    let bodies_clone = Arc::clone(&bodies);

    let handle = thread::spawn(move || {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while std::time::Instant::now() < deadline {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    count_clone.fetch_add(1, Ordering::SeqCst);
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
                    let body = serde_json::json!({
                        "choices": [{
                            "message": { "content": response_content }
                        }]
                    })
                    .to_string();
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = stream.write_all(resp.as_bytes());
                    break;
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

#[test]
fn ac4_cli_agent_reference_and_refine_flags_sent_to_model() {
    let dir = temp_dir("ac4");
    let req_path = write_request_json(&dir, "winged chest");
    let exemplar_path = write_assets_json(
        &dir,
        "exemplar.json",
        "test-card",
        2,
        2,
        vec![vec![Some(0), None], vec![None, Some(1)]],
    );
    let prev_path = write_assets_json(
        &dir,
        "prev.json",
        "test-card",
        2,
        2,
        vec![vec![Some(1), Some(0)], vec![Some(0), Some(1)]],
    );

    let spec_json = serde_json::json!({
        "type": "sprite",
        "rows": ["01", "10"]
    })
    .to_string();
    let (base_url, _count, bodies, handle) = spawn_mock_http(spec_json);

    let out = cli()
        .arg("agent")
        .arg(&req_path)
        .arg("--base-url")
        .arg(&base_url)
        .arg("--model")
        .arg("test-model")
        .arg("--reference")
        .arg(&exemplar_path)
        .arg("--from-assets")
        .arg(&prev_path)
        .arg("--refine")
        .arg("widen the wings")
        .output()
        .unwrap();

    let _ = handle.join();

    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let assets: Vec<Asset> = serde_json::from_slice(&out.stdout).expect("valid JSON Vec<Asset>");
    assert_eq!(assets.len(), 1);

    let captured = bodies.lock().unwrap();
    assert!(!captured.is_empty(), "expected at least one HTTP request");
    let body = &captured[0];
    assert!(
        body.contains("0.") && body.contains(".1"),
        "request body did not include exemplar rows: {body}"
    );
    assert!(
        body.contains("10") && body.contains("01"),
        "request body did not include prior CompactSpec rows: {body}"
    );
    assert!(
        body.contains("widen the wings"),
        "request body did not include refine instruction: {body}"
    );
}

#[test]
fn e1_e2_e3_cli_agent_rejects_invalid_refine_and_reference_flags_before_model_call() {
    let dir = temp_dir("e1_e2_e3");
    let req_path = write_request_json(&dir, "winged chest");
    let valid_path = write_assets_json(
        &dir,
        "valid.json",
        "test-card",
        2,
        2,
        vec![vec![Some(0), Some(1)], vec![Some(1), Some(0)]],
    );
    let oversized_pixels = vec![vec![Some(0); 33]; 16];
    let oversized_path = write_assets_json(
        &dir,
        "oversized.json",
        "test-card",
        33,
        16,
        oversized_pixels,
    );
    let wrong_card_path = write_assets_json(
        &dir,
        "wrong_card.json",
        "other-card",
        2,
        2,
        vec![vec![Some(0), Some(1)], vec![Some(1), Some(0)]],
    );

    let (base_url, count, _bodies, handle) = spawn_mock_http("[]".to_string());

    let cases: Vec<(&str, Vec<String>)> = vec![
        (
            "blank --refine with --from-assets",
            vec![
                "--from-assets".into(),
                valid_path.to_string_lossy().into_owned(),
                "--refine".into(),
                "   ".into(),
            ],
        ),
        (
            "--refine without --from-assets",
            vec!["--refine".into(), "widen the wings".into()],
        ),
        (
            "--from-assets without --refine",
            vec![
                "--from-assets".into(),
                valid_path.to_string_lossy().into_owned(),
            ],
        ),
        (
            "3 --reference flags",
            vec![
                "--reference".into(),
                valid_path.to_string_lossy().into_owned(),
                "--reference".into(),
                valid_path.to_string_lossy().into_owned(),
                "--reference".into(),
                valid_path.to_string_lossy().into_owned(),
            ],
        ),
        (
            "oversized 33x16 --reference",
            vec![
                "--reference".into(),
                oversized_path.to_string_lossy().into_owned(),
            ],
        ),
        (
            "wrong style_card_id --reference",
            vec![
                "--reference".into(),
                wrong_card_path.to_string_lossy().into_owned(),
            ],
        ),
    ];

    for (label, extra_args) in cases {
        let mut cmd = cli();
        cmd.arg("agent")
            .arg(&req_path)
            .arg("--base-url")
            .arg(&base_url)
            .arg("--model")
            .arg("test-model");
        for arg in extra_args {
            cmd.arg(arg);
        }
        let out = cmd.output().unwrap();
        assert_eq!(out.status.code(), Some(2), "case {label}: wrong exit code");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("error:"),
            "case {label}: stderr was: {stderr}"
        );
    }

    assert_eq!(count.load(Ordering::SeqCst), 0);
    drop(handle);
}
