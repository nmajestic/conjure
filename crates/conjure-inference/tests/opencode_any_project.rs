#![cfg(unix)]

use std::collections::BTreeMap;
use std::fs;
use std::io::{ErrorKind, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use conjure_inference::{CONJURE_AGENT_CONFIG, Message, OpenCodeCli, list_opencode_models_in_dir};
use serde_json::Value;

static NONCE_SEQ: AtomicUsize = AtomicUsize::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let seq = NONCE_SEQ.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|since| since.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "conjure-opencode-any-project-{}-{seq}-{nanos}-{label}",
            process::id()
        ));
        fs::create_dir(&path)
            .unwrap_or_else(|err| panic!("failed to create temp dir {}: {err}", path.display()));
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.path, fs::Permissions::from_mode(0o755));
        let _ = fs::remove_dir_all(&self.path);
    }
}

struct Stub {
    dir: TempDir,
    script: PathBuf,
}

impl Stub {
    fn new(label: &str, body: impl FnOnce(&Path) -> String) -> Self {
        let dir = TempDir::new(label);
        let script = dir.path().join("stub.sh");
        write_executable(&script, &body(dir.path()));
        Self { dir, script }
    }

    fn bin(&self) -> String {
        self.script.to_string_lossy().into_owned()
    }

    fn artifact(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }
}

fn write_executable(path: &Path, body: &str) {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o755)
        .open(path)
        .unwrap_or_else(|err| panic!("failed to create stub {}: {err}", path.display()));
    file.write_all(body.as_bytes())
        .unwrap_or_else(|err| panic!("failed to write stub {}: {err}", path.display()));
    file.sync_all()
        .unwrap_or_else(|err| panic!("failed to sync stub {}: {err}", path.display()));
    drop(file);
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
        .unwrap_or_else(|err| panic!("failed to chmod stub {}: {err}", path.display()));
}

fn sh_quote(path: &Path) -> String {
    let raw = path.to_string_lossy();
    format!("'{}'", raw.replace('\'', "'\\''"))
}

fn run_capture_script(capture_dir: &Path, response_text: &str) -> String {
    let pwd_out = sh_quote(&capture_dir.join("pwd.txt"));
    let argv_out = sh_quote(&capture_dir.join("argv.bin"));
    let cfg_out = sh_quote(&capture_dir.join("config.json"));
    let env_out = sh_quote(&capture_dir.join("environ.bin"));
    format!(
        r#"#!/bin/sh
if [ "$1" = "run" ]; then
  pwd -P > {pwd_out}
  : > {argv_out}
  for arg in "$@"; do
    printf '%s\0' "$arg" >> {argv_out}
  done
  if [ -n "$OPENCODE_CONFIG_CONTENT" ]; then
    printf '%s' "$OPENCODE_CONFIG_CONTENT" > {cfg_out}
  elif [ -n "$OPENCODE_CONFIG" ] && [ -f "$OPENCODE_CONFIG" ]; then
    cat "$OPENCODE_CONFIG" > {cfg_out}
  elif [ -n "$OPENCODE_CONFIG_DIR" ] && [ -f "$OPENCODE_CONFIG_DIR/opencode.json" ]; then
    cat "$OPENCODE_CONFIG_DIR/opencode.json" > {cfg_out}
  fi
  if [ -r /proc/self/environ ]; then
    cat /proc/self/environ > {env_out}
  else
    env -0 > {env_out}
  fi
  printf '%s\n' '{{"type":"text","part":{{"text":"{response_text}"}}}}'
fi
"#
    )
}

fn assert_pwd_matches(captured_pwd_file: &Path, expected_dir: &Path) {
    let raw = fs::read_to_string(captured_pwd_file).unwrap_or_else(|err| {
        panic!(
            "failed to read captured pwd at {}: {err}",
            captured_pwd_file.display()
        )
    });
    let actual = PathBuf::from(raw.trim());
    let actual_canon = fs::canonicalize(&actual).unwrap_or(actual);
    let expected_canon =
        fs::canonicalize(expected_dir).unwrap_or_else(|_| expected_dir.to_path_buf());
    assert_eq!(
        actual_canon, expected_canon,
        "subprocess PWD did not match external working directory"
    );
}

