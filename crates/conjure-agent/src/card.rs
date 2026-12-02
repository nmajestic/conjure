use conjure_core::{StyleCard, StyleCardRequest};

use crate::GenOpts;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardGenResult {
    pub style_card: StyleCard,
    pub repairs_used: u32,
}

pub async fn generate_card(
    _backend: &conjure_inference::Backend,
    _request: &StyleCardRequest,
    _opts: &GenOpts,
) -> Result<CardGenResult, String> {
    todo!("not implemented")
}
