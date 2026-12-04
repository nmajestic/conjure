use std::env;
use std::fs;
use std::process::ExitCode;

use conjure_core::{
    Asset, AssetRequest, Dimensions, StyleCard, StyleCardRequest, generate, repair, verify_request,
};

const USAGE: &str = "\
usage:
  conjure generate <request.json> <seed>
  conjure expand <request.json> <spec.json>
  conjure validate <request.json> <assets.json>
  conjure repair <request.json> <assets.json>
  conjure models
  conjure agent <request.json> --base-url <url> --model <id> [--prompt <text>] [--reference <assets.json>]... [--from-assets <assets.json> --refine <instruction>] [--check-quality] [--critique] [--temperature <f32>] [--seed <u64>]
  conjure agent <request.json> --provider opencode --model <id> [--prompt <text>] [--reference <assets.json>]... [--from-assets <assets.json> --refine <instruction>] [--check-quality] [--critique] [--temperature <f32>] [--seed <u64>]
  conjure pack <pack.json> --base-url <url> --model <id> [--set <name>] [--keep-going] [--check-quality] [--critique] [--temperature <f32>] [--seed <u64>]
  conjure pack <pack.json> --provider opencode --model <id> [--set <name>] [--keep-going] [--check-quality] [--critique] [--temperature <f32>] [--seed <u64>]
  conjure bench --base-url <url> --model <id> [--runs <n>] [--check-quality] [--critique] [--temperature <f32>] [--seed <u64>] [--json]
  conjure bench --provider opencode --model <id> [--runs <n>] [--check-quality] [--critique] [--temperature <f32>] [--seed <u64>] [--json]
  conjure card-generate <prompt> --base-url <url> --model <id> [--palette-size <2-32>] [--tile-size <WxH>]
  conjure card-generate <prompt> --provider opencode --model <id> [--palette-size <2-32>] [--tile-size <WxH>]
  conjure card-generate <prompt> --provider offline [--palette-size <2-32>] [--tile-size <WxH>]
  conjure init
  conjure save <request.json> <assets.json> [--provenance <file.json>] [--prompt <text>] [--model <id>] [--provider <name>] [--repairs-used <u32>] [--parent-hash <hash-or-prefix>] [--spec <file.json>]
  conjure save-card <card.json>
  conjure palette import <file> [--card <hash-or-prefix>] [--as-swap <swap-name>]
  conjure ls [--tag <tag>] [--set <set-name>]
  conjure show [--meta] <hash-or-prefix>
  conjure export (<hash-or-prefix>... | --tag <tag> | --set <set-name>) --out <dir> [--layout <strip_horizontal|grid>] [--columns <n>] [--scale <n>] [--palette-swap <swap-or-card-or-file>] [--format <conjure|godot|aseprite|unity>] [--extrude <0-4>] [--padding <0-16>]
  conjure pivot <hash-or-prefix> (<x,y|top-left|center|bottom-center> | --clear)
  conjure tag <hash-or-prefix> <tag>
  conjure untag <hash-or-prefix> <tag>
  conjure rename <hash-or-prefix> <new-name>
  conjure rm <hash-or-prefix>
  conjure sets
  conjure set add <set-name> <hash-or-prefix>...
  conjure set rm <set-name> <hash-or-prefix>...
  conjure gc
  conjure mcp [--root <path>] [--http 127.0.0.1:9711]";

const AGENT_USAGE: &str = "\
usage: conjure agent <request.json> --base-url <url> --model <id> [--prompt <text>] [--reference <assets.json>]... [--from-assets <assets.json> --refine <instruction>] [--check-quality] [--critique] [--temperature <f32>] [--seed <u64>]
       conjure agent <request.json> --provider opencode --model <id> [--prompt <text>] [--reference <assets.json>]... [--from-assets <assets.json> --refine <instruction>] [--check-quality] [--critique] [--temperature <f32>] [--seed <u64>]";

const BENCH_USAGE: &str = "\
usage: conjure bench --base-url <url> --model <id> [--runs <n>] [--check-quality] [--critique] [--temperature <f32>] [--seed <u64>] [--json]
       conjure bench --provider opencode --model <id> [--runs <n>] [--check-quality] [--critique] [--temperature <f32>] [--seed <u64>] [--json]";

fn main() -> ExitCode {
    let argv: Vec<String> = env::args().collect();
    let args: Vec<String> = argv.iter().skip(1).cloned().collect();

    let Some(cmd) = args.first() else {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    };

    match cmd.as_str() {
        "generate" => run_generate(&args[1..]),
        "expand" => run_expand(&args[1..]),
        "validate" => run_validate(&args[1..]),
        "repair" => run_repair(&args[1..]),
        "models" => run_models(&argv),
        "agent" => run_agent(&args[1..]),
        "pack" => run_pack(&args[1..]),
        "bench" => run_bench_cmd(&args[1..]),
        "card-generate" => run_card_generate(&args[1..]),
        "init" => run_init(&args[1..]),
        "save" => run_save(&args[1..]),
        "save-card" => run_save_card(&args[1..]),
        "palette" => run_palette(&args[1..]),
        "ls" => run_ls(&args[1..]),
        "show" => run_show(&args[1..]),
        "export" => run_export(&args[1..]),
        "pivot" => run_pivot(&args[1..]),
        "tag" => run_tag(&args[1..]),
        "untag" => run_untag(&args[1..]),
        "rename" => run_rename(&args[1..]),
        "rm" => run_rm(&args[1..]),
        "sets" => run_sets(&args[1..]),
        "set" => run_set(&args[1..]),
        "gc" => run_gc(&args[1..]),
        "mcp" => run_mcp(&args[1..]),
        "help" | "--help" | "-h" => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("error: unknown command {other:?} (try `conjure help`)");
            ExitCode::from(2)
        }
    }
}

fn read_json<T: serde::de::DeserializeOwned>(path: &str) -> Result<T, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("cannot parse {path}: {e}"))
}

fn err(message: &str) -> ExitCode {
    eprintln!("error: {message}");
    ExitCode::from(2)
}

fn print_json<T: serde::Serialize>(value: &T) -> Result<(), String> {
    let json =
        serde_json::to_string_pretty(value).map_err(|e| format!("cannot serialize output: {e}"))?;
    println!("{json}");
    Ok(())
}

fn find_or_create_store() -> Result<conjure_store::Store, String> {
    let cwd = env::current_dir().map_err(|e| e.to_string())?;
    match conjure_store::locate(&cwd) {
        Ok(root) => conjure_store::Store::open(&root).map_err(|e| e.to_string()),
        Err(conjure_store::StoreError::NotFound(_)) => {
            conjure_store::Store::create(&cwd).map_err(|e| e.to_string())
        }
        Err(e) => Err(e.to_string()),
    }
}

fn open_store() -> Result<conjure_store::Store, String> {
    let cwd = env::current_dir().map_err(|e| e.to_string())?;
    let root = match conjure_store::locate(&cwd) {
        Ok(root) => root,
        Err(conjure_store::StoreError::NotFound(message)) => return Err(message),
        Err(e) => return Err(e.to_string()),
    };
    conjure_store::Store::open(&root).map_err(|e| e.to_string())
}

#[derive(serde::Serialize)]
struct SaveOutput {
    card_hash: String,
    asset_hashes: Vec<String>,
}

fn run_generate(args: &[String]) -> ExitCode {
    if args.len() != 2 {
        return err("generate expects <request.json> <seed>");
    }
    let request = match read_json::<AssetRequest>(&args[0]) {
        Ok(r) => r,
        Err(e) => return err(&e),
    };
    let seed = match args[1].parse::<u64>() {
        Ok(s) => s,
        Err(_) => return err(&format!("invalid seed {}", args[1])),
    };
    let assets = generate(&request, seed);
    if let Err(e) = print_json(&assets) {
        return err(&e);
    }
    ExitCode::SUCCESS
}

fn run_expand(args: &[String]) -> ExitCode {
    if args.len() != 2 {
        return err("expand expects <request.json> <spec.json>");
    }
    let request = match read_json::<AssetRequest>(&args[0]) {
        Ok(r) => r,
        Err(e) => return err(&e),
    };
    let spec = match read_json::<conjure_core::CompactSpec>(&args[1]) {
        Ok(s) => s,
        Err(e) => return err(&e),
    };
    match conjure_core::expand(&request, &spec) {
        Ok(assets) => {
            if let Err(e) = print_json(&assets) {
                return err(&e);
            }
            ExitCode::SUCCESS
        }
        Err(e) => err(&e),
    }
}

