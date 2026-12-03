use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use conjure_core::Asset;
use serde_json::Value;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir(prefix: &str) -> PathBuf {
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "conjure-cli-bench-flags-{prefix}-{}-{id}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_conjure-cli"))
}

struct MockResponse {
    status: u16,
    reason: &'static str,
    body: String,
}

impl MockResponse {
    fn chat_ok(content: String) -> Self {
        let body = serde_json::json!({
            "choices": [{
                "message": { "content": content }
            }]
        })
        .to_string();
        Self {
            status: 200,
            reason: "OK",
            body,
        }
    }

    fn http_error(status: u16, reason: &'static str, body: &str) -> Self {
        Self {
            status,
            reason,
            body: body.to_string(),
        }
    }
}

struct MockServer {
    base_url: String,
    addr: SocketAddr,
    count: Arc<AtomicUsize>,
    bodies: Arc<Mutex<Vec<String>>>,
    shutdown: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl MockServer {
    fn spawn<F>(handler: F) -> Self
    where
        F: Fn(usize, &str) -> MockResponse + Send + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let count = Arc::new(AtomicUsize::new(0));
        let bodies = Arc::new(Mutex::new(Vec::new()));
        let shutdown = Arc::new(AtomicBool::new(false));

        let count_clone = Arc::clone(&count);
        let bodies_clone = Arc::clone(&bodies);
        let shutdown_clone = Arc::clone(&shutdown);

        let handle = thread::spawn(move || {
            for incoming in listener.incoming() {
                if shutdown_clone.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(mut stream) = incoming else {
                    break;
                };
                if shutdown_clone.load(Ordering::SeqCst) {
                    break;
                }

                let mut req_buf = Vec::new();
                let mut chunk = [0u8; 4096];
                let mut header_end = None;
                let mut body = String::new();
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
                            body =
                                String::from_utf8_lossy(&req_buf[pos + 4..pos + 4 + content_len])
                                    .to_string();
                            break;
                        }
                    }
                }

                let idx = count_clone.fetch_add(1, Ordering::SeqCst);
                bodies_clone.lock().unwrap().push(body.clone());

                let resp = handler(idx, &body);
                let raw = format!(
                    "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    resp.status,
                    resp.reason,
                    resp.body.len(),
                    resp.body
                );
                let _ = stream.write_all(raw.as_bytes());
            }
        });

        Self {
            base_url: format!("http://{addr}/v1"),
            addr,
            count,
            bodies,
            shutdown,
            handle: Some(handle),
        }
    }

    fn request_count(&self) -> usize {
        self.count.load(Ordering::SeqCst)
    }

    fn captured_bodies(&self) -> Vec<String> {
        self.bodies.lock().unwrap().clone()
    }
}

