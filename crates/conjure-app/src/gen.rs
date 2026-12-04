use conjure_core::AssetRequest;

use crate::state::{AppState, Generated, Provider, RunState};

// The Start command crosses the channel once per generation, so the large
// request payload costs nothing; the boxed alternative would complicate the
// Wave 3 call sites for no gain.
#[allow(clippy::large_enum_variant)]
pub enum GenCommand {
    Discover {
        custom_base_url: Option<String>,
    },
    Start {
        run_id: u64,
        provider: Provider,
        model: String,
        base_url: String,
        request: AssetRequest,
        #[allow(dead_code)]
        context: conjure_agent::GenContext,
    },
    StartWithOpts {
        run_id: u64,
        provider: Provider,
        model: String,
        base_url: String,
        request: AssetRequest,
        context: conjure_agent::GenContext,
        check_quality: bool,
        critique: bool,
        parent_hash: Option<String>,
    },
    StartCard {
        run_id: u64,
        provider: Provider,
        model: String,
        base_url: String,
        request: conjure_core::StyleCardRequest,
    },
    Cancel,
}

pub fn event_line(event: &conjure_agent::GenEvent) -> String {
    match event {
        conjure_agent::GenEvent::ModelCall => "model call".to_string(),
        conjure_agent::GenEvent::SpecParsed => "spec parsed".to_string(),
        conjure_agent::GenEvent::VerifyFailed { errors } => {
            format!("verify failed: {errors} error(s)")
        }
        conjure_agent::GenEvent::RepairTurn { turn } => format!("repair turn {turn}"),
        conjure_agent::GenEvent::CritiqueTurn => "critique turn".to_string(),
        conjure_agent::GenEvent::CritiqueApproved => "critique approved".to_string(),
        conjure_agent::GenEvent::CritiqueRevised => "critique revised".to_string(),
        conjure_agent::GenEvent::CritiqueKept => "critique kept".to_string(),
        conjure_agent::GenEvent::FallbackEngaged => "fallback engaged".to_string(),
        conjure_agent::GenEvent::Passed => "passed".to_string(),
        conjure_agent::GenEvent::VerifyDiagnostic { message } => format!("diagnostic: {message}"),
    }
}

/// Same rule (and exact texts) as the CLI and MCP tool.
pub fn provider_rule(provider: &str, base_url: &str) -> Result<(), String> {
    match provider {
        "http" if base_url.is_empty() => Err("error: provider http requires base_url".to_string()),
        "opencode" if !base_url.is_empty() => {
            Err("error: provider opencode does not take base_url".to_string())
        }
        "http" | "opencode" => Ok(()),
        other => Err(format!(
            "error: unknown provider {other} (use http or opencode)"
        )),
    }
}

pub fn discovery_urls(custom_base_url: Option<&str>) -> Vec<String> {
    let mut urls = Vec::new();
    if let Some(raw) = custom_base_url {
        let trimmed = raw.trim();
        let rest = trimmed
            .strip_prefix("http://")
            .or_else(|| trimmed.strip_prefix("https://"));
        if let Some(after_scheme) = rest {
            let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
            if !authority.is_empty() && !authority.contains('@') {
                urls.push(trimmed.trim_end_matches('/').to_string());
            }
        }
    }
    for url in conjure_inference::local_urls() {
        let normalized = url.trim_end_matches('/');
        if !urls.iter().any(|u| u.trim_end_matches('/') == normalized) {
            urls.push(url);
        }
    }
    urls
}

pub fn apply_discovery(
    panel: &mut crate::state::GenPanel,
    models: Vec<(String, String)>,
    opencode_models: Vec<String>,
) {
    panel.models = models;
    panel.opencode_models = opencode_models;
    if panel.models.is_empty() && panel.opencode_models.is_empty() {
        panel.note = Some("no local model servers and no opencode models found".to_string());
        return;
    }
    if panel.note.as_deref() == Some("no local model servers and no opencode models found") {
        panel.note = None;
    }
    if panel.provider != Provider::Offline && panel.model.is_empty() {
        let target_url = panel.base_url.trim().trim_end_matches('/');
        if let Some((url, model)) = panel
            .models
            .iter()
            .find(|(u, _)| u.trim_end_matches('/') == target_url)
            .or_else(|| panel.models.first())
            .cloned()
        {
            panel.provider = Provider::Http;
            panel.set_base_url(url);
            panel.model = model;
        } else if let Some(model) = panel.opencode_models.first().cloned() {
            panel.provider = Provider::OpenCode;
            panel.model = model;
        }
    }
}