fn assert_argv_has_conjure_agent(argv_file: &Path) {
    let bytes = fs::read(argv_file)
        .unwrap_or_else(|err| panic!("failed to read argv at {}: {err}", argv_file.display()));
    let args: Vec<String> = bytes
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .map(|part| String::from_utf8_lossy(part).into_owned())
        .collect();
    let has_agent_conjure = args
        .windows(2)
        .any(|pair| pair[0] == "--agent" && pair[1] == "conjure");
    assert!(
        has_agent_conjure,
        "expected `--agent conjure` in argv, got: {args:?}"
    );
}

fn assert_toolless_conjure_config(raw: &str, source: &str) -> Value {
    assert!(
        !raw.trim().is_empty(),
        "{source} must provide non-empty OpenCode JSON config"
    );
    let config: Value = serde_json::from_str(raw)
        .unwrap_or_else(|err| panic!("{source} is not valid JSON: {err}; raw={raw:?}"));
    let permissions = config
        .pointer("/agents/conjure/permissions")
        .and_then(Value::as_array)
        .unwrap_or_else(|| {
            panic!("{source} must define agents.conjure.permissions array; got: {config}")
        });
    assert!(
        permissions
            .iter()
            .all(|rule| rule.get("effect").and_then(Value::as_str) == Some("deny")),
        "{source} must only contain deny rules in agents.conjure.permissions; got: {permissions:?}"
    );
    for tool in ["*", "edit", "shell", "subagent"] {
        let denied = permissions.iter().any(|rule| {
            rule.get("action").and_then(Value::as_str) == Some(tool)
                && rule.get("resource").and_then(Value::as_str) == Some("*")
                && rule.get("effect").and_then(Value::as_str) == Some("deny")
        });
        assert!(
            denied,
            "{source} must deny `{tool}` on `*` in agents.conjure.permissions; got: {permissions:?}"
        );
    }
    config
}

fn assert_no_secret_json_keys(value: &Value, path: &str) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let normalized = key.to_ascii_lowercase().replace(['_', '-'], "");
                for forbidden in [
                    "apikey",
                    "secret",
                    "token",
                    "password",
                    "credential",
                    "authorization",
                    "bearer",
                ] {
                    assert!(
                        !normalized.contains(forbidden),
                        "config JSON contains credential-like key `{key}` at {path}"
                    );
                }
                assert_no_secret_json_keys(child, &format!("{path}.{key}"));
            }
        }
        Value::Array(items) => {
            for (idx, item) in items.iter().enumerate() {
                assert_no_secret_json_keys(item, &format!("{path}[{idx}]"));
            }
        }
        _ => {}
    }
}

fn collect_relative_paths(root: &Path) -> Vec<PathBuf> {
    fn walk(base: &Path, current: &Path, out: &mut Vec<PathBuf>) {
        let mut entries: Vec<_> = fs::read_dir(current)
            .unwrap_or_else(|err| panic!("failed to read dir {}: {err}", current.display()))
            .map(|entry| entry.expect("dir entry"))
            .collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let path = entry.path();
            let rel = path
                .strip_prefix(base)
                .expect("relative path")
                .to_path_buf();
            out.push(rel);
            if entry.file_type().expect("file type").is_dir() {
                walk(base, &path, out);
            }
        }
    }

    let mut paths = Vec::new();
    walk(root, root, &mut paths);
    paths
}

fn assert_dir_empty(dir: &Path) {
    let entries = collect_relative_paths(dir);
    assert!(
        entries.is_empty(),
        "expected 0 files created in {}, found: {entries:?}",
        dir.display()
    );
}

fn parse_nul_environ(bytes: &[u8]) -> BTreeMap<String, String> {
    let mut env = BTreeMap::new();
    for entry in bytes.split(|byte| *byte == 0) {
        if entry.is_empty() {
            continue;
        }
        if let Some(eq) = entry.iter().position(|byte| *byte == b'=') {
            let key = String::from_utf8_lossy(&entry[..eq]).into_owned();
            let val = String::from_utf8_lossy(&entry[eq + 1..]).into_owned();
            env.insert(key, val);
        }
    }
    env
}

