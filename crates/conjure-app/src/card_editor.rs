pub struct PaletteSlotDraft {
    pub name: String,
    pub name_edit: rune::TextEdit,
    pub hex: String,
    pub hex_edit: rune::TextEdit,
}

pub struct SwapDraft {
    pub name: String,
    pub palette: Vec<PaletteSlotDraft>,
}

pub struct CardEditorState {
    pub source_hash: Option<String>,
    pub from_pending: bool,
    pub is_fork: bool,
    pub name: String,
    pub name_edit: rune::TextEdit,
    pub id: String,
    pub id_edit: rune::TextEdit,
    pub tile_w: String,
    pub tile_w_edit: rune::TextEdit,
    pub tile_h: String,
    pub tile_h_edit: rune::TextEdit,
    pub unit_scale: String,
    pub unit_scale_edit: rune::TextEdit,
    pub outline: conjure_core::Outline,
    pub outline_color: String,
    pub outline_color_edit: rune::TextEdit,
    pub shading: conjure_core::Shading,
    pub proportions: String,
    pub proportions_edit: rune::TextEdit,
    pub era: String,
    pub era_edit: rune::TextEdit,
    pub theme: String,
    pub theme_edit: rune::TextEdit,
    pub notes: String,
    pub notes_edit: rune::TextEdit,
    pub palette: Vec<PaletteSlotDraft>,
    pub swaps: Vec<SwapDraft>,
    pub new_swap_name: String,
    pub new_swap_name_edit: rune::TextEdit,
}

impl CardEditorState {
    pub fn from_card(
        _card: &conjure_core::StyleCard,
        _source_hash: Option<String>,
        _from_pending: bool,
    ) -> Self {
        todo!()
    }

    pub fn from_fork(_card: &conjure_core::StyleCard) -> Self {
        todo!()
    }

    pub fn set_name(&mut self, _value: impl Into<String>) {
        todo!()
    }

    pub fn set_id(&mut self, _value: impl Into<String>) {
        todo!()
    }

    pub fn set_tile_w(&mut self, _value: impl Into<String>) {
        todo!()
    }

    pub fn set_tile_h(&mut self, _value: impl Into<String>) {
        todo!()
    }

    pub fn set_unit_scale(&mut self, _value: impl Into<String>) {
        todo!()
    }

    pub fn set_outline_color(&mut self, _value: impl Into<String>) {
        todo!()
    }

    pub fn set_proportions(&mut self, _value: impl Into<String>) {
        todo!()
    }

    pub fn set_era(&mut self, _value: impl Into<String>) {
        todo!()
    }

    pub fn set_theme(&mut self, _value: impl Into<String>) {
        todo!()
    }

    pub fn set_notes(&mut self, _value: impl Into<String>) {
        todo!()
    }

    pub fn set_slot_name(&mut self, _index: usize, _value: impl Into<String>) {
        todo!()
    }

    pub fn set_slot_hex(&mut self, _index: usize, _value: impl Into<String>) {
        todo!()
    }

    pub fn add_color(&mut self) -> Result<(), String> {
        todo!()
    }

    pub fn remove_color(&mut self, _index: usize) -> Result<(), String> {
        todo!()
    }

    pub fn move_color_up(&mut self, _index: usize) -> Result<(), String> {
        todo!()
    }

    pub fn move_color_down(&mut self, _index: usize) -> Result<(), String> {
        todo!()
    }

    pub fn replace_palette(&mut self, _palette: Vec<conjure_core::PaletteColor>) {
        todo!()
    }

    pub fn set_new_swap_name(&mut self, _value: impl Into<String>) {
        todo!()
    }

    pub fn add_swap(&mut self) -> Result<(), String> {
        todo!()
    }

    pub fn remove_swap(&mut self, _name: &str) {
        todo!()
    }

    pub fn upsert_swap(
        &mut self,
        _name: String,
        _palette: Vec<conjure_core::PaletteColor>,
    ) -> Result<(), String> {
        todo!()
    }

    pub fn set_swap_slot_hex(
        &mut self,
        _swap_name: &str,
        _index: usize,
        _value: impl Into<String>,
    ) {
        todo!()
    }

    pub fn to_style_card(&self) -> Result<conjure_core::StyleCard, String> {
        todo!()
    }
}
