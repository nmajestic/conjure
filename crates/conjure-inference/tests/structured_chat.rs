use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use conjure_inference::{Backend, ChatOpts, Client, Message, OpenCodeCli, ResponseFormat};
use serde_json::{Value, json};

#[derive(Debug, Clone)]
struct CapturedRequest {
    headers: String,
    body: Value,
}

struct MockServer {
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
    captured: Arc<Mutex<Vec<CapturedRequest>>>,
    handle: Option<JoinHandle<()>>,
}

impl MockServer {
    fn start<F>(handler: F) -> Self
    where
        F: Fn(&Value, usize) -> (u16, &'static str, String) + Send + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock listener");
        let addr = listener.local_addr().expect("mock local addr");
        let stop = Arc::new(AtomicBool::new(false));
        let captured = Arc::new(Mutex::new(Vec::new()));

        let stop_bg = Arc::clone(&stop);
        let captured_bg = Arc::clone(&captured);

        let handle = thread::spawn(move || {
            let mut req_index = 0usize;
            while let Ok((mut stream, _)) = listener.accept() {
                if stop_bg.load(Ordering::SeqCst) {
                    break;
                }

                let mut req_buf = Vec::new();
                let mut chunk = [0u8; 1024];
                let mut header_end = None;

                while header_end.is_none() {
                    match stream.read(&mut chunk) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            req_buf.extend_from_slice(&chunk[..n]);
                            if let Some(pos) = req_buf.windows(4).position(|w| w == b"\r\n\r\n") {
                                header_end = Some(pos + 4);
                            }
                        }
                    }
                }

                let Some(end) = header_end else {
                    continue;
                };

                let headers = String::from_utf8_lossy(&req_buf[..end]).into_owned();
                let content_len = headers
                    .lines()
                    .find_map(|line| {
                        let lower = line.to_ascii_lowercase();
                        lower
                            .strip_prefix("content-length:")
                            .and_then(|v| v.trim().parse::<usize>().ok())
                    })
                    .unwrap_or(0);

                while req_buf.len() < end + content_len {
                    match stream.read(&mut chunk) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => req_buf.extend_from_slice(&chunk[..n]),
                    }
                }

                let body_bytes = &req_buf[end..end.saturating_add(content_len).min(req_buf.len())];
                let body: Value = serde_json::from_slice(body_bytes).unwrap_or_else(|err| {
                    panic!(
                        "mock server received non-JSON body: {err}; raw={}",
                        String::from_utf8_lossy(body_bytes)
                    )
                });

                let (status, reason, resp_body) = handler(&body, req_index);
                req_index += 1;

                captured_bg
                    .lock()
                    .expect("lock captured requests")
                    .push(CapturedRequest { headers, body });

                let resp = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp_body}",
                    resp_body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });

        Self {
            addr,
            stop,
            captured,
            handle: Some(handle),
        }
    }

    fn base_url(&self) -> String {
        format!("http://{}/v1", self.addr)
    }

    fn finish(mut self) -> Vec<CapturedRequest> {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(self.addr);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
        self.captured.lock().expect("lock captured").clone()
    }
}

impl Drop for MockServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(self.addr);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn ok_chat_json(content: &str) -> String {
    json!({
        "choices": [{
            "message": {
                "role": "assistant",
                "content": content
            }
        }]
    })
    .to_string()
}

