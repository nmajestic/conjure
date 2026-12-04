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
        todo!()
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
    _backend: &conjure_inference::Backend,
    _pack: &PackSpec,
    _opts: &PackOpts,
) -> Result<PackResult, String> {
    todo!()
}
