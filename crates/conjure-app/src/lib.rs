pub mod card_editor;
pub mod r#gen;
pub mod pixels;
pub mod session;
pub mod state;
pub mod store_io;
pub mod ui;

pub use state::AppState;

pub fn spec() -> rune::AppSpec<AppState> {
    let mut spec = rune::AppSpec::new("Conjure", (1100.0, 760.0), AppState::init, ui::view);
    spec.poll = Some(ui::poll);
    spec
}