fn run_validate(args: &[String]) -> ExitCode {
    if args.len() != 2 {
        return err("validate expects <request.json> <assets.json>");
    }
    let request = match read_json::<AssetRequest>(&args[0]) {
        Ok(r) => r,
        Err(e) => return err(&e),
    };
    let assets = match read_json::<Vec<Asset>>(&args[1]) {
        Ok(a) => a,
        Err(e) => return err(&e),
    };
    if let Err(e) = request.style_card.validate() {
        eprintln!("error: invalid style card: {e}");
        return ExitCode::from(2);
    }
    let report = verify_request(&request, &assets);
    if let Err(e) = print_json(&report) {
        return err(&e);
    }
    if report.passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn run_repair(args: &[String]) -> ExitCode {
    if args.len() != 2 {
        return err("repair expects <request.json> <assets.json>");
    }
    let request = match read_json::<AssetRequest>(&args[0]) {
        Ok(r) => r,
        Err(e) => return err(&e),
    };
    let assets = match read_json::<Vec<Asset>>(&args[1]) {
        Ok(a) => a,
        Err(e) => return err(&e),
    };
    let fixed = repair(&request, &assets);
    if let Err(e) = print_json(&fixed) {
        return err(&e);
    }
    ExitCode::SUCCESS
}

fn run_models(argv: &[String]) -> ExitCode {
    if argv.len() != 2 {
        eprintln!("usage: conjure models");
        return ExitCode::from(2);
    }
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(e) => return err(&e.to_string()),
    };
    let urls = conjure_inference::local_urls();
    let servers = runtime.block_on(conjure_inference::discover(&urls));
    let mut local_found = 0;
    for server in &servers {
        local_found += server.models.len();
    }
    if local_found > 0 {
        println!("local servers:");
        for server in &servers {
            for model in &server.models {
                println!("{} {}", server.base_url, model);
            }
        }
    }

    let opencode_models = match runtime.block_on(conjure_inference::list_opencode_models(
        &conjure_inference::opencode_bin(),
    )) {
        Ok(models) => models,
        Err(e) => {
            eprintln!("opencode models unavailable: {e}");
            Vec::new()
        }
    };
    if !opencode_models.is_empty() {
        println!("opencode models:");
        for model in &opencode_models {
            println!("{model}");
        }
    }

    if local_found == 0 && opencode_models.is_empty() {
        eprintln!(
            "no local model servers and no opencode models found (tried the usual ports — run ollama/lmstudio/llama.cpp, or install opencode)"
        );
        return ExitCode::from(2);
    }
    ExitCode::SUCCESS
}

enum AgentSpec<'a> {
    Http { base_url: &'a str, model: &'a str },
    OpenCode { model: &'a str },
}

impl<'a> AgentSpec<'a> {
    fn resolve(
        provider: Option<&'a str>,
        base_url: Option<&'a str>,
        model: Option<&'a str>,
        usage: &str,
    ) -> Result<Self, ExitCode> {
        let resolved_provider = match (provider, base_url) {
            (Some(p), _) => p,
            (None, Some(_)) => "http",
            (None, None) => {
                eprintln!("{usage}");
                return Err(ExitCode::from(2));
            }
        };

        match resolved_provider {
            "http" => {
                let (Some(base_url), Some(model)) = (base_url, model) else {
                    eprintln!("{usage}");
                    return Err(ExitCode::from(2));
                };
                Ok(AgentSpec::Http { base_url, model })
            }
            "opencode" => {
                if base_url.is_some() {
                    return Err(err("--base-url is not supported with --provider opencode"));
                }
                let Some(model) = model else {
                    eprintln!("{usage}");
                    return Err(ExitCode::from(2));
                };
                Ok(AgentSpec::OpenCode { model })
            }
            other => Err(err(&format!(
                "unknown --provider {other:?} (expected http or opencode)"
            ))),
        }
    }

    fn backend(self) -> conjure_inference::Backend {
        match self {
            AgentSpec::Http { base_url, model } => {
                conjure_inference::Backend::Http(conjure_inference::Client::new(base_url, model))
            }
            AgentSpec::OpenCode { model } => conjure_inference::Backend::OpenCode(
                conjure_inference::OpenCodeCli::new(conjure_inference::opencode_bin(), model),
            ),
        }
    }
}

fn parse_temperature(raw: &str) -> Result<f32, String> {
    let parsed = raw
        .parse::<f32>()
        .map_err(|_| format!("invalid --temperature {raw:?} (expected finite number)"))?;
    if !parsed.is_finite() {
        return Err(format!(
            "invalid --temperature {raw:?} (expected finite number)"
        ));
    }
    Ok(parsed)
}

fn parse_seed(raw: &str) -> Result<u64, String> {
    raw.parse::<u64>()
        .map_err(|_| format!("invalid --seed {raw:?} (expected unsigned integer)"))
}

fn run_agent(args: &[String]) -> ExitCode {
    let Some(request_path) = args.first() else {
        eprintln!("{AGENT_USAGE}");
        return ExitCode::from(2);
    };

    let mut provider: Option<&str> = None;
    let mut base_url: Option<&str> = None;
    let mut model: Option<&str> = None;
    let mut prompt: Option<&str> = None;
    let mut references: Vec<&str> = Vec::new();
    let mut from_assets: Option<&str> = None;
    let mut refine: Option<&str> = None;
    let mut check_quality = false;
    let mut critique = false;
    let mut temperature: Option<f32> = None;
    let mut seed: Option<u64> = None;

    let mut i = 1;
    while i < args.len() {
        let flag = args[i].as_str();
        match flag {
            "--check-quality" => {
                check_quality = true;
                i += 1;
                continue;
            }
            "--critique" => {
                critique = true;
                i += 1;
                continue;
            }
            _ => {}
        }
        let Some(val) = args.get(i + 1) else {
            return err(&format!("missing value for {flag}"));
        };
        match flag {
            "--provider" => {
                if provider.is_some() {
                    return err("duplicate --provider flag");
                }
                provider = Some(val.as_str());
            }
            "--base-url" => {
                if base_url.is_some() {
                    return err("duplicate --base-url flag");
                }
                base_url = Some(val.as_str());
            }
            "--model" => {
                if model.is_some() {
                    return err("duplicate --model flag");
                }
                model = Some(val.as_str());
            }
            "--prompt" => {
                if prompt.is_some() {
                    return err("duplicate --prompt flag");
                }
                prompt = Some(val.as_str());
            }
            "--reference" => {
                references.push(val.as_str());
            }
            "--from-assets" => {
                if from_assets.is_some() {
                    return err("duplicate --from-assets flag");
                }
                from_assets = Some(val.as_str());
            }
            "--refine" => {
                if refine.is_some() {
                    return err("duplicate --refine flag");
                }
                refine = Some(val.as_str());
            }
            "--temperature" => {
                if temperature.is_some() {
                    return err("duplicate --temperature flag");
                }
                match parse_temperature(val) {
                    Ok(t) => temperature = Some(t),
                    Err(e) => return err(&e),
                }
            }
            "--seed" => {
                if seed.is_some() {
                    return err("duplicate --seed flag");
                }
                match parse_seed(val) {
                    Ok(s) => seed = Some(s),
                    Err(e) => return err(&e),
                }
            }
            other => return err(&format!("unknown flag {other:?}")),
        }
        i += 2;
    }

    let trimmed_prompt = match prompt {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return err("prompt must not be empty");
            }
            Some(trimmed.to_string())
        }
        None => None,
    };

    let trimmed_refine = match refine {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return err("refine instruction must not be empty");
            }
            Some(trimmed.to_string())
        }
        None => None,
    };

    if from_assets.is_some() != trimmed_refine.is_some() {
        return err("--refine and --from-assets must be provided together");
    }

    if references.len() > conjure_core::MAX_EXEMPLARS {
        return err("at most 2 --reference files are allowed");
    }

    let spec = match AgentSpec::resolve(provider, base_url, model, AGENT_USAGE) {
        Ok(s) => s,
        Err(code) => return code,
    };

    let mut request = match read_json::<AssetRequest>(request_path) {
        Ok(r) => r,
        Err(e) => return err(&e),
    };
    if let Some(p) = trimmed_prompt {
        request.prompt = Some(p);
    }
    if let Err(e) = request.style_card.validate() {
        eprintln!("error: invalid style card: {e}");
        return ExitCode::from(2);
    }

    let mut exemplars = Vec::with_capacity(references.len());
    for ref_path in &references {
        let assets = match read_json::<Vec<Asset>>(ref_path) {
            Ok(a) => a,
            Err(e) => return err(&e),
        };
        if assets.is_empty() {
            return err(&format!("reference file {ref_path} contains no assets"));
        }
        if assets[0].style_card_id != request.style_card.id {
            return err(&format!(
                "reference file {ref_path} style_card_id {:?} does not match request style_card.id {:?}",
                assets[0].style_card_id, request.style_card.id
            ));
        }
        let name = std::path::Path::new(ref_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("reference")
            .to_string();
        match conjure_core::exemplar_from_asset(&name, &assets[0]) {
            Ok(ex) => exemplars.push(ex),
            Err(e) => return err(&e),
        }
    }

    let refinement = match (from_assets, trimmed_refine) {
        (Some(from_path), Some(instruction)) => {
            let prev_assets = match read_json::<Vec<Asset>>(from_path) {
                Ok(a) => a,
                Err(e) => return err(&e),
            };
            let previous = match conjure_core::compact_from_assets(request.kind, &prev_assets) {
                Ok(p) => p,
                Err(e) => return err(&e),
            };
            Some(conjure_agent::Refinement {
                previous,
                instruction,
            })
        }
        (None, None) => None,
        _ => unreachable!(),
    };

    let context = conjure_agent::GenContext {
        exemplars,
        refinement,
    };

    let runtime = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(e) => return err(&e.to_string()),
    };
    let backend = spec.backend();
    let gen_opts = conjure_agent::GenOpts {
        check_quality,
        critique,
        temperature,
        seed,
        ..conjure_agent::GenOpts::default()
    };
    let result = match runtime.block_on(conjure_agent::generate_with_context(
        &backend, &request, &context, &gen_opts,
    )) {
        Ok(r) => r,
        Err(e) => return err(&e),
    };
    if let Err(e) = print_json(&result.assets) {
        return err(&e);
    }
    if result.used_fallback || result.repairs_used > 0 {
        eprintln!(
            "note: {} repair turns used, fallback engaged: {}",
            result.repairs_used, result.used_fallback
        );
    }
    ExitCode::SUCCESS
}