#[tokio::test]
async fn ac1_chat_from_empty_external_dir_uses_toolless_conjure_config_without_modifying_dir() {
    assert_toolless_conjure_config(CONJURE_AGENT_CONFIG, "CONJURE_AGENT_CONFIG");

    let work_dir = TempDir::new("ac1-empty-work");
    let stub = Stub::new("ac1-stub", |capture| {
        run_capture_script(capture, "external-ok")
    });

    let result = OpenCodeCli::new(stub.bin(), "test-model")
        .with_working_dir(work_dir.path())
        .chat(&[Message::user("generate a stone tile")])
        .await;

    assert_eq!(result.unwrap(), "external-ok");
    assert_pwd_matches(&stub.artifact("pwd.txt"), work_dir.path());
    assert_argv_has_conjure_agent(&stub.artifact("argv.bin"));

    let delivered_cfg = fs::read_to_string(stub.artifact("config.json")).unwrap_or_else(|_| {
        panic!(
            "no OpenCode config was delivered via OPENCODE_CONFIG_CONTENT, OPENCODE_CONFIG, or OPENCODE_CONFIG_DIR"
        )
    });
    assert_toolless_conjure_config(&delivered_cfg, "delivered OpenCode config");
    assert_dir_empty(work_dir.path());
}

#[tokio::test]
async fn ac2_chat_preserves_unrelated_user_opencode_config_and_enforces_conjure_agent() {
    let work_dir = TempDir::new("ac2-user-cfg-work");
    let opencode_dir = work_dir.path().join(".opencode");
    fs::create_dir(&opencode_dir).expect("create .opencode");
    let user_config_path = opencode_dir.join("opencode.json");
    let original_bytes =
        br#"{"agents":{"builder":{"permissions":{"edit":"allow"}}},"theme":"solarized"}"#.to_vec();
    fs::write(&user_config_path, &original_bytes).expect("write user opencode.json");
    let before_paths = collect_relative_paths(work_dir.path());

    let stub = Stub::new("ac2-stub", |capture| {
        run_capture_script(capture, "user-cfg-ok")
    });

    let result = OpenCodeCli::new(stub.bin(), "test-model")
        .with_working_dir(work_dir.path())
        .chat(&[Message::user("generate a mossy brick")])
        .await;

    assert_eq!(result.unwrap(), "user-cfg-ok");
    assert_pwd_matches(&stub.artifact("pwd.txt"), work_dir.path());
    assert_argv_has_conjure_agent(&stub.artifact("argv.bin"));

    let delivered_cfg = fs::read_to_string(stub.artifact("config.json")).unwrap_or_else(|_| {
        panic!(
            "no OpenCode config was delivered via OPENCODE_CONFIG_CONTENT, OPENCODE_CONFIG, or OPENCODE_CONFIG_DIR"
        )
    });
    assert_toolless_conjure_config(&delivered_cfg, "delivered OpenCode config");

    let after_bytes = fs::read(&user_config_path).expect("read user opencode.json");
    assert_eq!(
        after_bytes, original_bytes,
        "user's .opencode/opencode.json was modified"
    );
    let after_paths = collect_relative_paths(work_dir.path());
    assert_eq!(
        after_paths, before_paths,
        "extra files were created or removed in user working directory"
    );
}

#[tokio::test]
async fn ac3_list_opencode_models_in_external_dir_returns_models_without_modifying_dir() {
    let work_dir = TempDir::new("ac3-models-work");
    let stub = Stub::new("ac3-stub", |capture| {
        let pwd_out = sh_quote(&capture.join("pwd.txt"));
        format!(
            r#"#!/bin/sh
if [ "$1" = "models" ]; then
  pwd -P > {pwd_out}
  printf 'provider/model-a\nprovider/model-b\n'
fi
"#
        )
    });

    let models = list_opencode_models_in_dir(&stub.bin(), Some(work_dir.path()), 10)
        .await
        .expect("list_opencode_models_in_dir should succeed");

    assert_eq!(
        models,
        vec![
            "provider/model-a".to_string(),
            "provider/model-b".to_string()
        ]
    );
    assert_pwd_matches(&stub.artifact("pwd.txt"), work_dir.path());
    assert_dir_empty(work_dir.path());
}