impl Drop for MockServer {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(self.addr);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn is_tileset_request(body: &str) -> bool {
    let Ok(json) = serde_json::from_str::<Value>(body) else {
        return false;
    };
    let Some(messages) = json.get("messages").and_then(Value::as_array) else {
        return false;
    };
    let Some(first_user) = messages
        .iter()
        .find(|m| m.get("role").and_then(Value::as_str) == Some("user"))
        .and_then(|m| m.get("content"))
        .and_then(Value::as_str)
    else {
        return false;
    };
    let lower = first_user.to_ascii_lowercase();
    lower.contains("tileset") || lower.contains("8x8") || lower.contains("8×8")
}

fn valid_sprite_16x16_spec() -> String {
    serde_json::json!({
        "type": "sprite",
        "rows": [
            "0000000000000000",
            "0000000000000000",
            "0000111111110000",
            "0001222222221000",
            "0001223333221000",
            "0001233443321000",
            "0001234224321000",
            "0001234224321000",
            "0001233443321000",
            "0001223333221000",
            "0001222222221000",
            "0001222332221000",
            "0001222222221000",
            "0000111111110000",
            "0000000000000000",
            "0000000000000000"
        ]
    })
    .to_string()
}

fn valid_tileset_3x8x8_spec() -> String {
    serde_json::json!({
        "type": "tileset",
        "tiles": [
            [
                "00000000",
                "01111110",
                "01222210",
                "01211210",
                "01211210",
                "01222210",
                "01111110",
                "00000000"
            ],
            [
                "11111111",
                "10011001",
                "10211201",
                "11111111",
                "11111111",
                "10211201",
                "10011001",
                "11111111"
            ],
            [
                "22222222",
                "21111112",
                "21000012",
                "21011012",
                "21011012",
                "21000012",
                "21111112",
                "22222222"
            ]
        ]
    })
    .to_string()
}

fn write_8x8_request_json(dir: &Path) -> PathBuf {
    let path = dir.join("request.json");
    let req = serde_json::json!({
        "name": "lantern",
        "prompt": "glowing dungeon lantern",
        "kind": {
            "type": "sprite",
            "size": { "w": 8, "h": 8 }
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
                "notes": "warm glow"
            },
            "palette": [
                { "name": "transparent", "hex": "#000000" },
                { "name": "ink", "hex": "#1a1410" },
                { "name": "amber", "hex": "#d98a2b" },
                { "name": "gold", "hex": "#f5d76e" }
            ]
        }
    });
    fs::write(&path, serde_json::to_string_pretty(&req).unwrap()).unwrap();
    path
}