fn run_bench_cmd(args: &[String]) -> ExitCode {
    let mut provider: Option<&str> = None;
    let mut base_url: Option<&str> = None;
    let mut model: Option<&str> = None;
    let mut runs: Option<u32> = None;
    let mut check_quality = false;
    let mut critique = false;
    let mut temperature: Option<f32> = None;
    let mut seed: Option<u64> = None;
    let mut json_output = false;

    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        match flag {
            "--check-quality" => {
                check_quality = true;
                i += 1;
                continue;
            }
            "--critique" => {
                critique = true;
                i += 1;
                continue;
            }
            "--json" => {
                json_output = true;
                i += 1;
                continue;
            }
            _ => {}
        }
        let Some(val) = args.get(i + 1) else {
            return err(&format!("missing value for {flag}"));
        };
        match flag {
            "--provider" => {
                if provider.is_some() {
                    return err("duplicate --provider flag");
                }
                provider = Some(val.as_str());
            }
            "--base-url" => {
                if base_url.is_some() {
                    return err("duplicate --base-url flag");
                }
                base_url = Some(val.as_str());
            }
            "--model" => {
                if model.is_some() {
                    return err("duplicate --model flag");
                }
                model = Some(val.as_str());
            }
            "--runs" => {
                if runs.is_some() {
                    return err("duplicate --runs flag");
                }
                let parsed = match val.parse::<u32>() {
                    Ok(n) => n,
                    Err(_) => {
                        return err(&format!(
                            "invalid --runs {val:?} (expected positive integer)"
                        ));
                    }
                };
                if parsed == 0 {
                    return err("--runs must be >= 1");
                }
                runs = Some(parsed);
            }
            "--temperature" => {
                if temperature.is_some() {
                    return err("duplicate --temperature flag");
                }
                match parse_temperature(val) {
                    Ok(t) => temperature = Some(t),
                    Err(e) => return err(&e),
                }
            }
            "--seed" => {
                if seed.is_some() {
                    return err("duplicate --seed flag");
                }
                match parse_seed(val) {
                    Ok(s) => seed = Some(s),
                    Err(e) => return err(&e),
                }
            }
            other => return err(&format!("unknown flag {other:?}")),
        }
        i += 2;
    }

    let spec = match AgentSpec::resolve(provider, base_url, model, BENCH_USAGE) {
        Ok(s) => s,
        Err(code) => return code,
    };

    let bench_opts = conjure_agent::BenchOpts {
        runs: runs.unwrap_or(1),
        r#gen: conjure_agent::GenOpts {
            check_quality,
            critique,
            temperature,
            seed,
            ..conjure_agent::GenOpts::default()
        },
    };

    let runtime = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(e) => return err(&e.to_string()),
    };
    let backend = spec.backend();
    let cases = conjure_agent::default_bench_cases();
    let report = match runtime.block_on(conjure_agent::run_bench(&backend, &cases, &bench_opts)) {
        Ok(r) => r,
        Err(e) => return err(&e),
    };

    if json_output {
        if let Err(e) = print_json(&report) {
            return err(&e);
        }
    } else {
        print_bench_table(&report);
    }
    ExitCode::SUCCESS
}

fn print_bench_table(report: &conjure_agent::BenchReport) {
    println!(
        "{:<16} {:>5} {:>9} {:>8} {:>7} {:>8} {:>8} {:>9}",
        "CASE", "RUNS", "1ST-TRY", "NO-FALL", "QUAL", "FALLBACK", "AVG-REP", "AVG-MS"
    );
    for case in &report.cases {
        println!(
            "{:<16} {:>5} {:>9} {:>8} {:>7} {:>8} {:>8.2} {:>9.1}",
            case.name,
            case.total_runs,
            format!("{}/{}", case.first_try_passes, case.total_runs),
            format!("{}/{}", case.non_fallback_passes, case.total_runs),
            format!("{}/{}", case.quality_passes, case.total_runs),
            case.fallback_count,
            case.avg_repairs,
            case.avg_latency_ms,
        );
    }
    println!(
        "{:<16} {:>5} {:>9} {:>8} {:>7} {:>8} {:>8.2} {:>9.1}",
        "TOTAL",
        report.total_runs,
        format!("{}/{}", report.first_try_passes, report.total_runs),
        format!("{}/{}", report.non_fallback_passes, report.total_runs),
        format!("{}/{}", report.quality_passes, report.total_runs),
        report.fallback_count,
        report.avg_repairs,
        report.avg_latency_ms,
    );
}

fn parse_tile_size(raw: &str) -> Result<Dimensions, String> {
    let Some((w_str, h_str)) = raw.split_once('x').or_else(|| raw.split_once('X')) else {
        return Err(format!("invalid --tile-size {raw:?} (expected WxH)"));
    };
    let w = w_str
        .parse::<u32>()
        .map_err(|_| format!("invalid --tile-size {raw:?} (expected WxH)"))?;
    let h = h_str
        .parse::<u32>()
        .map_err(|_| format!("invalid --tile-size {raw:?} (expected WxH)"))?;
    Ok(Dimensions { w, h })
}

