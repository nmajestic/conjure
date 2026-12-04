use std::time::Instant;

use conjure_core::{AssetKind, AssetRequest, Dimensions, starter_card, verify_quality};
use conjure_inference::Backend;
use serde::{Deserialize, Serialize};

use crate::r#gen::{GenOpts, generate};

#[derive(Debug, Clone)]
pub struct BenchCase {
    pub name: String,
    pub request: AssetRequest,
}

#[derive(Debug, Clone)]
pub struct BenchOpts {
    pub runs: u32,
    pub r#gen: GenOpts,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BenchCaseReport {
    pub name: String,
    pub total_runs: u32,
    pub first_try_passes: u32,
    pub non_fallback_passes: u32,
    pub quality_passes: u32,
    pub fallback_count: u32,
    pub avg_repairs: f64,
    pub avg_latency_ms: f64,
    pub total_latency_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BenchReport {
    pub cases: Vec<BenchCaseReport>,
    pub total_runs: u32,
    pub first_try_passes: u32,
    pub non_fallback_passes: u32,
    pub quality_passes: u32,
    pub fallback_count: u32,
    pub avg_repairs: f64,
    pub avg_latency_ms: f64,
    pub total_latency_ms: u64,
}

pub fn default_bench_cases() -> Vec<BenchCase> {
    let dungeon = starter_card("dungeon-16bit").expect("built-in dungeon-16bit starter card");
    let gameboy = starter_card("gameboy-4color").expect("built-in gameboy-4color starter card");
    let cozy = starter_card("cozy-pastel").expect("built-in cozy-pastel starter card");

    vec![
        BenchCase {
            name: "dungeon-sprite".to_string(),
            request: AssetRequest {
                name: "dungeon-sprite".to_string(),
                prompt: Some("iron shield with torchlight highlight".to_string()),
                kind: AssetKind::Sprite {
                    size: Dimensions { w: 16, h: 16 },
                },
                style_card: dungeon.clone(),
            },
        },
        BenchCase {
            name: "dungeon-tiles".to_string(),
            request: AssetRequest {
                name: "dungeon-tiles".to_string(),
                prompt: Some("stone dungeon floor and moss-cracked wall tiles".to_string()),
                kind: AssetKind::Tileset {
                    tile_size: Dimensions { w: 8, h: 8 },
                    count: 3,
                    autotile: None,
                },
                style_card: dungeon,
            },
        },
        BenchCase {
            name: "gameboy-sprite".to_string(),
            request: AssetRequest {
                name: "gameboy-sprite".to_string(),
                prompt: Some("retro handheld hero knight".to_string()),
                kind: AssetKind::Sprite {
                    size: Dimensions { w: 16, h: 16 },
                },
                style_card: gameboy,
            },
        },
        BenchCase {
            name: "cozy-sprite".to_string(),
            request: AssetRequest {
                name: "cozy-sprite".to_string(),
                prompt: Some("cozy ceramic teacup with steam".to_string()),
                kind: AssetKind::Sprite {
                    size: Dimensions { w: 16, h: 16 },
                },
                style_card: cozy,
            },
        },
    ]
}

pub async fn run_bench(
    backend: &Backend,
    cases: &[BenchCase],
    opts: &BenchOpts,
) -> Result<BenchReport, String> {
    if opts.runs == 0 {
        return Err("runs must be >= 1".to_string());
    }

    let mut case_reports = Vec::with_capacity(cases.len());
    let mut all_total_runs: u32 = 0;
    let mut all_first_try_passes: u32 = 0;
    let mut all_non_fallback_passes: u32 = 0;
    let mut all_quality_passes: u32 = 0;
    let mut all_fallback_count: u32 = 0;
    let mut all_repairs: u64 = 0;
    let mut all_latency_ms: u64 = 0;

    for case in cases {
        let mut first_try_passes: u32 = 0;
        let mut non_fallback_passes: u32 = 0;
        let mut quality_passes: u32 = 0;
        let mut fallback_count: u32 = 0;
        let mut total_repairs: u64 = 0;
        let mut total_latency_ms: u64 = 0;

        for _ in 0..opts.runs {
            let start = Instant::now();
            let result = generate(backend, &case.request, &opts.r#gen).await?;
            let elapsed_ms = start.elapsed().as_millis() as u64;

            total_latency_ms = total_latency_ms.saturating_add(elapsed_ms);
            total_repairs = total_repairs.saturating_add(u64::from(result.repairs_used));

            if result.used_fallback {
                fallback_count += 1;
            } else {
                non_fallback_passes += 1;
                if result.repairs_used == 0 {
                    first_try_passes += 1;
                }
            }

            if verify_quality(&case.request, &result.assets).passed {
                quality_passes += 1;
            }
        }

        let runs_f64 = f64::from(opts.runs);
        case_reports.push(BenchCaseReport {
            name: case.name.clone(),
            total_runs: opts.runs,
            first_try_passes,
            non_fallback_passes,
            quality_passes,
            fallback_count,
            avg_repairs: total_repairs as f64 / runs_f64,
            avg_latency_ms: total_latency_ms as f64 / runs_f64,
            total_latency_ms,
        });

        all_total_runs = all_total_runs.saturating_add(opts.runs);
        all_first_try_passes = all_first_try_passes.saturating_add(first_try_passes);
        all_non_fallback_passes = all_non_fallback_passes.saturating_add(non_fallback_passes);
        all_quality_passes = all_quality_passes.saturating_add(quality_passes);
        all_fallback_count = all_fallback_count.saturating_add(fallback_count);
        all_repairs = all_repairs.saturating_add(total_repairs);
        all_latency_ms = all_latency_ms.saturating_add(total_latency_ms);
    }

    let (avg_repairs, avg_latency_ms) = if all_total_runs > 0 {
        let total_f64 = f64::from(all_total_runs);
        (
            all_repairs as f64 / total_f64,
            all_latency_ms as f64 / total_f64,
        )
    } else {
        (0.0, 0.0)
    };

    Ok(BenchReport {
        cases: case_reports,
        total_runs: all_total_runs,
        first_try_passes: all_first_try_passes,
        non_fallback_passes: all_non_fallback_passes,
        quality_passes: all_quality_passes,
        fallback_count: all_fallback_count,
        avg_repairs,
        avg_latency_ms,
        total_latency_ms: all_latency_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_bench_cases_cover_all_four_starter_scenarios() {
        let cases = default_bench_cases();
        let names: Vec<&str> = cases.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "dungeon-sprite",
                "dungeon-tiles",
                "gameboy-sprite",
                "cozy-sprite"
            ]
        );
        assert_eq!(cases[0].request.style_card.id, "dungeon-16bit");
        assert!(matches!(
            cases[0].request.kind,
            AssetKind::Sprite {
                size: Dimensions { w: 16, h: 16 }
            }
        ));
        assert_eq!(cases[1].request.style_card.id, "dungeon-16bit");
        assert!(matches!(
            cases[1].request.kind,
            AssetKind::Tileset {
                tile_size: Dimensions { w: 8, h: 8 },
                count: 3,
                ..
            }
        ));
        assert_eq!(cases[2].request.style_card.id, "gameboy-4color");
        assert!(matches!(
            cases[2].request.kind,
            AssetKind::Sprite {
                size: Dimensions { w: 16, h: 16 }
            }
        ));
        assert_eq!(cases[3].request.style_card.id, "cozy-pastel");
        assert!(matches!(
            cases[3].request.kind,
            AssetKind::Sprite {
                size: Dimensions { w: 16, h: 16 }
            }
        ));
    }

    #[tokio::test]
    async fn run_bench_rejects_zero_runs() {
        let backend = Backend::Http(conjure_inference::Client::new(
            "http://127.0.0.1:1",
            "unused",
        ));
        let opts = BenchOpts {
            runs: 0,
            r#gen: GenOpts::default(),
        };
        let err = run_bench(&backend, &default_bench_cases(), &opts)
            .await
            .unwrap_err();
        assert!(err.contains("runs"));
    }
}
