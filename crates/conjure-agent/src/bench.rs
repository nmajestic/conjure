use conjure_core::AssetRequest;
use conjure_inference::Backend;
use serde::{Deserialize, Serialize};

use crate::r#gen::GenOpts;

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
    todo!("not implemented")
}

pub async fn run_bench(
    backend: &Backend,
    cases: &[BenchCase],
    opts: &BenchOpts,
) -> Result<BenchReport, String> {
    let _ = (backend, cases, opts);
    todo!("not implemented")
}