fn run_card_generate(args: &[String]) -> ExitCode {
    let Some(prompt) = args.first() else {
        return err(
            "card-generate expects <prompt> [--provider <http|opencode|offline>] [--base-url <url>] [--model <id>] [--palette-size <2-32>] [--tile-size <WxH>]",
        );
    };

    let mut provider: Option<&str> = None;
    let mut base_url: Option<&str> = None;
    let mut model: Option<&str> = None;
    let mut palette_size: Option<usize> = None;
    let mut tile_size: Option<Dimensions> = None;

    let mut i = 1;
    while i < args.len() {
        let flag = args[i].as_str();
        let Some(val) = args.get(i + 1) else {
            return err(&format!("missing value for {flag}"));
        };
        match flag {
            "--provider" => {
                if provider.is_some() {
                    return err("duplicate --provider flag");
                }
                provider = Some(val.as_str());
            }
            "--base-url" => {
                if base_url.is_some() {
                    return err("duplicate --base-url flag");
                }
                base_url = Some(val.as_str());
            }
            "--model" => {
                if model.is_some() {
                    return err("duplicate --model flag");
                }
                model = Some(val.as_str());
            }
            "--palette-size" => {
                if palette_size.is_some() {
                    return err("duplicate --palette-size flag");
                }
                let parsed = match val.parse::<usize>() {
                    Ok(n) => n,
                    Err(_) => return err(&format!("invalid --palette-size {val:?}")),
                };
                palette_size = Some(parsed);
            }
            "--tile-size" => {
                if tile_size.is_some() {
                    return err("duplicate --tile-size flag");
                }
                match parse_tile_size(val) {
                    Ok(dims) => tile_size = Some(dims),
                    Err(e) => return err(&e),
                }
            }
            other => return err(&format!("unknown flag {other:?}")),
        }
        i += 2;
    }

    let request = StyleCardRequest {
        prompt: prompt.clone(),
        palette_size,
        tile_size,
    };
    if let Err(e) = request.validate() {
        return err(&e);
    }

    let resolved_provider = match provider {
        Some(p) => p,
        None if base_url.is_some() => "http",
        None => return err("card-generate requires --provider or --base-url"),
    };

    match resolved_provider {
        "offline" => {
            if base_url.is_some() || model.is_some() {
                return err("--provider offline does not accept --base-url or --model");
            }
            let card = match conjure_core::generate_card(&request) {
                Ok(c) => c,
                Err(e) => return err(&e),
            };
            if let Err(e) = print_json(&card) {
                return err(&e);
            }
            ExitCode::SUCCESS
        }
        "http" => {
            let (Some(url), Some(m)) = (base_url, model) else {
                return err("--provider http requires both --base-url and --model");
            };
            let backend = conjure_inference::Backend::Http(conjure_inference::Client::new(url, m));
            run_card_generate_with_backend(&backend, &request)
        }
        "opencode" => {
            if base_url.is_some() {
                return err("--provider opencode does not accept --base-url");
            }
            let Some(m) = model else {
                return err("--provider opencode requires --model");
            };
            let backend = conjure_inference::Backend::OpenCode(
                conjure_inference::OpenCodeCli::new(conjure_inference::opencode_bin(), m),
            );
            run_card_generate_with_backend(&backend, &request)
        }
        other => err(&format!(
            "unknown provider {other:?} (expected http, opencode, or offline)"
        )),
    }
}

fn run_card_generate_with_backend(
    backend: &conjure_inference::Backend,
    request: &StyleCardRequest,
) -> ExitCode {
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(e) => return err(&e.to_string()),
    };
    let result = match runtime.block_on(conjure_agent::generate_card(
        backend,
        request,
        &conjure_agent::GenOpts::default(),
    )) {
        Ok(r) => r,
        Err(e) => return err(&e),
    };
    if let Err(e) = print_json(&result.style_card) {
        return err(&e);
    }
    if result.repairs_used > 0 {
        eprintln!("note: {} repair turn(s) used", result.repairs_used);
    }
    ExitCode::SUCCESS
}

#[derive(serde::Serialize)]
struct SaveCardOutput {
    card_hash: String,
}

fn run_save_card(args: &[String]) -> ExitCode {
    if args.len() != 1 {
        return err("save-card expects <card.json>");
    }
    let card = match read_json::<StyleCard>(&args[0]) {
        Ok(c) => c,
        Err(e) => return err(&e),
    };
    if let Err(e) = card.validate() {
        return err(&format!("invalid style card: {e}"));
    }
    let store = match find_or_create_store() {
        Ok(s) => s,
        Err(e) => return err(&e),
    };
    let card_hash = match store.save_card(&card) {
        Ok(h) => h,
        Err(e) => return err(&e.to_string()),
    };
    if let Err(e) = print_json(&SaveCardOutput { card_hash }) {
        return err(&e);
    }
    ExitCode::SUCCESS
}

fn run_init(args: &[String]) -> ExitCode {
    if !args.is_empty() {
        return err("init expects no arguments");
    }
    let cwd = match env::current_dir() {
        Ok(cwd) => cwd,
        Err(e) => return err(&e.to_string()),
    };
    match conjure_store::Store::create(&cwd) {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => err(&e.to_string()),
    }
}

fn run_save(args: &[String]) -> ExitCode {
    let mut positional: Vec<&str> = Vec::new();
    let mut provenance_path: Option<&str> = None;
    let mut prompt: Option<String> = None;
    let mut model: Option<String> = None;
    let mut provider: Option<String> = None;
    let mut repairs_used: Option<u32> = None;
    let mut parent_hash_raw: Option<&str> = None;
    let mut spec_path: Option<&str> = None;

    let mut i = 0;
    while i < args.len() {
        let token = args[i].as_str();
        if !token.starts_with("--") {
            positional.push(token);
            i += 1;
            continue;
        }
        let Some(value) = args.get(i + 1) else {
            return err(&format!("{token} expects a value"));
        };
        match token {
            "--provenance" => {
                if provenance_path.replace(value.as_str()).is_some() {
                    return err("duplicate --provenance flag");
                }
            }
            "--prompt" => {
                if prompt.replace(value.clone()).is_some() {
                    return err("duplicate --prompt flag");
                }
            }
            "--model" => {
                if model.replace(value.clone()).is_some() {
                    return err("duplicate --model flag");
                }
            }
            "--provider" => {
                if provider.replace(value.clone()).is_some() {
                    return err("duplicate --provider flag");
                }
            }
            "--repairs-used" => {
                if repairs_used.is_some() {
                    return err("duplicate --repairs-used flag");
                }
                match value.parse::<u32>() {
                    Ok(n) => repairs_used = Some(n),
                    Err(_) => return err("--repairs-used expects a whole number"),
                }
            }
            "--parent-hash" => {
                if parent_hash_raw.replace(value.as_str()).is_some() {
                    return err("duplicate --parent-hash flag");
                }
            }
            "--spec" => {
                if spec_path.replace(value.as_str()).is_some() {
                    return err("duplicate --spec flag");
                }
            }
            other => return err(&format!("unknown save option {other}")),
        }
        i += 2;
    }

    if positional.len() != 2 {
        return err("save expects <request.json> <assets.json>");
    }

    let request = match read_json::<AssetRequest>(positional[0]) {
        Ok(r) => r,
        Err(e) => return err(&e),
    };
    let assets = match read_json::<Vec<Asset>>(positional[1]) {
        Ok(a) => a,
        Err(e) => return err(&e),
    };

    let mut provenance = match provenance_path {
        Some(path) => match read_json::<conjure_store::Provenance>(path) {
            Ok(p) => p,
            Err(e) => return err(&e),
        },
        None => conjure_store::Provenance::default(),
    };
    if let Some(p) = prompt {
        provenance.prompt = Some(p);
    }
    if let Some(m) = model {
        provenance.model = Some(m);
    }
    if let Some(p) = provider {
        provenance.provider = Some(p);
    }
    if let Some(r) = repairs_used {
        provenance.repairs_used = Some(r);
    }
    if let Some(path) = spec_path {
        let raw = fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"));
        let raw = match raw {
            Ok(s) => s,
            Err(e) => return err(&e),
        };
        if let Err(e) = serde_json::from_str::<serde_json::Value>(&raw) {
            return err(&format!("cannot parse {path}: {e}"));
        }
        provenance.spec_json = Some(raw.trim().to_string());
    }

    let store = match find_or_create_store() {
        Ok(s) => s,
        Err(e) => return err(&e),
    };

    if let Some(raw) = parent_hash_raw {
        if raw.len() == 64 && raw.bytes().all(|b| b.is_ascii_hexdigit()) {
            provenance.parent_hash = Some(raw.to_ascii_lowercase());
        } else if (8..64).contains(&raw.len()) && raw.bytes().all(|b| b.is_ascii_hexdigit()) {
            match store.resolve_asset(raw) {
                Ok(h) => provenance.parent_hash = Some(h),
                Err(e) => return err(&e.to_string()),
            }
        } else {
            return err("invalid --parent-hash: expected 8..64 hex characters");
        }
    }

    let hashes = match store.save_assets_with_provenance(&request, &assets, &provenance) {
        Ok(h) => h,
        Err(conjure_store::StoreError::Verify(conjure_store::Verification(report))) => {
            if let Err(e) = print_json(&report) {
                return err(&e);
            }
            return ExitCode::from(1);
        }
        Err(e) => return err(&e.to_string()),
    };
    let card_hash = match conjure_store::card_hash(&request.style_card) {
        Ok(h) => h,
        Err(e) => return err(&e.to_string()),
    };
    let output = SaveOutput {
        card_hash,
        asset_hashes: hashes,
    };
    if let Err(e) = print_json(&output) {
        return err(&e);
    }
    ExitCode::SUCCESS
}

