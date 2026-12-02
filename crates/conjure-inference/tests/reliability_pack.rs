use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use conjure_inference::{CONJURE_AGENT_CONFIG, Client, Message, discover};

#[test]
fn ac2_opencode_config_is_schema_agnostic_and_denies_all_tools() {
    let config: serde_json::Value =
        serde_json::from_str(CONJURE_AGENT_CONFIG).expect("valid JSON config");

    let permissions = config["agents"]["conjure"]["permissions"]
        .as_array()
        .expect("agents.conjure.permissions array");
    assert!(!permissions.is_empty(), "permissions should not be empty");
    for rule in permissions {
        assert_eq!(
            rule["effect"].as_str(),
            Some("deny"),
            "permission must be deny: {rule}"
        );
    }

    let system = config["agents"]["conjure"]["system"]
        .as_str()
        .expect("agents.conjure.system string");
    assert!(
        !system.contains("Every row must be"),
        "system prompt must be schema-agnostic"
    );
    assert!(
        !system.contains("palette chart"),
        "system prompt must not hardcode palette chart"
    );
    assert!(
        system.contains("JSON"),
        "system prompt must instruct JSON-only output"
    );
}

#[tokio::test]
async fn ac6_discover_probes_endpoints_concurrently_in_input_order() {
    let mut urls = Vec::with_capacity(4);
    let mut handles = Vec::with_capacity(4);

    for i in 0..4 {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind listener");
        let addr = listener.local_addr().expect("local addr");
        urls.push(format!("http://{addr}/v1"));

        handles.push(thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                thread::sleep(Duration::from_millis(300));
                let body = format!(r#"{{"data":[{{"id":"m{i}"}}]}}"#);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        }));
    }

    let start = Instant::now();
    let servers = discover(&urls).await;
    let elapsed = start.elapsed();

    for h in handles {
        let _ = h.join();
    }

    assert!(
        elapsed < Duration::from_millis(800),
        "expected concurrent discovery under 800ms, took {elapsed:?}"
    );
    assert_eq!(servers.len(), 4);
    for (i, server) in servers.iter().enumerate() {
        assert_eq!(server.models, vec![format!("m{i}")]);
    }
}

#[tokio::test]
async fn e6_pooled_http_client_reuses_connection_without_auth_header() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind listener");
    let addr = listener.local_addr().expect("local addr");
    let accept_count = Arc::new(AtomicUsize::new(0));
    let accept_count_bg = Arc::clone(&accept_count);

    let handle = thread::spawn(move || {
        let _ = listener.set_nonblocking(false);
        let mut total_handled = 0usize;
        while let Ok((mut stream, _)) = listener.accept() {
            accept_count_bg.fetch_add(1, Ordering::SeqCst);
            let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));

            loop {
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
                    break;
                };

                let headers = String::from_utf8_lossy(&req_buf[..end]);
                assert!(
                    !headers.to_ascii_lowercase().contains("authorization:"),
                    "unexpected authorization header in request:\n{headers}"
                );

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

                let body = r#"{"choices":[{"message":{"role":"assistant","content":"ok"}}]}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                if stream.write_all(resp.as_bytes()).is_err() || stream.flush().is_err() {
                    break;
                }

                total_handled += 1;
                if total_handled >= 2 {
                    break;
                }
            }

            if total_handled >= 2 {
                break;
            }
        }
    });

    let client = Client::new(format!("http://{addr}/v1"), "test");
    let r1 = client.chat(&[Message::user("hi")]).await;
    let r2 = client.chat(&[Message::user("hi")]).await;

    let _ = handle.join();

    assert_eq!(r1.expect("first chat"), "ok");
    assert_eq!(r2.expect("second chat"), "ok");
    assert_eq!(accept_count.load(Ordering::SeqCst), 1);
}