pub fn offline_seed(request: &AssetRequest) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    let prime: u64 = 0x100000001b3;
    let mut feed = |bytes: &[u8]| {
        for &b in bytes {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(prime);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(prime);
    };
    feed(request.style_card.id.as_bytes());
    feed(request.name.as_bytes());
    if let Some(prompt) = request.effective_prompt() {
        feed(prompt.as_bytes());
    }
    match request.kind {
        conjure_core::AssetKind::Sprite { size } => {
            feed(b"sprite");
            feed(&size.w.to_le_bytes());
            feed(&size.h.to_le_bytes());
        }
        conjure_core::AssetKind::Tileset {
            tile_size,
            count,
            autotile,
        } => {
            feed(b"tileset");
            feed(&tile_size.w.to_le_bytes());
            feed(&tile_size.h.to_le_bytes());
            feed(&(count as u64).to_le_bytes());
            feed(&[u8::from(autotile.is_some())]);
        }
        conjure_core::AssetKind::Animation {
            size,
            frames,
            fps,
            looping,
        } => {
            feed(b"animation");
            feed(&size.w.to_le_bytes());
            feed(&size.h.to_le_bytes());
            feed(&(frames as u64).to_le_bytes());
            feed(&fps.to_le_bytes());
            feed(&[u8::from(looping)]);
        }
    }
    hash
}

pub fn stage_pending_assets(state: &mut AppState, generated: Generated) {
    state.selection.clear();
    state.preview = None;
    state.r#gen.pending_card = None;
    state.r#gen.pending_tile = 0;
    let preview = generated.assets.first().and_then(|asset| {
        let composed = crate::pixels::compose_with_opts(
            asset,
            &generated.request.style_card,
            state.zoom,
            state.preview_opts(),
        );
        if composed.is_none() {
            state.notice = Some("preview exceeds viewer cap".to_string());
        }
        composed
    });
    state.r#gen.pending_preview = preview;
    state.player.clear();
    if let conjure_core::AssetKind::Animation { fps, looping, .. } = generated.request.kind {
        if generated.assets.len() >= 2 {
            state.player.frames = generated.assets.clone();
            state.player.frame_names = (0..generated.assets.len())
                .map(|i| format!("{}#{i}", generated.request.name))
                .collect();
            state.player.fps = fps.max(1);
            state.player.mode = if looping {
                crate::state::PlaybackMode::Loop
            } else {
                crate::state::PlaybackMode::Loop
            };
            state.player.direction_forward = true;
        }
    }
    state.r#gen.pending = Some(generated);
}

pub fn run_offline(state: &mut AppState, request: AssetRequest) {
    let started = std::time::Instant::now();
    state.r#gen.run_id = state.r#gen.run_id.wrapping_add(1);
    if let Some(tx) = &state.gen_tx {
        let _ = tx.send(GenCommand::Cancel);
    }
    let assets = conjure_core::generate(&request, offline_seed(&request));
    let report = conjure_core::verify_request(&request, &assets);
    let elapsed_ms = started.elapsed().as_millis() as u64;
    state.r#gen.events = vec!["offline placeholder".to_string()];
    state.r#gen.event_timings_ms = vec![elapsed_ms];
    state.r#gen.used_fallback = true;
    if report.passed {
        state.r#gen.state = RunState::Passed;
        let done_ms = started.elapsed().as_millis() as u64;
        state.r#gen.events.push("passed".to_string());
        state.r#gen.event_timings_ms.push(done_ms);
        state.r#gen.last_elapsed_ms = Some(done_ms);
        state.r#gen.note = Some("offline mode: assets are deterministic placeholders".to_string());
        state.r#gen.pending_provenance = Some(conjure_store::Provenance {
            prompt: request.prompt.clone(),
            model: None,
            provider: Some("offline".to_string()),
            repairs_used: Some(0),
            parent_hash: None,
            spec_json: None,
        });
        stage_pending_assets(
            state,
            Generated {
                request,
                assets,
                used_fallback: true,
            },
        );
    } else {
        state.r#gen.state = RunState::Failed;
        state.r#gen.last_elapsed_ms = Some(elapsed_ms);
        state.r#gen.pending_provenance = None;
        state.r#gen.note = report
            .errors
            .first()
            .map(|d| d.message.clone())
            .or_else(|| Some("offline verification failed".to_string()));
        state.r#gen.pending = None;
    }
}