#[test]
fn ac5_bench_json_and_table_reports_metrics() {
    let expected_cases = [
        "dungeon-sprite",
        "dungeon-tiles",
        "gameboy-sprite",
        "cozy-sprite",
    ];

    let json_server = MockServer::spawn(|idx, body| {
        if idx == 0 {
            // Intentionally fail the very first attempt so case 1 needs 1 repair turn.
            let bad = serde_json::json!({
                "type": "sprite",
                "rows": ["0"]
            })
            .to_string();
            return MockResponse::chat_ok(bad);
        }
        if idx == 8 {
            // Structurally valid all-transparent 16x16 sprite for the 2nd run of cozy-sprite:
            // passes structural verification on attempt 0 but fails verify_quality (EmptyAsset).
            let empty_sprite = serde_json::json!({
                "type": "sprite",
                "rows": vec!["0000000000000000"; 16],
            })
            .to_string();
            return MockResponse::chat_ok(empty_sprite);
        }
        if is_tileset_request(body) {
            MockResponse::chat_ok(valid_tileset_3x8x8_spec())
        } else {
            MockResponse::chat_ok(valid_sprite_16x16_spec())
        }
    });

    let out = cli()
        .args([
            "bench",
            "--base-url",
            &json_server.base_url,
            "--model",
            "test-model",
            "--runs",
            "2",
            "--json",
        ])
        .output()
        .unwrap();

    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let report: Value = serde_json::from_slice(&out.stdout).expect("valid JSON bench report");
    let cases = report["cases"].as_array().expect("cases array");
    assert_eq!(cases.len(), 4);
    let case_names: Vec<&str> = cases
        .iter()
        .map(|c| c["name"].as_str().expect("case name string"))
        .collect();
    for expected in expected_cases {
        assert!(
            case_names.contains(&expected),
            "missing case {expected} in {case_names:?}"
        );
    }

    assert_eq!(report["total_runs"].as_u64(), Some(8));
    assert_eq!(report["first_try_passes"].as_u64(), Some(7));
    assert_eq!(report["non_fallback_passes"].as_u64(), Some(8));
    assert_eq!(report["quality_passes"].as_u64(), Some(7));
    assert_eq!(report["fallback_count"].as_u64(), Some(0));

    let avg_repairs = report["avg_repairs"].as_f64().expect("avg_repairs f64");
    assert!(
        avg_repairs > 0.0,
        "expected avg_repairs > 0.0, got {avg_repairs}"
    );
    assert!(
        (avg_repairs - 0.125).abs() < 1e-6,
        "expected avg_repairs == 0.125, got {avg_repairs}"
    );
    let avg_latency_ms = report["avg_latency_ms"]
        .as_f64()
        .expect("avg_latency_ms f64");
    assert!(avg_latency_ms >= 0.0);
    assert!(report["total_latency_ms"].as_u64().is_some());

    for case in cases {
        assert_eq!(case["total_runs"].as_u64(), Some(2));
        assert_eq!(case["non_fallback_passes"].as_u64(), Some(2));
        assert_eq!(case["fallback_count"].as_u64(), Some(0));
        assert!(case["avg_latency_ms"].as_f64().unwrap() >= 0.0);
        assert!(case["total_latency_ms"].as_u64().is_some());
        let name = case["name"].as_str().expect("case name");
        let avg_case_repairs = case["avg_repairs"].as_f64().expect("case avg_repairs");
        match name {
            "dungeon-sprite" => {
                assert_eq!(case["first_try_passes"].as_u64(), Some(1));
                assert!((avg_case_repairs - 0.5).abs() < 1e-6);
                assert_eq!(case["quality_passes"].as_u64(), Some(2));
            }
            "dungeon-tiles" | "gameboy-sprite" => {
                assert_eq!(case["first_try_passes"].as_u64(), Some(2));
                assert!(avg_case_repairs.abs() < 1e-6);
                assert_eq!(case["quality_passes"].as_u64(), Some(2));
            }
            "cozy-sprite" => {
                assert_eq!(case["first_try_passes"].as_u64(), Some(2));
                assert!(avg_case_repairs.abs() < 1e-6);
                assert_eq!(case["quality_passes"].as_u64(), Some(1));
            }
            other => panic!("unexpected bench case {other:?}"),
        }
    }
    assert_eq!(json_server.request_count(), 9);

    // Table output mode without --json (--runs 1).
    let table_server = MockServer::spawn(|_idx, body| {
        if is_tileset_request(body) {
            MockResponse::chat_ok(valid_tileset_3x8x8_spec())
        } else {
            MockResponse::chat_ok(valid_sprite_16x16_spec())
        }
    });

    let table_out = cli()
        .args([
            "bench",
            "--base-url",
            &table_server.base_url,
            "--model",
            "test-model",
            "--runs",
            "1",
        ])
        .output()
        .unwrap();

    assert_eq!(
        table_out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&table_out.stderr)
    );
    let stdout = String::from_utf8_lossy(&table_out.stdout);
    for expected in expected_cases {
        assert!(
            stdout.contains(expected),
            "table stdout missing {expected}:\n{stdout}"
        );
    }
    let lower = stdout.to_ascii_lowercase();
    assert!(
        lower.contains("total") && stdout.contains('4'),
        "table stdout missing summary totals:\n{stdout}"
    );
}