fn run_ls(args: &[String]) -> ExitCode {
    let mut tag: Option<String> = None;
    let mut set_name: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--tag" => {
                let Some(value) = args.get(i + 1) else {
                    return err("--tag expects a value");
                };
                if tag.replace(value.clone()).is_some() {
                    return err("duplicate --tag flag");
                }
                i += 2;
            }
            "--set" => {
                let Some(value) = args.get(i + 1) else {
                    return err("--set expects a value");
                };
                if set_name.replace(value.clone()).is_some() {
                    return err("duplicate --set flag");
                }
                i += 2;
            }
            _ => return err("ls expects [--tag <tag>] [--set <set-name>]"),
        }
    }
    let store = match open_store() {
        Ok(s) => s,
        Err(e) => return err(&e),
    };
    let cards = match store.list_cards() {
        Ok(c) => c,
        Err(e) => return err(&e.to_string()),
    };
    let assets = match set_name {
        Some(ref set) => match store.list_set_assets(set, tag.as_deref()) {
            Ok(a) => a,
            Err(e) => return err(&e.to_string()),
        },
        None => match store.list_assets(&conjure_store::ListFilter { tag }) {
            Ok(a) => a,
            Err(e) => return err(&e.to_string()),
        },
    };
    println!("cards:");
    for card in &cards {
        println!("  card {} {}", card.name, &card.hash[..16]);
    }
    println!("assets:");
    for summary in &assets {
        if summary.tags.is_empty() {
            println!(
                "  {} {} {}x{} {}",
                summary.name,
                summary.kind,
                summary.width,
                summary.height,
                &summary.hash[..16]
            );
        } else {
            println!(
                "  {} {} {}x{} {} tags:{}",
                summary.name,
                summary.kind,
                summary.width,
                summary.height,
                &summary.hash[..16],
                summary.tags.join(",")
            );
        }
    }
    ExitCode::SUCCESS
}

fn run_show(args: &[String]) -> ExitCode {
    let mut meta = false;
    let mut target: Option<&str> = None;
    for arg in args {
        match arg.as_str() {
            "--meta" => {
                if meta {
                    return err("duplicate --meta flag");
                }
                meta = true;
            }
            s if s.starts_with("--") => return err(&format!("unknown show option {s}")),
            s => {
                if target.replace(s).is_some() {
                    return err("show expects [--meta] <hash-or-prefix>");
                }
            }
        }
    }
    let Some(target) = target else {
        return err("show expects [--meta] <hash-or-prefix>");
    };
    let store = match open_store() {
        Ok(s) => s,
        Err(e) => return err(&e),
    };
    if meta {
        return match store.resolve_asset(target) {
            Ok(hash) => {
                let asset_meta = match store.asset_meta(&hash) {
                    Ok(m) => m,
                    Err(e) => return err(&e.to_string()),
                };
                if let Err(e) = print_json(&asset_meta) {
                    return err(&e);
                }
                ExitCode::SUCCESS
            }
            Err(conjure_store::StoreError::NotFound(_)) => match store.resolve_card(target) {
                Ok(_) => err("show --meta applies to assets, not style cards"),
                Err(_) => err(&format!("no card or asset matches {target}")),
            },
            Err(e) => err(&e.to_string()),
        };
    }
    match store.resolve_card(target) {
        Ok(hash) => {
            let card = match store.load_card(&hash) {
                Ok(c) => c,
                Err(e) => return err(&e.to_string()),
            };
            if let Err(e) = print_json(&card) {
                return err(&e);
            }
            ExitCode::SUCCESS
        }
        Err(conjure_store::StoreError::NotFound(_)) => match store.resolve_asset(target) {
            Ok(hash) => {
                let asset = match store.load_asset(&hash) {
                    Ok(a) => a,
                    Err(e) => return err(&e.to_string()),
                };
                if let Err(e) = print_json(&asset) {
                    return err(&e);
                }
                ExitCode::SUCCESS
            }
            Err(conjure_store::StoreError::NotFound(_)) => {
                err(&format!("no card or asset matches {target}"))
            }
            Err(e) => err(&e.to_string()),
        },
        Err(e) => err(&e.to_string()),
    }
}

/// Derives the output stem from the manifest image file name, refusing any
/// name that could escape the export directory. Refuses (does not sanitize)
/// slashes, absolute paths, `..` segments, hidden names, and non-ASCII.
fn safe_output_stem(file: &str) -> Option<String> {
    let stem = file.strip_suffix(".png")?;
    if stem.is_empty() {
        return None;
    }
    if stem.starts_with('.') {
        return None;
    }
    if !stem
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
    {
        return None;
    }
    if stem.split('.').any(|part| part.is_empty()) {
        return None; // blocks ".." segments
    }
    Some(stem.to_string())
}

fn run_palette(args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("import") => run_palette_import(&args[1..]),
        Some(other) => err(&format!("unknown palette subcommand {other:?}")),
        None => err("palette expects a subcommand (import)"),
    }
}

fn run_palette_import(args: &[String]) -> ExitCode {
    let mut file: Option<&str> = None;
    let mut card_prefix: Option<&str> = None;
    let mut as_swap: Option<&str> = None;

    let mut index = 0;
    while index < args.len() {
        let token = args[index].as_str();
        if !token.starts_with("--") {
            if file.replace(token).is_some() {
                return err("palette import accepts only one <file>");
            }
            index += 1;
            continue;
        }
        let value = args.get(index + 1);
        match token {
            "--card" => {
                let Some(value) = value else {
                    return err("--card expects a value");
                };
                if card_prefix.replace(value.as_str()).is_some() {
                    return err("duplicate --card flag");
                }
            }
            "--as-swap" => {
                let Some(value) = value else {
                    return err("--as-swap expects a value");
                };
                if as_swap.replace(value.as_str()).is_some() {
                    return err("duplicate --as-swap flag");
                }
            }
            other => return err(&format!("unknown palette import option {other}")),
        }
        index += 2;
    }

    let Some(file) = file else {
        return err("palette import expects <file>");
    };
    if as_swap.is_some() && card_prefix.is_none() {
        return err("--as-swap requires --card");
    }

    let palette = match conjure_store::read_palette_file(std::path::Path::new(file)) {
        Ok(p) => p,
        Err(e) => return err(&e.to_string()),
    };

    let Some(prefix) = card_prefix else {
        let json = match serde_json::to_string_pretty(&palette) {
            Ok(j) => j,
            Err(e) => return err(&format!("cannot serialize palette: {e}")),
        };
        println!("{json}");
        return ExitCode::SUCCESS;
    };

    let store = match open_store() {
        Ok(s) => s,
        Err(e) => return err(&e),
    };
    let card_hash = match store.resolve_card(prefix) {
        Ok(h) => h,
        Err(e) => return err(&e.to_string()),
    };
    let card = match store.load_card(&card_hash) {
        Ok(c) => c,
        Err(e) => return err(&e.to_string()),
    };
    let new_card = match as_swap {
        Some(swap_name) => {
            let mut updated = card.clone();
            updated.swaps.insert(swap_name.trim().to_string(), palette);
            updated
        }
        None => card.with_palette(palette),
    };
    let new_hash = match store.save_card(&new_card) {
        Ok(h) => h,
        Err(e) => return err(&e.to_string()),
    };
    println!("{new_hash}");
    ExitCode::SUCCESS
}