#[tokio::test]
async fn ac4_chat_injects_only_non_secret_conjure_config_and_no_credentials() {
    let const_cfg = assert_toolless_conjure_config(CONJURE_AGENT_CONFIG, "CONJURE_AGENT_CONFIG");
    assert_no_secret_json_keys(&const_cfg, "CONJURE_AGENT_CONFIG");

    let work_dir = TempDir::new("ac4-env-work");
    let stub = Stub::new("ac4-stub", |capture| {
        run_capture_script(capture, "no-secrets-ok")
    });
    let parent_env: BTreeMap<String, String> = std::env::vars().collect();

    let result = OpenCodeCli::new(stub.bin(), "test-model")
        .with_working_dir(work_dir.path())
        .chat(&[Message::user("hi")])
        .await;

    assert_eq!(result.unwrap(), "no-secrets-ok");
    assert_pwd_matches(&stub.artifact("pwd.txt"), work_dir.path());

    let environ_bytes = fs::read(stub.artifact("environ.bin")).expect("read child environ");
    let child_env = parse_nul_environ(&environ_bytes);

    let allowed_config_vars = [
        "OPENCODE_CONFIG_CONTENT",
        "OPENCODE_CONFIG",
        "OPENCODE_CONFIG_DIR",
    ];
    let shell_bookkeeping_vars = ["PWD", "OLDPWD", "SHLVL", "_"];

    for (key, child_val) in &child_env {
        if shell_bookkeeping_vars.contains(&key.as_str()) {
            continue;
        }
        if parent_env.get(key) != Some(child_val) {
            let upper = key.to_ascii_uppercase();
            for secret_marker in [
                "KEY",
                "TOKEN",
                "SECRET",
                "PASSWORD",
                "CREDENTIAL",
                "AUTH",
                "BEARER",
            ] {
                assert!(
                    !upper.contains(secret_marker),
                    "Conjure injected or modified credential-like env var `{key}`"
                );
            }
            assert!(
                allowed_config_vars.contains(&key.as_str()),
                "Conjure injected unexpected env var `{key}`"
            );
        }
    }

    assert!(
        allowed_config_vars
            .iter()
            .any(|var| child_env.get(*var).is_some_and(|val| !val.is_empty())),
        "expected Conjure to pass OpenCode config via one of {allowed_config_vars:?}"
    );

    let delivered_cfg = fs::read_to_string(stub.artifact("config.json"))
        .unwrap_or_else(|_| panic!("expected readable OpenCode config delivered to subprocess"));
    let delivered_json =
        assert_toolless_conjure_config(&delivered_cfg, "delivered OpenCode config");
    assert_no_secret_json_keys(&delivered_json, "delivered OpenCode config");
}

