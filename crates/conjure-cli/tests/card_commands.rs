use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

use conjure_core::{Dimensions, StyleCard};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir(prefix: &str) -> PathBuf {
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "conjure-cli-card-test-{prefix}-{}-{id}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_conjure-cli"))
}

fn valid_card_json(id: &str, name: &str) -> String {
    serde_json::json!({
        "id": id,
        "name": name,
        "grid": { "tile_size": { "w": 16, "h": 16 }, "unit_scale": 1 },
        "style": {
            "outline": "one",
            "outline_color": "#1a1410",
            "shading": "two_tone",
            "proportions": "chibi",
            "era": "victorian",
            "theme": "steampunk",
            "notes": "tarnished brass"
        },
        "palette": [
            { "name": "brass", "hex": "#b58938" },
            { "name": "charcoal", "hex": "#231f20" }
        ]
    })
    .to_string()
}

fn spawn_mock_http(card_json: String) -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut req_buf = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                let n = stream.read(&mut chunk).unwrap_or(0);
                if n == 0 {
                    break;
                }
                req_buf.extend_from_slice(&chunk[..n]);
                if let Some(pos) = req_buf.windows(4).position(|w| w == b"\r\n\r\n") {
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
                        break;
                    }
                }
            }
            let body = serde_json::json!({
                "choices": [{
                    "message": { "content": card_json }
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
    });
    (format!("http://{addr}/v1"), handle)
}

#[cfg(unix)]
fn write_mock_opencode(dir: &Path, card_json: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let script_path = dir.join("mock-opencode.sh");
    let event_line = serde_json::json!({
        "type": "text",
        "part": { "text": card_json }
    })
    .to_string();
    let script = format!("#!/bin/sh\ncat <<'EOF'\n{event_line}\nEOF\n");
    fs::write(&script_path, script).unwrap();
    let mut perms = fs::metadata(&script_path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&script_path, perms).unwrap();
    script_path
}

#[test]
fn ac6_cli_card_generate_and_save_card() {
    let dir = temp_dir("ac6");

    // 1. Offline provider
    let out = cli()
        .current_dir(&dir)
        .args([
            "card-generate",
            "steampunk brass",
            "--provider",
            "offline",
            "--palette-size",
            "6",
            "--tile-size",
            "16x16",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "offline stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let offline_stdout = String::from_utf8(out.stdout).unwrap();
    let offline_card: StyleCard = serde_json::from_str(&offline_stdout).unwrap();
    assert_eq!(offline_card.palette.len(), 6);
    assert_eq!(offline_card.grid.tile_size, Dimensions { w: 16, h: 16 });

    // 2. HTTP mock provider
    let (base_url, handle) = spawn_mock_http(valid_card_json("mock-http", "Mock HTTP"));
    let out = cli()
        .current_dir(&dir)
        .args([
            "card-generate",
            "steampunk brass",
            "--base-url",
            &base_url,
            "--model",
            "mock-m",
        ])
        .output()
        .unwrap();
    let _ = handle.join();
    assert_eq!(
        out.status.code(),
        Some(0),
        "http stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let http_card: StyleCard = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(http_card.id, "mock-http");

    // 3. OpenCode mock provider
    #[cfg(unix)]
    {
        let script = write_mock_opencode(&dir, &valid_card_json("mock-oc", "Mock OpenCode"));
        let out = cli()
            .current_dir(&dir)
            .env("CONJURE_OPENCODE_BIN", &script)
            .args([
                "card-generate",
                "steampunk brass",
                "--provider",
                "opencode",
                "--model",
                "stub/m",
            ])
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(0),
            "opencode stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let oc_card: StyleCard = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(oc_card.id, "mock-oc");
    }

    // 4. Save offline card and verify in `conjure ls`
    let card_file = dir.join("card.json");
    fs::write(&card_file, &offline_stdout).unwrap();
    let save_out = cli()
        .current_dir(&dir)
        .args(["save-card", card_file.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(
        save_out.status.code(),
        Some(0),
        "save-card stderr: {}",
        String::from_utf8_lossy(&save_out.stderr)
    );
    let save_json: serde_json::Value = serde_json::from_slice(&save_out.stdout).unwrap();
    let hash = save_json["card_hash"].as_str().unwrap();
    assert_eq!(hash.len(), 64);
    assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));

    let ls_out = cli().current_dir(&dir).arg("ls").output().unwrap();
    assert_eq!(ls_out.status.code(), Some(0));
    let ls_stdout = String::from_utf8_lossy(&ls_out.stdout);
    assert!(
        ls_stdout.contains(&offline_card.id) || ls_stdout.contains(&offline_card.name),
        "ls output missing saved card: {ls_stdout}"
    );
}

#[test]
fn ac8_repo_gitignore_ignores_dot_conjure() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Command::new("git")
        .current_dir(&repo_root)
        .args(["check-ignore", ".conjure/"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "git check-ignore .conjure/ failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn e1_e2_e3_cli_card_generate_rejects_bad_inputs() {
    let dir = temp_dir("e123");
    let cases: &[&[&str]] = &[
        &["card-generate", "", "--provider", "offline"],
        &["card-generate", "   ", "--provider", "offline"],
        &[
            "card-generate",
            "brass",
            "--provider",
            "offline",
            "--palette-size",
            "1",
        ],
        &[
            "card-generate",
            "brass",
            "--provider",
            "offline",
            "--palette-size",
            "33",
        ],
        &[
            "card-generate",
            "brass",
            "--provider",
            "offline",
            "--tile-size",
            "0x8",
        ],
        &[
            "card-generate",
            "brass",
            "--provider",
            "offline",
            "--tile-size",
            "bad",
        ],
        &[
            "card-generate",
            "brass",
            "--provider",
            "http",
            "--model",
            "m",
        ],
        &[
            "card-generate",
            "brass",
            "--provider",
            "http",
            "--base-url",
            "http://127.0.0.1:1",
        ],
        &[
            "card-generate",
            "brass",
            "--provider",
            "opencode",
            "--base-url",
            "http://127.0.0.1:1",
            "--model",
            "m",
        ],
        &["card-generate", "brass", "--provider", "opencode"],
        &[
            "card-generate",
            "brass",
            "--provider",
            "offline",
            "--base-url",
            "http://127.0.0.1:1",
        ],
        &[
            "card-generate",
            "brass",
            "--provider",
            "offline",
            "--model",
            "m",
        ],
        &["card-generate", "brass", "--provider", "foo"],
    ];

    for args in cases {
        let out = cli().current_dir(&dir).args(*args).output().unwrap();
        assert_eq!(
            out.status.code(),
            Some(2),
            "expected exit 2 for {args:?}, got {:?} (stderr: {})",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("error:"),
            "expected `error:` on stderr for {args:?}, got: {stderr}"
        );
    }
}

#[test]
fn e5_e6_cli_save_card_rejects_invalid_and_is_idempotent() {
    let dir = temp_dir("e56");

    // E-5: invalid card JSON exits 2 with error: and does not create .conjure/
    let bad_file = dir.join("bad.json");
    fs::write(&bad_file, r#"{"id": ""}"#).unwrap();
    let bad_out = cli()
        .current_dir(&dir)
        .args(["save-card", bad_file.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(bad_out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad_out.stderr).contains("error:"));
    assert!(!dir.join(".conjure").exists());

    // E-6: saving valid card twice is idempotent
    let good_file = dir.join("good.json");
    fs::write(&good_file, valid_card_json("idem-card", "Idem Card")).unwrap();

    let out1 = cli()
        .current_dir(&dir)
        .args(["save-card", good_file.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(out1.status.code(), Some(0));
    let v1: serde_json::Value = serde_json::from_slice(&out1.stdout).unwrap();

    let out2 = cli()
        .current_dir(&dir)
        .args(["save-card", good_file.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(out2.status.code(), Some(0));
    let v2: serde_json::Value = serde_json::from_slice(&out2.stdout).unwrap();

    assert_eq!(v1["card_hash"], v2["card_hash"]);

    let ls_out = cli().current_dir(&dir).arg("ls").output().unwrap();
    assert_eq!(ls_out.status.code(), Some(0));
    let ls_stdout = String::from_utf8_lossy(&ls_out.stdout);
    let matching_lines = ls_stdout
        .lines()
        .filter(|l| l.contains("idem-card") || l.contains("Idem Card"))
        .count();
    assert_eq!(matching_lines, 1, "expected 1 card line, got:\n{ls_stdout}");
}