fn run_export(args: &[String]) -> ExitCode {
    let mut prefixes: Vec<&str> = Vec::new();
    let mut out_dir: Option<std::path::PathBuf> = None;
    let mut tag: Option<&str> = None;
    let mut set_name: Option<&str> = None;
    let mut layout: Option<&str> = None;
    let mut columns: Option<u32> = None;
    let mut scale: Option<u32> = None;
    let mut palette_swap: Option<&str> = None;
    let mut format: Option<conjure_export::ExportFormat> = None;
    let mut extrude: Option<u32> = None;
    let mut padding: Option<u32> = None;

    let mut index = 0;
    while index < args.len() {
        let token = args[index].as_str();
        if !token.starts_with("--") {
            prefixes.push(token);
            index += 1;
            continue;
        }
        let value = args.get(index + 1);
        match token {
            "--out" => {
                let Some(value) = value else {
                    return err("--out expects a value");
                };
                if out_dir.replace(std::path::PathBuf::from(value)).is_some() {
                    return err("duplicate --out flag");
                }
            }
            "--tag" => {
                let Some(value) = value else {
                    return err("--tag expects a value");
                };
                if tag.replace(value.as_str()).is_some() {
                    return err("duplicate --tag flag");
                }
            }
            "--set" => {
                let Some(value) = value else {
                    return err("--set expects a value");
                };
                if set_name.replace(value.as_str()).is_some() {
                    return err("duplicate --set flag");
                }
            }
            "--layout" => {
                let Some(value) = value else {
                    return err("--layout expects a value");
                };
                if layout.is_some() {
                    return err("duplicate --layout flag");
                }
                match value.as_str() {
                    "strip_horizontal" | "grid" => layout = Some(value.as_str()),
                    other => {
                        return err(&format!(
                            "unknown layout {other} (use strip_horizontal or grid)"
                        ));
                    }
                }
            }
            "--columns" => {
                let Some(value) = value else {
                    return err("--columns expects a value");
                };
                if columns.is_some() {
                    return err("duplicate --columns flag");
                }
                match value.parse::<u32>() {
                    Ok(n) => columns = Some(n),
                    Err(_) => return err("--columns expects a whole number"),
                }
            }
            "--scale" => {
                let Some(value) = value else {
                    return err("--scale expects a value");
                };
                if scale.is_some() {
                    return err("duplicate --scale flag");
                }
                match value.parse::<u32>() {
                    Ok(n) => scale = Some(n),
                    Err(_) => return err("--scale expects a whole number"),
                }
            }
            "--palette-swap" => {
                let Some(value) = value else {
                    return err("--palette-swap expects a value");
                };
                if palette_swap.replace(value.as_str()).is_some() {
                    return err("duplicate --palette-swap flag");
                }
            }
            "--format" => {
                let Some(value) = value else {
                    return err("--format expects a value");
                };
                if format.is_some() {
                    return err("duplicate --format flag");
                }
                match conjure_export::ExportFormat::parse(value) {
                    Ok(f) => format = Some(f),
                    Err(e) => return err(&e.to_string()),
                }
            }
            "--extrude" => {
                let Some(value) = value else {
                    return err("--extrude expects a value");
                };
                if extrude.is_some() {
                    return err("duplicate --extrude flag");
                }
                match value.parse::<u32>() {
                    Ok(n) if n <= conjure_export::MAX_EXTRUDE => extrude = Some(n),
                    Ok(_) => {
                        return err(&format!(
                            "--extrude must be between 0 and {}",
                            conjure_export::MAX_EXTRUDE
                        ));
                    }
                    Err(_) => return err("--extrude expects a whole number"),
                }
            }
            "--padding" => {
                let Some(value) = value else {
                    return err("--padding expects a value");
                };
                if padding.is_some() {
                    return err("duplicate --padding flag");
                }
                match value.parse::<u32>() {
                    Ok(n) if n <= conjure_export::MAX_PADDING => padding = Some(n),
                    Ok(_) => {
                        return err(&format!(
                            "--padding must be between 0 and {}",
                            conjure_export::MAX_PADDING
                        ));
                    }
                    Err(_) => return err("--padding expects a whole number"),
                }
            }
            other => return err(&format!("unknown export option {other}")),
        }
        index += 2;
    }

    let Some(out_dir) = out_dir else {
        return err("export expects <hash-or-prefix>... --out <dir>");
    };

    let selector_count = usize::from(!prefixes.is_empty())
        + usize::from(tag.is_some())
        + usize::from(set_name.is_some());
    if selector_count == 0 {
        return err(
            "export expects <hash-or-prefix>... --out <dir> (or --tag <tag> / --set <set>)",
        );
    }
    if selector_count > 1 {
        return err("export accepts only one of <hash-or-prefix>..., --tag, or --set");
    }

    let layout = match (layout, columns) {
        (Some("grid"), None) => return err("grid layout requires --columns"),
        (Some("grid"), Some(columns)) => conjure_export::SheetLayout::Grid { columns },
        (_, None) => conjure_export::SheetLayout::StripHorizontal,
        (_, Some(_)) => return err("--columns only applies to grid layout"),
    };
    let opts = conjure_export::ExportOpts {
        layout,
        scale: scale.unwrap_or(1),
    };
    let store = match open_store() {
        Ok(s) => s,
        Err(e) => return err(&e),
    };

    let summaries = if let Some(tag) = tag {
        let list = match store.list_tagged_assets_unique(tag) {
            Ok(s) => s,
            Err(e) => return err(&e.to_string()),
        };
        if list.is_empty() {
            return err(&format!("no assets match tag {tag:?}"));
        }
        list
    } else if let Some(set) = set_name {
        let list = match store.list_set_assets(set, None) {
            Ok(s) => s,
            Err(e) => return err(&e.to_string()),
        };
        if list.is_empty() {
            return err(&format!("set {set:?} has no assets"));
        }
        list
    } else {
        let mut list = Vec::with_capacity(prefixes.len());
        for prefix in prefixes {
            let hash = match store.resolve_asset(prefix) {
                Ok(h) => h,
                Err(e) => return err(&e.to_string()),
            };
            let summary = match store.asset_summary(&hash) {
                Ok(s) => s,
                Err(e) => return err(&e.to_string()),
            };
            list.push(summary);
        }
        list
    };
    let style_card_hash = summaries[0].style_card_hash.clone();
    if summaries
        .iter()
        .any(|s| s.style_card_hash != style_card_hash)
    {
        return err("export requires assets from one style card");
    }
    let card = match store.load_card(&style_card_hash) {
        Ok(c) => c,
        Err(e) => return err(&e.to_string()),
    };
    let mut assets = Vec::with_capacity(summaries.len());
    let mut names = Vec::with_capacity(summaries.len());
    for summary in &summaries {
        let asset = match store.load_asset(&summary.hash) {
            Ok(a) => a,
            Err(e) => return err(&e.to_string()),
        };
        assets.push(asset);
        names.push(summary.name.clone());
    }
    let resolved_swap = match palette_swap {
        Some(spec) => {
            let cwd = match env::current_dir() {
                Ok(d) => d,
                Err(e) => return err(&e.to_string()),
            };
            match store.resolve_palette_swap(&card, spec, &cwd) {
                Ok(r) => Some(r),
                Err(e) => return err(&e.to_string()),
            }
        }
        None => None,
    };
    let swap_ref = resolved_swap
        .as_ref()
        .map(|r| conjure_export::PaletteSwapRef {
            name: &r.name,
            palette: &r.palette,
        });
    let mut animation: Option<conjure_export::ManifestAnimation> = None;
    if !summaries.is_empty() && summaries.iter().all(|s| s.kind == "animation") {
        let mut metas = Vec::with_capacity(summaries.len());
        for summary in &summaries {
            match store.animation_meta(&summary.hash) {
                Ok(Some(meta)) => metas.push(meta),
                Ok(None) => break,
                Err(e) => return err(&e.to_string()),
            }
        }
        if metas.len() == summaries.len()
            && metas
                .windows(2)
                .all(|w| w[0].fps == w[1].fps && w[0].looping == w[1].looping)
        {
            animation = Some(conjure_export::ManifestAnimation {
                fps: metas[0].fps,
                looping: metas[0].looping,
            });
        }
    }
    let hashes: Vec<String> = summaries.iter().map(|s| s.hash.clone()).collect();
    let pivot_map = match store.get_pivots(&hashes) {
        Ok(m) => m,
        Err(e) => return err(&e.to_string()),
    };
    let pivots: Vec<conjure_core::Pivot> = hashes
        .iter()
        .map(|h| {
            pivot_map
                .get(h)
                .copied()
                .unwrap_or(conjure_core::Pivot::ZERO)
        })
        .collect();
    let bundle_opts = conjure_export::ExportBundleOpts {
        layout: opts.layout,
        scale: opts.scale,
        extrude: extrude.unwrap_or(0),
        padding: padding.unwrap_or(0),
        format: format.unwrap_or_default(),
        swap: swap_ref,
        animation,
        pivots: Some(&pivots),
        card_hash: Some(&style_card_hash),
    };
    let bundle = match conjure_export::export_bundle(&card, &assets, &names, &bundle_opts) {
        Ok(b) => b,
        Err(e) => return err(&e.to_string()),
    };
    if safe_output_stem(&bundle.png_name).is_none() {
        return err(&format!(
            "export output name {:?} is unsafe",
            bundle.png_name
        ));
    }
    for file in &bundle.files {
        if file.name.is_empty()
            || file.name.contains('/')
            || file.name.contains('\\')
            || file.name.contains("..")
        {
            return err(&format!("export output name {:?} is unsafe", file.name));
        }
    }
    if let Err(e) = fs::create_dir_all(&out_dir) {
        return err(&e.to_string());
    }
    let png_path = out_dir.join(&bundle.png_name);
    if let Err(e) = fs::write(&png_path, &bundle.png) {
        return err(&e.to_string());
    }
    let mut written_paths = Vec::with_capacity(1 + bundle.files.len());
    written_paths.push(png_path);
    for file in &bundle.files {
        let path = out_dir.join(&file.name);
        if let Err(e) = fs::write(&path, &file.content) {
            return err(&e.to_string());
        }
        written_paths.push(path);
    }
    for path in written_paths {
        println!("{}", path.display());
    }
    ExitCode::SUCCESS
}