pub fn offline_refine_seed(
    request: &AssetRequest,
    previous: &conjure_core::CompactSpec,
    instruction: &str,
) -> u64 {
    let mut hash: u64 = offline_seed(request);
    let prime: u64 = 0x100000001b3;
    let mut feed = |bytes: &[u8]| {
        for &b in bytes {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(prime);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(prime);
    };
    let prev_json = serde_json::to_string(previous).unwrap_or_default();
    feed(prev_json.as_bytes());
    feed(instruction.trim().as_bytes());
    hash
}

pub fn run_offline_refine(
    state: &mut AppState,
    request: AssetRequest,
    previous: conjure_core::CompactSpec,
    instruction: &str,
) {
    run_offline_refine_with_parent(state, request, previous, instruction, None);
}

pub fn run_offline_refine_with_parent(
    state: &mut AppState,
    request: AssetRequest,
    previous: conjure_core::CompactSpec,
    instruction: &str,
    parent_hash: Option<String>,
) {
    if instruction.trim().is_empty() {
        state.notice = Some("refine prompt is required".to_string());
        return;
    }
    let started = std::time::Instant::now();
    state.r#gen.run_id = state.r#gen.run_id.wrapping_add(1);
    if let Some(tx) = &state.gen_tx {
        let _ = tx.send(GenCommand::Cancel);
    }
    let assets = conjure_core::generate(
        &request,
        offline_refine_seed(&request, &previous, instruction),
    );
    let report = conjure_core::verify_request(&request, &assets);
    let elapsed_ms = started.elapsed().as_millis() as u64;
    state.r#gen.events = vec!["offline refine".to_string()];
    state.r#gen.event_timings_ms = vec![elapsed_ms];
    state.r#gen.used_fallback = true;
    if report.passed {
        state.r#gen.state = RunState::Passed;
        let done_ms = started.elapsed().as_millis() as u64;
        state.r#gen.events.push("passed".to_string());
        state.r#gen.event_timings_ms.push(done_ms);
        state.r#gen.last_elapsed_ms = Some(done_ms);
        state.r#gen.note = Some("offline mode: assets are deterministic placeholders".to_string());
        state.r#gen.pending_provenance = Some(conjure_store::Provenance {
            prompt: request
                .prompt
                .clone()
                .or_else(|| Some(instruction.trim().to_string())),
            model: None,
            provider: Some("offline".to_string()),
            repairs_used: Some(0),
            parent_hash,
            spec_json: None,
        });
        stage_pending_assets(
            state,
            Generated {
                request,
                assets,
                used_fallback: true,
            },
        );
    } else {
        state.r#gen.state = RunState::Failed;
        state.r#gen.last_elapsed_ms = Some(elapsed_ms);
        state.r#gen.pending_provenance = None;
        state.r#gen.note = report
            .errors
            .first()
            .map(|d| d.message.clone())
            .or_else(|| Some("offline verification failed".to_string()));
        state.r#gen.pending = None;
    }
}

pub fn run_offline_card(state: &mut AppState, request: conjure_core::StyleCardRequest) {
    let started = std::time::Instant::now();
    state.r#gen.run_id = state.r#gen.run_id.wrapping_add(1);
    if let Some(tx) = &state.gen_tx {
        let _ = tx.send(GenCommand::Cancel);
    }
    state.selection.clear();
    state.preview = None;
    state.r#gen.pending = None;
    state.r#gen.pending_preview = None;
    state.r#gen.pending_tile = 0;
    state.r#gen.used_fallback = false;
    match conjure_core::generate_card(&request) {
        Ok(card) => {
            let elapsed_ms = started.elapsed().as_millis() as u64;
            state.r#gen.events = vec!["offline card".to_string(), "passed".to_string()];
            state.r#gen.event_timings_ms = vec![elapsed_ms, elapsed_ms];
            state.r#gen.last_elapsed_ms = Some(elapsed_ms);
            state.r#gen.state = RunState::Passed;
            state.r#gen.note = Some("offline mode: deterministic style card ready".to_string());
            state.r#gen.pending_card = Some(card);
        }
        Err(e) => {
            let elapsed_ms = started.elapsed().as_millis() as u64;
            state.r#gen.events = vec!["offline card".to_string()];
            state.r#gen.event_timings_ms = vec![elapsed_ms];
            state.r#gen.last_elapsed_ms = Some(elapsed_ms);
            state.r#gen.state = RunState::Failed;
            state.r#gen.note = Some(format!("error: {e}"));
            state.r#gen.pending_card = None;
        }
    }
}

