use crate::r#gen::GenOpts;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PackItem {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    pub kind: conjure_core::AssetKind,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PackSpec {
    pub style_card: conjure_core::StyleCard,
    pub items: Vec<PackItem>,
}

impl PackSpec {
    pub fn validate(&self) -> Result<(), String> {
        if self.items.is_empty() {
            return Err("pack items must not be empty".to_string());
        }
        self.style_card.validate()?;
        for item in &self.items {
            if item.name.trim().is_empty() {
                return Err("pack item name must not be empty".to_string());
            }
            item.kind.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default)]
pub struct PackOpts {
    pub r#gen: GenOpts,
    pub keep_going: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::large_enum_variant)]
pub enum PackItemOutcome {
    Ok {
        request: conjure_core::AssetRequest,
        assets: Vec<conjure_core::Asset>,
        repairs_used: u32,
        used_fallback: bool,
        spec_json: Option<String>,
    },
    Err {
        error: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackItemResult {
    pub name: String,
    pub outcome: PackItemOutcome,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackResult {
    pub items: Vec<PackItemResult>,
    pub completed: usize,
    pub failed: usize,
}

pub async fn run_pack(
    backend: &conjure_inference::Backend,
    pack: &PackSpec,
    opts: &PackOpts,
) -> Result<PackResult, String> {
    pack.validate()?;

    let mut results = Vec::with_capacity(pack.items.len());
    let mut exemplars: Vec<conjure_core::ReferenceExemplar> = Vec::new();
    let mut completed = 0usize;
    let mut failed = 0usize;

    for item in &pack.items {
        let request = conjure_core::AssetRequest {
            kind: item.kind.clone(),
            name: item.name.clone(),
            prompt: item.prompt.clone(),
            style_card: pack.style_card.clone(),
        };
        let context = crate::r#gen::GenContext {
            exemplars: exemplars.clone(),
            refinement: None,
        };

        match crate::r#gen::generate_with_context(backend, &request, &context, &opts.r#gen).await {
            Ok(res) => {
                if let Some(asset) = res.assets.first()
                    && asset.width <= 32
                    && asset.height <= 32
                    && let Ok(rows) = conjure_core::asset_to_rows(asset)
                {
                    exemplars.push(conjure_core::ReferenceExemplar {
                        name: item.name.clone(),
                        width: asset.width,
                        height: asset.height,
                        rows,
                    });
                    if exemplars.len() > conjure_core::MAX_EXEMPLARS {
                        let excess = exemplars.len() - conjure_core::MAX_EXEMPLARS;
                        exemplars.drain(0..excess);
                    }
                }

                completed += 1;
                results.push(PackItemResult {
                    name: item.name.clone(),
                    outcome: PackItemOutcome::Ok {
                        request,
                        assets: res.assets,
                        repairs_used: res.repairs_used,
                        used_fallback: res.used_fallback,
                        spec_json: res.spec_json,
                    },
                });
            }
            Err(error) => {
                failed += 1;
                results.push(PackItemResult {
                    name: item.name.clone(),
                    outcome: PackItemOutcome::Err { error },
                });
                if !opts.keep_going {
                    break;
                }
            }
        }
    }

    Ok(PackResult {
        items: results,
        completed,
        failed,
    })
}