#[test]
fn ac6_cli_agent_flags_quality_critique_temperature_seed() {
    let dir = temp_dir("ac6");
    let req_path = write_8x8_request_json(&dir);

    let server = MockServer::spawn(|idx, _body| match idx {
        // Attempt 0: structurally valid 8x8 but all-transparent -> fails --check-quality.
        0 => MockResponse::chat_ok(
            serde_json::json!({
                "type": "sprite",
                "rows": [
                    "00000000",
                    "00000000",
                    "00000000",
                    "00000000",
                    "00000000",
                    "00000000",
                    "00000000",
                    "00000000"
                ]
            })
            .to_string(),
        ),
        // Attempt 1 (repair turn): passes both structural and quality verification.
        1 => MockResponse::chat_ok(
            serde_json::json!({
                "type": "sprite",
                "rows": [
                    "00000000",
                    "00111100",
                    "01222210",
                    "01233210",
                    "01233210",
                    "01222210",
                    "00111100",
                    "00000000"
                ]
            })
            .to_string(),
        ),
        // Critique turn: approve the verified asset.
        _ => MockResponse::chat_ok(serde_json::json!({ "approved": true }).to_string()),
    });

    let out = cli()
        .arg("agent")
        .arg(&req_path)
        .args([
            "--base-url",
            &server.base_url,
            "--model",
            "test-model",
            "--check-quality",
            "--critique",
            "--temperature",
            "0.1",
            "--seed",
            "7",
        ])
        .output()
        .unwrap();

    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let assets: Vec<Asset> = serde_json::from_slice(&out.stdout).expect("valid JSON Vec<Asset>");
    assert_eq!(assets.len(), 1);
    assert_eq!(assets[0].width, 8);
    assert_eq!(assets[0].height, 8);

    assert_eq!(
        server.request_count(),
        3,
        "expected 3 HTTP calls (quality fail, repair pass, critique approve)"
    );
    let captured = server.captured_bodies();
    assert_eq!(captured.len(), 3);
    for (i, raw_body) in captured.iter().enumerate() {
        let parsed: Value = serde_json::from_str(raw_body).expect("outbound JSON body");
        let temp = parsed["temperature"]
            .as_f64()
            .unwrap_or_else(|| panic!("call {i} missing temperature: {raw_body}"));
        assert!(
            (temp - 0.1).abs() < 1e-5,
            "call {i} expected temperature ~0.1, got {temp}"
        );
        assert_eq!(
            parsed["seed"].as_u64(),
            Some(7),
            "call {i} missing seed=7: {raw_body}"
        );
    }
}

#[test]
fn e1_bench_invalid_args_exit_2_without_http() {
    let server = MockServer::spawn(|_idx, _body| MockResponse::chat_ok(valid_sprite_16x16_spec()));

    let invalid_cases: [(&str, &str, Vec<&str>); 4] = [
        (
            "runs=0",
            "runs",
            vec![
                "bench",
                "--base-url",
                &server.base_url,
                "--model",
                "test-model",
                "--runs",
                "0",
            ],
        ),
        (
            "missing --model",
            "model",
            vec!["bench", "--base-url", &server.base_url],
        ),
        (
            "temperature=NaN",
            "temperature",
            vec![
                "bench",
                "--base-url",
                &server.base_url,
                "--model",
                "test-model",
                "--temperature",
                "NaN",
            ],
        ),
        (
            "temperature=inf",
            "temperature",
            vec![
                "bench",
                "--base-url",
                &server.base_url,
                "--model",
                "test-model",
                "--temperature",
                "inf",
            ],
        ),
    ];

    for (label, expected_arg, args) in invalid_cases {
        let out = cli().args(&args).output().unwrap();
        assert_eq!(
            out.status.code(),
            Some(2),
            "case {label} expected exit 2, got {:?}; stderr: {}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        let lower = stderr.to_ascii_lowercase();
        assert!(
            !lower.contains("unknown command"),
            "case {label} failed because bench command is missing: {stderr}"
        );
        assert!(
            lower.contains(expected_arg),
            "case {label} expected stderr to mention '{expected_arg}', got: {stderr}"
        );
    }

    assert_eq!(
        server.request_count(),
        0,
        "invalid bench invocations must make 0 HTTP requests"
    );
}

#[test]
fn e6_bench_backend_http_500_exits_2() {
    let server = MockServer::spawn(|_idx, _body| {
        MockResponse::http_error(500, "Internal Server Error", "mock backend explosion")
    });

    let out = cli()
        .args([
            "bench",
            "--base-url",
            &server.base_url,
            "--model",
            "test-model",
        ])
        .output()
        .unwrap();

    assert_eq!(
        out.status.code(),
        Some(2),
        "expected exit 2 on HTTP 500, got {:?}; stderr: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !stderr.to_ascii_lowercase().contains("unknown command"),
        "bench command is missing: {stderr}"
    );
    assert!(
        stderr.contains("500"),
        "expected HTTP 500 backend error on stderr, got: {stderr}"
    );
    assert!(
        server.request_count() >= 1,
        "expected at least 1 HTTP request to mock server, got {}",
        server.request_count()
    );
}