#[tokio::test]
async fn e1_chat_nonzero_exit_and_timeout_from_external_dir_leave_no_stray_files() {
    let parent_cfg_file = std::env::var("OPENCODE_CONFIG").ok();
    let parent_cfg_dir = std::env::var("OPENCODE_CONFIG_DIR").ok();

    // Subcase 1: non-zero exit from external directory.
    let err_work_dir = TempDir::new("e1-exit-work");
    let err_stub = Stub::new("e1-exit-stub", |capture| {
        let pwd_out = sh_quote(&capture.join("pwd.txt"));
        let cfg_file_out = sh_quote(&capture.join("cfg_file.txt"));
        let cfg_dir_out = sh_quote(&capture.join("cfg_dir.txt"));
        format!(
            r#"#!/bin/sh
if [ "$1" = "run" ]; then
  pwd -P > {pwd_out}
  printf '%s' "$OPENCODE_CONFIG" > {cfg_file_out}
  printf '%s' "$OPENCODE_CONFIG_DIR" > {cfg_dir_out}
  echo "boom from external" >&2
  exit 7
fi
"#
        )
    });

    let err = OpenCodeCli::new(err_stub.bin(), "test-model")
        .with_working_dir(err_work_dir.path())
        .chat(&[Message::user("fail")])
        .await
        .unwrap_err();

    assert!(err.contains("exited with 7"), "unexpected error: {err}");
    assert!(
        err.contains("boom from external"),
        "unexpected error: {err}"
    );
    assert_pwd_matches(&err_stub.artifact("pwd.txt"), err_work_dir.path());
    assert_dir_empty(err_work_dir.path());
    assert_temp_config_cleaned_up(
        &err_stub.artifact("cfg_file.txt"),
        parent_cfg_file.as_deref(),
    );
    assert_temp_config_cleaned_up(&err_stub.artifact("cfg_dir.txt"), parent_cfg_dir.as_deref());

    // Subcase 2: timeout from external directory.
    let timeout_work_dir = TempDir::new("e1-timeout-work");
    let timeout_stub = Stub::new("e1-timeout-stub", |capture| {
        let pwd_out = sh_quote(&capture.join("pwd.txt"));
        let cfg_file_out = sh_quote(&capture.join("cfg_file.txt"));
        let cfg_dir_out = sh_quote(&capture.join("cfg_dir.txt"));
        format!(
            r#"#!/bin/sh
if [ "$1" = "run" ]; then
  pwd -P > {pwd_out}
  printf '%s' "$OPENCODE_CONFIG" > {cfg_file_out}
  printf '%s' "$OPENCODE_CONFIG_DIR" > {cfg_dir_out}
  sleep 10
fi
"#
        )
    });

    let mut cli = OpenCodeCli::new(timeout_stub.bin(), "test-model")
        .with_working_dir(timeout_work_dir.path());
    cli.timeout_secs = 1;
    let timeout_err = cli.chat(&[Message::user("hang")]).await.unwrap_err();

    assert!(
        timeout_err.contains("timed out after 1s"),
        "unexpected timeout error: {timeout_err}"
    );
    assert_pwd_matches(&timeout_stub.artifact("pwd.txt"), timeout_work_dir.path());
    assert_dir_empty(timeout_work_dir.path());
    assert_temp_config_cleaned_up(
        &timeout_stub.artifact("cfg_file.txt"),
        parent_cfg_file.as_deref(),
    );
    assert_temp_config_cleaned_up(
        &timeout_stub.artifact("cfg_dir.txt"),
        parent_cfg_dir.as_deref(),
    );
}

fn assert_temp_config_cleaned_up(recorded_path_file: &Path, inherited_parent_value: Option<&str>) {
    let Ok(recorded) = fs::read_to_string(recorded_path_file) else {
        return;
    };
    let recorded = recorded.trim();
    if recorded.is_empty() || inherited_parent_value == Some(recorded) {
        return;
    }
    assert!(
        !Path::new(recorded).exists(),
        "temporary OpenCode config resource was not cleaned up: {recorded}"
    );
}

#[tokio::test]
async fn e2_chat_succeeds_from_read_only_working_dir() {
    let work_dir = TempDir::new("e2-readonly-work");
    fs::set_permissions(work_dir.path(), fs::Permissions::from_mode(0o555))
        .expect("chmod 0o555 on work_dir");

    // Confirm non-root enforcement while keeping work_dir clean if running as root.
    let probe = work_dir.path().join(".write-probe");
    match fs::write(&probe, b"x") {
        Ok(()) => {
            let _ = fs::remove_file(&probe);
        }
        Err(err) => {
            assert_eq!(
                err.kind(),
                ErrorKind::PermissionDenied,
                "expected permission denied on 0o555 dir, got: {err}"
            );
        }
    }

    let stub = Stub::new("e2-stub", |capture| {
        run_capture_script(capture, "readonly-ok")
    });

    let result = OpenCodeCli::new(stub.bin(), "test-model")
        .with_working_dir(work_dir.path())
        .chat(&[Message::user("generate in readonly dir")])
        .await;

    assert_eq!(result.unwrap(), "readonly-ok");
    assert_pwd_matches(&stub.artifact("pwd.txt"), work_dir.path());
    assert_argv_has_conjure_agent(&stub.artifact("argv.bin"));

    let delivered_cfg = fs::read_to_string(stub.artifact("config.json")).unwrap_or_else(|_| {
        panic!(
            "no OpenCode config was delivered via OPENCODE_CONFIG_CONTENT, OPENCODE_CONFIG, or OPENCODE_CONFIG_DIR"
        )
    });
    assert_toolless_conjure_config(&delivered_cfg, "delivered OpenCode config");
    assert_dir_empty(work_dir.path());
}