fn run_pivot(args: &[String]) -> ExitCode {
    if args.len() != 2 {
        return err(
            "pivot expects <hash-or-prefix> (<x,y|top-left|center|bottom-center> | --clear)",
        );
    }
    let (prefix, spec_opt) = match (args[0].as_str(), args[1].as_str()) {
        ("--clear", "--clear") => {
            return err(
                "pivot expects <hash-or-prefix> (<x,y|top-left|center|bottom-center> | --clear)",
            );
        }
        ("--clear", p) => (p, None),
        (p, "--clear") => (p, None),
        (p, s) => (p, Some(s)),
    };
    let store = match open_store() {
        Ok(s) => s,
        Err(e) => return err(&e),
    };
    let hash = match store.resolve_asset(prefix) {
        Ok(h) => h,
        Err(conjure_store::StoreError::NotFound(_)) => {
            if store.resolve_card(prefix).is_ok() {
                return err(&format!("{prefix} is a style card, not an asset"));
            }
            return err(&format!("asset {prefix:?} not found"));
        }
        Err(e) => return err(&e.to_string()),
    };
    match spec_opt {
        None => {
            if let Err(e) = store.clear_pivot(&hash) {
                return err(&e.to_string());
            }
        }
        Some(spec) => {
            let summary = match store.asset_summary(&hash) {
                Ok(s) => s,
                Err(e) => return err(&e.to_string()),
            };
            let pivot = match conjure_core::parse_pivot_spec(spec, summary.width, summary.height) {
                Ok(p) => p,
                Err(e) => return err(&e.to_string()),
            };
            if let Err(e) = store.set_pivot(&hash, pivot) {
                return err(&e.to_string());
            }
        }
    }
    println!("{hash}");
    ExitCode::SUCCESS
}

fn run_tag(args: &[String]) -> ExitCode {
    if args.len() != 2 {
        return err("tag expects <hash-or-prefix> <tag>");
    }
    let store = match open_store() {
        Ok(s) => s,
        Err(e) => return err(&e),
    };
    let hash = match store.resolve_asset(&args[0]) {
        Ok(h) => h,
        Err(e) => return err(&e.to_string()),
    };
    match store.tag(&hash, &args[1]) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => err(&e.to_string()),
    }
}

fn run_untag(args: &[String]) -> ExitCode {
    if args.len() != 2 {
        return err("untag expects <hash-or-prefix> <tag>");
    }
    let store = match open_store() {
        Ok(s) => s,
        Err(e) => return err(&e),
    };
    let hash = match store.resolve_asset(&args[0]) {
        Ok(h) => h,
        Err(e) => return err(&e.to_string()),
    };
    match store.untag(&hash, &args[1]) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => err(&e.to_string()),
    }
}

fn run_rename(args: &[String]) -> ExitCode {
    if args.len() != 2 {
        return err("rename expects <hash-or-prefix> <new-name>");
    }
    let store = match open_store() {
        Ok(s) => s,
        Err(e) => return err(&e),
    };
    let hash = match store.resolve_asset(&args[0]) {
        Ok(h) => h,
        Err(e) => return err(&e.to_string()),
    };
    match store.rename_asset(&hash, &args[1]) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => err(&e.to_string()),
    }
}

fn run_rm(args: &[String]) -> ExitCode {
    if args.len() != 1 {
        return err("rm expects <hash-or-prefix>");
    }
    let store = match open_store() {
        Ok(s) => s,
        Err(e) => return err(&e),
    };
    let card_res = store.resolve_card(&args[0]);
    let asset_res = store.resolve_asset(&args[0]);
    match (card_res, asset_res) {
        (Ok(_), Ok(_)) => err(&format!(
            "ambiguous prefix {} matches both a card and an asset",
            args[0]
        )),
        (Err(conjure_store::StoreError::NotFound(_)), Ok(hash)) => {
            match store.delete_asset(&hash) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => err(&e.to_string()),
            }
        }
        (Ok(hash), Err(conjure_store::StoreError::NotFound(_))) => match store.delete_card(&hash) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => err(&e.to_string()),
        },
        (
            Err(conjure_store::StoreError::NotFound(_)),
            Err(conjure_store::StoreError::NotFound(_)),
        ) => err(&format!("no card or asset matches {}", args[0])),
        (Err(e), _) | (_, Err(e)) => err(&e.to_string()),
    }
}

fn run_sets(args: &[String]) -> ExitCode {
    if !args.is_empty() {
        return err("sets expects no arguments");
    }
    let store = match open_store() {
        Ok(s) => s,
        Err(e) => return err(&e),
    };
    let sets = match store.list_sets() {
        Ok(s) => s,
        Err(e) => return err(&e.to_string()),
    };
    println!("sets:");
    for set in &sets {
        println!("  {} {}", set.name, set.asset_count);
    }
    ExitCode::SUCCESS
}

fn run_set(args: &[String]) -> ExitCode {
    if args.len() < 3 {
        return err(
            "set expects `add <set-name> <hash-or-prefix>...` or `rm <set-name> <hash-or-prefix>...`",
        );
    }
    let subcmd = args[0].as_str();
    if subcmd != "add" && subcmd != "rm" {
        return err(
            "set expects `add <set-name> <hash-or-prefix>...` or `rm <set-name> <hash-or-prefix>...`",
        );
    }
    let set_name = &args[1];
    let store = match open_store() {
        Ok(s) => s,
        Err(e) => return err(&e),
    };
    let mut hashes = Vec::with_capacity(args.len() - 2);
    for prefix in &args[2..] {
        match store.resolve_asset(prefix) {
            Ok(h) => hashes.push(h),
            Err(e) => return err(&e.to_string()),
        }
    }
    let res = if subcmd == "add" {
        store.set_add(set_name, &hashes)
    } else {
        store.set_remove(set_name, &hashes)
    };
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => err(&e.to_string()),
    }
}

fn run_gc(args: &[String]) -> ExitCode {
    if !args.is_empty() {
        return err("gc expects no arguments");
    }
    let store = match open_store() {
        Ok(s) => s,
        Err(e) => return err(&e),
    };
    let report = match store.gc() {
        Ok(r) => r,
        Err(e) => return err(&e.to_string()),
    };
    println!(
        "removed {} orphan blob(s), kept {}",
        report.removed, report.kept
    );
    ExitCode::SUCCESS
}

