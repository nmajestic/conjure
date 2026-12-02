mod card;
mod r#gen;
mod prompt;

pub use card::{CardGenResult, generate_card};
pub use r#gen::{GenEvent, GenObserver, GenOpts, GenResult, generate};