pub fn spawn(handle: rune::AppHandle<AppState>) -> std::sync::mpsc::Sender<GenCommand> {
    let (tx, rx) = std::sync::mpsc::channel();
    let current = std::sync::Arc::new(std::sync::Mutex::new(None::<tokio::task::JoinHandle<()>>));
    let discovery = std::sync::Arc::new(std::sync::Mutex::new(None::<tokio::task::JoinHandle<()>>));
    std::thread::spawn(move || {
        let Ok(rt) = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
        else {
            return;
        };
        for command in rx {
            run(&rt, &handle, &current, &discovery, command);
        }
    });
    tx
}

fn run(
    rt: &tokio::runtime::Runtime,
    handle: &rune::AppHandle<AppState>,
    current: &std::sync::Arc<std::sync::Mutex<Option<tokio::task::JoinHandle<()>>>>,
    discovery: &std::sync::Arc<std::sync::Mutex<Option<tokio::task::JoinHandle<()>>>>,
    command: GenCommand,
) {
    match command {
        GenCommand::Discover { custom_base_url } => {
            if let Some(join) = discovery.lock().unwrap().take() {
                join.abort();
            }
            let urls = discovery_urls(custom_base_url.as_deref());
            let bin = conjure_inference::opencode_bin();
            let handle = handle.clone();
            let join = rt.spawn(async move {
                let (servers, opencode) = tokio::join!(
                    conjure_inference::discover(&urls),
                    conjure_inference::list_opencode_models(&bin),
                );
                let mut models = Vec::new();
                for server in &servers {
                    for model in &server.models {
                        models.push((server.base_url.clone(), model.clone()));
                    }
                }
                let opencode_models = opencode.unwrap_or_default();
                handle.update(move |s, _| {
                    apply_discovery(&mut s.r#gen, models, opencode_models);
                });
            });
            *discovery.lock().unwrap() = Some(join);
        }
        GenCommand::Start {
            run_id,
            provider,
            model,
            base_url,
            request,
            context,
        } => {
            run(
                rt,
                handle,
                current,
                discovery,
                GenCommand::StartWithOpts {
                    run_id,
                    provider,
                    model,
                    base_url,
                    request,
                    context,
                    check_quality: false,
                    critique: false,
                    parent_hash: None,
                },
            );
        }
        GenCommand::StartWithOpts {
            run_id,
            provider,
            model,
            base_url,
            request,
            context,
            check_quality,
            critique,
            parent_hash,
        } => {
            if let Some(join) = current.lock().unwrap().take() {
                join.abort();
            }
            if provider == Provider::Offline {
                handle.update(move |s, _| {
                    if s.r#gen.run_id == run_id {
                        if let Some(r) = context.refinement {
                            run_offline_refine_with_parent(
                                s,
                                request,
                                r.previous,
                                &r.instruction,
                                parent_hash,
                            );
                        } else {
                            run_offline(s, request);
                        }
                    }
                });
                return;
            }
            if let Err(note) = provider_rule(provider.as_str(), &base_url) {
                handle.update(move |s, _| {
                    if s.r#gen.run_id != run_id {
                        return;
                    }
                    s.r#gen.note = Some(note);
                    s.r#gen.state = RunState::Failed;
                });
                return;
            }
            let backend = match provider {
                Provider::Http => conjure_inference::Backend::Http(conjure_inference::Client::new(
                    base_url.clone(),
                    model.clone(),
                )),
                Provider::OpenCode => {
                    conjure_inference::Backend::OpenCode(conjure_inference::OpenCodeCli::new(
                        conjure_inference::opencode_bin(),
                        model.clone(),
                    ))
                }
                Provider::Offline => unreachable!(),
            };
            handle.update(move |s, _| {
                if s.r#gen.run_id != run_id {
                    return;
                }
                s.r#gen.state = RunState::Running;
                s.r#gen.events.clear();
                s.r#gen.event_timings_ms.clear();
                s.r#gen.last_elapsed_ms = None;
                s.r#gen.pending_provenance = None;
                s.r#gen.note = None;
                s.r#gen.used_fallback = false;
                s.r#gen.pending = None;
                s.r#gen.pending_preview = None;
                s.r#gen.pending_tile = 0;
            });
            let started = std::time::Instant::now();
            // The observer stays cheap: handle.update only queues the closure.
            let observer_handle = handle.clone();
            let observer: conjure_agent::GenObserver =
                std::sync::Arc::new(move |event: &conjure_agent::GenEvent| {
                    let line = event_line(event);
                    let elapsed_ms = started.elapsed().as_millis() as u64;
                    let engaged = matches!(event, conjure_agent::GenEvent::FallbackEngaged);
                    observer_handle.update(move |s, _| {
                        if s.r#gen.run_id != run_id {
                            return;
                        }
                        s.r#gen.events.push(line);
                        s.r#gen.event_timings_ms.push(elapsed_ms);
                        if engaged {
                            s.r#gen.used_fallback = true;
                        }
                    });
                });
            let opts = conjure_agent::GenOpts {
                max_repairs: 3,
                check_quality,
                critique,
                on_event: Some(observer),
                ..conjure_agent::GenOpts::default()
            };
            let finish_handle = handle.clone();
            let join = rt.spawn(async move {
                let prompt = request.prompt.clone().or_else(|| {
                    context
                        .refinement
                        .as_ref()
                        .map(|r| r.instruction.trim().to_string())
                });
                match conjure_agent::generate_with_context(&backend, &request, &context, &opts)
                    .await
                {
                    Ok(result) => {
                        let elapsed_ms = started.elapsed().as_millis() as u64;
                        finish_handle.update(move |s, _| {
                            if s.r#gen.run_id != run_id {
                                return;
                            }
                            s.r#gen.state = RunState::Passed;
                            s.r#gen.last_elapsed_ms = Some(elapsed_ms);
                            s.r#gen.pending_provenance = Some(conjure_store::Provenance {
                                prompt,
                                model: Some(model),
                                provider: Some(provider.as_str().to_string()),
                                repairs_used: Some(result.repairs_used),
                                parent_hash,
                                spec_json: if result.used_fallback {
                                    None
                                } else {
                                    result.spec_json
                                },
                            });
                            stage_pending_assets(
                                s,
                                Generated {
                                    request,
                                    assets: result.assets,
                                    used_fallback: result.used_fallback,
                                },
                            );
                            if result.used_fallback {
                                s.r#gen.note = Some(
                                    "fallback engaged: assets are deterministic placeholders"
                                        .to_string(),
                                );
                            }
                        });
                    }
                    Err(e) => {
                        let elapsed_ms = started.elapsed().as_millis() as u64;
                        finish_handle.update(move |s, _| {
                            if s.r#gen.run_id != run_id {
                                return;
                            }
                            s.r#gen.state = RunState::Failed;
                            s.r#gen.last_elapsed_ms = Some(elapsed_ms);
                            s.r#gen.note = Some(format!("error: {e}"));
                        });
                    }
                }
            });
            *current.lock().unwrap() = Some(join);
        }
        GenCommand::StartCard {
            run_id,
            provider,
            model,
            base_url,
            request,
        } => {
            if let Some(join) = current.lock().unwrap().take() {
                join.abort();
            }
            if provider == Provider::Offline {
                handle.update(move |s, _| {
                    if s.r#gen.run_id == run_id {
                        run_offline_card(s, request);
                    }
                });
                return;
            }
            if let Err(note) = provider_rule(provider.as_str(), &base_url) {
                handle.update(move |s, _| {
                    if s.r#gen.run_id != run_id {
                        return;
                    }
                    s.r#gen.note = Some(note);
                    s.r#gen.state = RunState::Failed;
                });
                return;
            }
            let backend = match provider {
                Provider::Http => conjure_inference::Backend::Http(conjure_inference::Client::new(
                    base_url.clone(),
                    model.clone(),
                )),
                Provider::OpenCode => {
                    conjure_inference::Backend::OpenCode(conjure_inference::OpenCodeCli::new(
                        conjure_inference::opencode_bin(),
                        model.clone(),
                    ))
                }
                Provider::Offline => unreachable!(),
            };
            handle.update(move |s, _| {
                if s.r#gen.run_id != run_id {
                    return;
                }
                s.r#gen.state = RunState::Running;
                s.r#gen.events.clear();
                s.r#gen.event_timings_ms.clear();
                s.r#gen.last_elapsed_ms = None;
                s.r#gen.note = None;
                s.r#gen.used_fallback = false;
                s.r#gen.pending_card = None;
            });
            let started = std::time::Instant::now();
            let observer_handle = handle.clone();
            let observer: conjure_agent::GenObserver =
                std::sync::Arc::new(move |event: &conjure_agent::GenEvent| {
                    let line = event_line(event);
                    let elapsed_ms = started.elapsed().as_millis() as u64;
                    observer_handle.update(move |s, _| {
                        if s.r#gen.run_id != run_id {
                            return;
                        }
                        s.r#gen.events.push(line);
                        s.r#gen.event_timings_ms.push(elapsed_ms);
                    });
                });
            let opts = conjure_agent::GenOpts {
                max_repairs: 3,
                check_quality: false,
                on_event: Some(observer),
                ..conjure_agent::GenOpts::default()
            };
            let finish_handle = handle.clone();
            let join = rt.spawn(async move {
                match conjure_agent::generate_card(&backend, &request, &opts).await {
                    Ok(result) => {
                        let elapsed_ms = started.elapsed().as_millis() as u64;
                        finish_handle.update(move |s, _| {
                            if s.r#gen.run_id != run_id {
                                return;
                            }
                            s.selection.clear();
                            s.preview = None;
                            s.r#gen.pending = None;
                            s.r#gen.pending_preview = None;
                            s.r#gen.pending_tile = 0;
                            s.r#gen.state = RunState::Passed;
                            s.r#gen.last_elapsed_ms = Some(elapsed_ms);
                            s.r#gen.pending_card = Some(result.style_card);
                        });
                    }
                    Err(e) => {
                        let elapsed_ms = started.elapsed().as_millis() as u64;
                        finish_handle.update(move |s, _| {
                            if s.r#gen.run_id != run_id {
                                return;
                            }
                            s.r#gen.state = RunState::Failed;
                            s.r#gen.last_elapsed_ms = Some(elapsed_ms);
                            s.r#gen.note = Some(format!("error: {e}"));
                            s.r#gen.pending_card = None;
                        });
                    }
                }
            });
            *current.lock().unwrap() = Some(join);
        }
        GenCommand::Cancel => {
            if let Some(join) = current.lock().unwrap().take() {
                join.abort();
            }
            handle.update(|s, _| {
                if s.r#gen.state == RunState::Running {
                    s.r#gen.state = RunState::Idle;
                }
            });
        }
    }
}