fn run_mcp(args: &[String]) -> ExitCode {
    let mut root: Option<std::path::PathBuf> = None;
    let mut addr: Option<std::net::SocketAddr> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--root" => {
                if root.is_some() {
                    return err("mcp expects [--root <path>] [--http <addr>]");
                }
                let Some(value) = args.get(index + 1) else {
                    return err("mcp expects [--root <path>] [--http <addr>]");
                };
                root = Some(std::path::PathBuf::from(value));
                index += 2;
            }
            "--http" => {
                if addr.is_some() {
                    return err("mcp expects [--root <path>] [--http <addr>]");
                }
                let Some(value) = args.get(index + 1) else {
                    return err("mcp expects [--root <path>] [--http <addr>]");
                };
                match value.parse::<std::net::SocketAddr>() {
                    Ok(parsed) => addr = Some(parsed),
                    Err(_) => return err(&format!("invalid address {value}")),
                }
                index += 2;
            }
            _ => return err("mcp expects [--root <path>] [--http <addr>]"),
        }
    }

    let root = match root {
        Some(root) => root,
        None => match env::current_dir() {
            Ok(cwd) => cwd,
            Err(e) => return err(&e.to_string()),
        },
    };

    let runtime = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(e) => return err(&e.to_string()),
    };

    let result = match addr {
        Some(addr) => match conjure_mcp::check_loopback(addr) {
            Ok(()) => runtime.block_on(conjure_mcp::serve_http(root, addr)),
            Err(e) => return err(&e),
        },
        None => runtime.block_on(conjure_mcp::serve_stdio(root)),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => err(&e),
    }
}

const PACK_USAGE: &str = "\
usage: conjure pack <pack.json> --base-url <url> --model <id> [--set <name>] [--keep-going] [--check-quality] [--critique] [--temperature <f32>] [--seed <u64>]
       conjure pack <pack.json> --provider opencode --model <id> [--set <name>] [--keep-going] [--check-quality] [--critique] [--temperature <f32>] [--seed <u64>]";

#[derive(serde::Serialize)]
struct PackItemSummary {
    name: String,
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    asset_hashes: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    repairs_used: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    used_fallback: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(serde::Serialize)]
struct PackSummary {
    #[serde(skip_serializing_if = "Option::is_none")]
    card_hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    set: Option<String>,
    completed: usize,
    failed: usize,
    items: Vec<PackItemSummary>,
}

fn run_pack(args: &[String]) -> ExitCode {
    let mut pack_path: Option<&str> = None;
    let mut provider: Option<&str> = None;
    let mut base_url: Option<&str> = None;
    let mut model: Option<&str> = None;
    let mut set_name: Option<String> = None;
    let mut keep_going = false;
    let mut check_quality = false;
    let mut critique = false;
    let mut temperature: Option<f32> = None;
    let mut seed: Option<u64> = None;

    let mut index = 0;
    while index < args.len() {
        let token = args[index].as_str();
        if !token.starts_with("--") {
            if pack_path.is_some() {
                return err(&format!("unexpected argument {token}"));
            }
            pack_path = Some(token);
            index += 1;
            continue;
        }
        match token {
            "--keep-going" => {
                keep_going = true;
                index += 1;
                continue;
            }
            "--check-quality" => {
                check_quality = true;
                index += 1;
                continue;
            }
            "--critique" => {
                critique = true;
                index += 1;
                continue;
            }
            _ => {}
        }
        let value = args.get(index + 1);
        match token {
            "--provider" => {
                let Some(value) = value else {
                    return err("--provider expects a value");
                };
                if provider.replace(value.as_str()).is_some() {
                    return err("duplicate --provider flag");
                }
            }
            "--base-url" => {
                let Some(value) = value else {
                    return err("--base-url expects a value");
                };
                if base_url.replace(value.as_str()).is_some() {
                    return err("duplicate --base-url flag");
                }
            }
            "--model" => {
                let Some(value) = value else {
                    return err("--model expects a value");
                };
                if model.replace(value.as_str()).is_some() {
                    return err("duplicate --model flag");
                }
            }
            "--set" => {
                let Some(value) = value else {
                    return err("--set expects a value");
                };
                let trimmed = value.trim();
                if trimmed.is_empty() {
                    return err("--set must not be empty");
                }
                if set_name.replace(trimmed.to_string()).is_some() {
                    return err("duplicate --set flag");
                }
            }
            "--temperature" => {
                let Some(value) = value else {
                    return err("--temperature expects a value");
                };
                if temperature.is_some() {
                    return err("duplicate --temperature flag");
                }
                match parse_temperature(value) {
                    Ok(t) => temperature = Some(t),
                    Err(e) => return err(&e),
                }
            }
            "--seed" => {
                let Some(value) = value else {
                    return err("--seed expects a value");
                };
                if seed.is_some() {
                    return err("duplicate --seed flag");
                }
                match value.parse::<u64>() {
                    Ok(s) => seed = Some(s),
                    Err(_) => return err("--seed expects a whole number"),
                }
            }
            other => return err(&format!("unknown pack option {other}")),
        }
        index += 2;
    }

    let Some(pack_path) = pack_path else {
        eprintln!("{PACK_USAGE}");
        return ExitCode::from(2);
    };

    let spec = match AgentSpec::resolve(provider, base_url, model, PACK_USAGE) {
        Ok(s) => s,
        Err(code) => return code,
    };

    let pack = match read_json::<conjure_agent::PackSpec>(pack_path) {
        Ok(p) => p,
        Err(e) => return err(&e),
    };
    if let Err(e) = pack.validate() {
        return err(&e);
    }

    let (provider_name, model_name) = match spec {
        AgentSpec::Http { model, .. } => ("http", model),
        AgentSpec::OpenCode { model } => ("opencode", model),
    };
    let backend = spec.backend();
    let opts = conjure_agent::PackOpts {
        r#gen: conjure_agent::GenOpts {
            check_quality,
            critique,
            temperature,
            seed,
            ..Default::default()
        },
        keep_going,
    };

    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(r) => r,
        Err(e) => return err(&format!("failed to start async runtime: {e}")),
    };

    let result = match runtime.block_on(conjure_agent::run_pack(&backend, &pack, &opts)) {
        Ok(r) => r,
        Err(e) => return err(&e),
    };

    let mut store: Option<conjure_store::Store> = None;
    let mut card_hash: Option<String> = None;
    let mut all_saved_hashes: Vec<String> = Vec::new();
    let mut item_summaries = Vec::with_capacity(result.items.len());

    for item in result.items {
        match item.outcome {
            conjure_agent::PackItemOutcome::Ok {
                request,
                assets,
                repairs_used,
                used_fallback,
                spec_json,
            } => {
                let s = match &mut store {
                    Some(s) => s,
                    None => match find_or_create_store() {
                        Ok(new_store) => store.insert(new_store),
                        Err(e) => return err(&e),
                    },
                };
                if card_hash.is_none() {
                    match s.save_card(&pack.style_card) {
                        Ok(h) => card_hash = Some(h),
                        Err(e) => return err(&e.to_string()),
                    }
                }
                let provenance = conjure_store::Provenance {
                    model: Some(model_name.to_string()),
                    provider: Some(provider_name.to_string()),
                    repairs_used: Some(repairs_used),
                    spec_json,
                    prompt: request.prompt.clone(),
                    ..Default::default()
                };
                let hashes = match s.save_assets_with_provenance(&request, &assets, &provenance) {
                    Ok(h) => h,
                    Err(e) => return err(&e.to_string()),
                };
                all_saved_hashes.extend(hashes.iter().cloned());
                item_summaries.push(PackItemSummary {
                    name: item.name,
                    status: "ok",
                    asset_hashes: Some(hashes),
                    repairs_used: Some(repairs_used),
                    used_fallback: Some(used_fallback),
                    error: None,
                });
            }
            conjure_agent::PackItemOutcome::Err { error } => {
                item_summaries.push(PackItemSummary {
                    name: item.name,
                    status: "error",
                    asset_hashes: None,
                    repairs_used: None,
                    used_fallback: None,
                    error: Some(error),
                });
            }
        }
    }

    if let Some(ref set) = set_name
        && !all_saved_hashes.is_empty()
        && let Some(ref s) = store
        && let Err(e) = s.set_add(set, &all_saved_hashes)
    {
        return err(&e.to_string());
    }

    let summary = PackSummary {
        card_hash,
        set: if all_saved_hashes.is_empty() {
            None
        } else {
            set_name
        },
        completed: result.completed,
        failed: result.failed,
        items: item_summaries,
    };
    if let Err(e) = print_json(&summary) {
        return err(&e);
    }

    if result.failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