#[tokio::test]
async fn ac1_chat_with_opts_serializes_fields_omits_none_and_sends_no_auth_header() {
    let server = MockServer::start(|_body, _idx| (200, "OK", ok_chat_json(r#"{"ok":true}"#)));
    let client = Client::new(server.base_url(), "test-model");

    let opts_full = ChatOpts {
        response_format: Some(ResponseFormat::JsonObject),
        temperature: Some(0.2),
        seed: Some(42),
    };
    let reply1 = client
        .chat_with_opts(&[Message::user("sprite")], &opts_full)
        .await
        .expect("chat_with_opts with all options should succeed");
    assert_eq!(reply1, r#"{"ok":true}"#);

    let opts_none = ChatOpts {
        response_format: None,
        temperature: None,
        seed: None,
    };
    let reply2 = client
        .chat_with_opts(&[Message::user("sprite")], &opts_none)
        .await
        .expect("chat_with_opts with None options should succeed");
    assert_eq!(reply2, r#"{"ok":true}"#);

    let captured = server.finish();
    assert_eq!(captured.len(), 2, "expected 2 HTTP requests");

    // Request 1: all options present, zero Authorization header.
    let req1 = &captured[0];
    assert!(
        !req1.headers.to_ascii_lowercase().contains("authorization:"),
        "unexpected Authorization header:\n{}",
        req1.headers
    );
    assert_eq!(
        req1.body.get("response_format"),
        Some(&json!({"type": "json_object"}))
    );
    let temp = req1
        .body
        .get("temperature")
        .and_then(Value::as_f64)
        .expect("temperature should be present as number");
    assert!(
        (temp - 0.2).abs() < 1e-5,
        "expected temperature ~0.2, got {temp}"
    );
    assert_eq!(req1.body.get("seed").and_then(Value::as_u64), Some(42));

    // Request 2: unset options omitted, zero Authorization header.
    let req2 = &captured[1];
    assert!(
        !req2.headers.to_ascii_lowercase().contains("authorization:"),
        "unexpected Authorization header:\n{}",
        req2.headers
    );
    assert!(
        req2.body.get("response_format").is_none(),
        "response_format should be omitted when None: {}",
        req2.body
    );
    assert!(
        req2.body.get("temperature").is_none(),
        "temperature should be omitted when None: {}",
        req2.body
    );
    assert!(
        req2.body.get("seed").is_none(),
        "seed should be omitted when None: {}",
        req2.body
    );
}

#[tokio::test]
async fn ac2_chat_with_opts_retries_once_without_response_format_on_400_and_422_not_500() {
    let opts = ChatOpts {
        response_format: Some(ResponseFormat::JsonObject),
        temperature: Some(0.2),
        seed: Some(42),
    };

    // Subcase 1: HTTP 400 when response_format is present -> retries once without it.
    let server_400 = MockServer::start(|body, _idx| {
        if body.get("response_format").is_some() {
            (
                400,
                "Bad Request",
                r#"{"error":"response_format not supported"}"#.to_string(),
            )
        } else {
            (200, "OK", ok_chat_json(r#"{"recovered":"400"}"#))
        }
    });
    let client_400 = Client::new(server_400.base_url(), "test-model");
    let reply_400 = client_400
        .chat_with_opts(&[Message::user("sprite")], &opts)
        .await
        .expect("should succeed after 400 fallback retry");
    assert_eq!(reply_400, r#"{"recovered":"400"}"#);

    let reqs_400 = server_400.finish();
    assert_eq!(reqs_400.len(), 2, "expected 2 requests for 400 fallback");
    assert_eq!(
        reqs_400[0].body.get("response_format"),
        Some(&json!({"type": "json_object"}))
    );
    assert!(
        reqs_400[1].body.get("response_format").is_none(),
        "retry must omit response_format: {}",
        reqs_400[1].body
    );
    let retry_temp = reqs_400[1]
        .body
        .get("temperature")
        .and_then(Value::as_f64)
        .expect("retry must preserve temperature");
    assert!((retry_temp - 0.2).abs() < 1e-5);
    assert_eq!(
        reqs_400[1].body.get("seed").and_then(Value::as_u64),
        Some(42),
        "retry must preserve seed"
    );

    // Subcase 2: HTTP 422 when response_format is present -> retries once without it.
    let server_422 = MockServer::start(|body, _idx| {
        if body.get("response_format").is_some() {
            (
                422,
                "Unprocessable Entity",
                r#"{"error":"unsupported response_format"}"#.to_string(),
            )
        } else {
            (200, "OK", ok_chat_json(r#"{"recovered":"422"}"#))
        }
    });
    let client_422 = Client::new(server_422.base_url(), "test-model");
    let reply_422 = client_422
        .chat_with_opts(&[Message::user("sprite")], &opts)
        .await
        .expect("should succeed after 422 fallback retry");
    assert_eq!(reply_422, r#"{"recovered":"422"}"#);

    let reqs_422 = server_422.finish();
    assert_eq!(reqs_422.len(), 2, "expected 2 requests for 422 fallback");
    assert_eq!(
        reqs_422[0].body.get("response_format"),
        Some(&json!({"type": "json_object"}))
    );
    assert!(reqs_422[1].body.get("response_format").is_none());
    let retry_temp_422 = reqs_422[1]
        .body
        .get("temperature")
        .and_then(Value::as_f64)
        .expect("retry must preserve temperature on 422");
    assert!((retry_temp_422 - 0.2).abs() < 1e-5);
    assert_eq!(
        reqs_422[1].body.get("seed").and_then(Value::as_u64),
        Some(42)
    );

    // Subcase 3: HTTP 500 -> does NOT retry and returns Err.
    let server_500 = MockServer::start(|_body, _idx| {
        (
            500,
            "Internal Server Error",
            r#"{"error":"server exploded"}"#.to_string(),
        )
    });
    let client_500 = Client::new(server_500.base_url(), "test-model");
    let err_500 = client_500
        .chat_with_opts(&[Message::user("sprite")], &opts)
        .await
        .expect_err("HTTP 500 must return Err");
    assert!(
        err_500.contains("500"),
        "expected HTTP 500 in error message, got: {err_500}"
    );

    let reqs_500 = server_500.finish();
    assert_eq!(reqs_500.len(), 1, "HTTP 500 must not retry");
}

#[tokio::test]
async fn e2_double_400_makes_exactly_two_requests_and_returns_err() {
    let server = MockServer::start(|_body, _idx| {
        (
            400,
            "Bad Request",
            r#"{"error":"always bad request"}"#.to_string(),
        )
    });
    let client = Client::new(server.base_url(), "test-model");
    let opts = ChatOpts {
        response_format: Some(ResponseFormat::JsonObject),
        temperature: Some(0.2),
        seed: Some(42),
    };

    let err = client
        .chat_with_opts(&[Message::user("sprite")], &opts)
        .await
        .expect_err("double HTTP 400 must return Err");
    assert!(
        err.contains("400"),
        "expected HTTP 400 in error message, got: {err}"
    );

    let captured = server.finish();
    assert_eq!(
        captured.len(),
        2,
        "expected exactly 2 HTTP requests (initial + single retry)"
    );
    assert!(captured[0].body.get("response_format").is_some());
    assert!(captured[1].body.get("response_format").is_none());

    // Subcase 2: HTTP 400 when response_format is None -> does NOT retry and returns Err.
    let server_no_rf = MockServer::start(|_body, _idx| {
        (
            400,
            "Bad Request",
            r#"{"error":"bad request without response_format"}"#.to_string(),
        )
    });
    let client_no_rf = Client::new(server_no_rf.base_url(), "test-model");
    let err_no_rf = client_no_rf
        .chat_with_opts(&[Message::user("sprite")], &ChatOpts::default())
        .await
        .expect_err("HTTP 400 without response_format must return Err");
    assert!(
        err_no_rf.contains("400"),
        "expected HTTP 400 in error message, got: {err_no_rf}"
    );

    let captured_no_rf = server_no_rf.finish();
    assert_eq!(
        captured_no_rf.len(),
        1,
        "HTTP 400 without response_format must not retry"
    );
    assert!(captured_no_rf[0].body.get("response_format").is_none());
}

#[cfg(unix)]
#[tokio::test]
async fn e5_opencode_backend_chat_with_opts_ignores_http_options_and_succeeds() {
    use std::fs;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    use std::path::PathBuf;
    use std::process;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempStub {
        dir: PathBuf,
        script: PathBuf,
    }

    impl Drop for TempStub {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "conjure-structured-chat-opencode-{}-{nanos}",
        process::id()
    ));
    fs::create_dir(&dir).expect("create temp stub dir");
    let script = dir.join("opencode-stub.sh");
    let body = r#"#!/bin/sh
for arg in "$@"; do
  case "$arg" in
    *temperature*|*seed*|*response*format*|*json_object*)
      printf 'unexpected HTTP-only arg: %s\n' "$arg" >&2
      exit 2
      ;;
  esac
done
if [ "$1" = "run" ]; then
  printf '%s\n' '{"type":"text","part":{"text":"opencode-structured-ok"}}'
fi
"#;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o755)
        .open(&script)
        .expect("create stub script");
    file.write_all(body.as_bytes()).expect("write stub script");
    file.sync_all().expect("sync stub script");
    drop(file);
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("chmod stub script");

    let stub = TempStub { dir, script };
    let backend = Backend::OpenCode(
        OpenCodeCli::new(stub.script.to_string_lossy().into_owned(), "test-model")
            .with_working_dir(&stub.dir),
    );
    let opts = ChatOpts {
        response_format: Some(ResponseFormat::JsonObject),
        temperature: Some(0.2),
        seed: Some(42),
    };

    let reply = backend
        .chat_with_opts(&[Message::user("sprite")], &opts)
        .await
        .expect("OpenCode backend should ignore HTTP-only ChatOpts and succeed");
    assert_eq!(reply, "opencode-structured-ok");
}