pub fn format_elapsed_ms(ms: u64) -> String {
    if ms < 1000 {
        format!("+{ms}ms")
    } else {
        format!("+{:.1}s", ms as f64 / 1000.0)
    }
}

pub fn format_event_with_timing(event: &str, elapsed_ms: Option<u64>) -> String {
    match elapsed_ms {
        Some(ms) => format!("{event} ({})", format_elapsed_ms(ms)),
        None => event.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use conjure_agent::GenEvent;

    use super::*;

    #[test]
    fn event_lines_match_the_log_contract() {
        assert_eq!(event_line(&GenEvent::ModelCall), "model call");
        assert_eq!(event_line(&GenEvent::SpecParsed), "spec parsed");
        assert_eq!(
            event_line(&GenEvent::VerifyFailed { errors: 2 }),
            "verify failed: 2 error(s)"
        );
        assert_eq!(
            event_line(&GenEvent::RepairTurn { turn: 1 }),
            "repair turn 1"
        );
        assert_eq!(event_line(&GenEvent::CritiqueTurn), "critique turn");
        assert_eq!(event_line(&GenEvent::CritiqueApproved), "critique approved");
        assert_eq!(event_line(&GenEvent::CritiqueRevised), "critique revised");
        assert_eq!(event_line(&GenEvent::CritiqueKept), "critique kept");
        assert_eq!(event_line(&GenEvent::FallbackEngaged), "fallback engaged");
        assert_eq!(event_line(&GenEvent::Passed), "passed");
    }

    #[test]
    fn provider_rules_match_the_tool_error_texts() {
        assert_eq!(
            provider_rule("http", "").unwrap_err(),
            "error: provider http requires base_url"
        );
        assert_eq!(
            provider_rule("opencode", "http://localhost:11434/v1").unwrap_err(),
            "error: provider opencode does not take base_url"
        );
        assert_eq!(
            provider_rule("weird", "").unwrap_err(),
            "error: unknown provider weird (use http or opencode)"
        );
        assert!(provider_rule("http", "http://localhost:11434/v1").is_ok());
        assert!(provider_rule("opencode", "").is_ok());
    }
}
