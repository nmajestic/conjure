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

impl PaletteSlotDraft {
    pub fn new(name: impl Into<String>, hex: impl Into<String>) -> Self {
        let name = name.into();
        let hex = hex.into();
        let name_edit = rune::TextEdit::new(&name);
        let hex_edit = rune::TextEdit::new(&hex);
        Self {
            name,
            name_edit,
            hex,
            hex_edit,
        }
    }
}

fn non_empty(s: &str) -> Option<String> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

impl CardEditorState {
    pub fn from_card(
        card: &conjure_core::StyleCard,
        source_hash: Option<String>,
        from_pending: bool,
    ) -> Self {
        let name = card.name.clone();
        let id = card.id.clone();
        let tile_w = card.grid.tile_size.w.to_string();
        let tile_h = card.grid.tile_size.h.to_string();
        let unit_scale = card.grid.unit_scale.to_string();
        let outline_color = card.style.outline_color.clone();
        let proportions = card.style.proportions.clone();
        let era = card.style.era.clone();
        let theme = card.style.theme.clone();
        let notes = card.style.notes.clone().unwrap_or_default();

        Self {
            source_hash,
            from_pending,
            is_fork: false,
            name_edit: rune::TextEdit::new(&name),
            name,
            id_edit: rune::TextEdit::new(&id),
            id,
            tile_w_edit: rune::TextEdit::new(&tile_w),
            tile_w,
            tile_h_edit: rune::TextEdit::new(&tile_h),
            tile_h,
            unit_scale_edit: rune::TextEdit::new(&unit_scale),
            unit_scale,
            outline: card.style.outline,
            outline_color_edit: rune::TextEdit::new(&outline_color),
            outline_color,
            shading: card.style.shading,
            proportions_edit: rune::TextEdit::new(&proportions),
            proportions,
            era_edit: rune::TextEdit::new(&era),
            era,
            theme_edit: rune::TextEdit::new(&theme),
            theme,
            notes_edit: rune::TextEdit::new(&notes),
            notes,
            palette: card
                .palette
                .iter()
                .map(|c| PaletteSlotDraft::new(&c.name, &c.hex))
                .collect(),
            swaps: card
                .swaps
                .iter()
                .map(|(k, v)| SwapDraft {
                    name: k.clone(),
                    palette: v
                        .iter()
                        .map(|c| PaletteSlotDraft::new(&c.name, &c.hex))
                        .collect(),
                })
                .collect(),
            new_swap_name: String::new(),
            new_swap_name_edit: rune::TextEdit::new(""),
        }
    }

    pub fn from_fork(card: &conjure_core::StyleCard) -> Self {
        let copy = card.fork_copy();
        let mut editor = Self::from_card(&copy, None, false);
        editor.is_fork = true;
        editor
    }

    pub fn set_name(&mut self, value: impl Into<String>) {
        self.name = value.into();
        self.name_edit = rune::TextEdit::new(&self.name);
    }

    pub fn set_id(&mut self, value: impl Into<String>) {
        self.id = value.into();
        self.id_edit = rune::TextEdit::new(&self.id);
    }

    pub fn set_tile_w(&mut self, value: impl Into<String>) {
        self.tile_w = value.into();
        self.tile_w_edit = rune::TextEdit::new(&self.tile_w);
    }

    pub fn set_tile_h(&mut self, value: impl Into<String>) {
        self.tile_h = value.into();
        self.tile_h_edit = rune::TextEdit::new(&self.tile_h);
    }

    pub fn set_unit_scale(&mut self, value: impl Into<String>) {
        self.unit_scale = value.into();
        self.unit_scale_edit = rune::TextEdit::new(&self.unit_scale);
    }

    pub fn set_outline_color(&mut self, value: impl Into<String>) {
        self.outline_color = value.into();
        self.outline_color_edit = rune::TextEdit::new(&self.outline_color);
    }

    pub fn set_proportions(&mut self, value: impl Into<String>) {
        self.proportions = value.into();
        self.proportions_edit = rune::TextEdit::new(&self.proportions);
    }

    pub fn set_era(&mut self, value: impl Into<String>) {
        self.era = value.into();
        self.era_edit = rune::TextEdit::new(&self.era);
    }

    pub fn set_theme(&mut self, value: impl Into<String>) {
        self.theme = value.into();
        self.theme_edit = rune::TextEdit::new(&self.theme);
    }

    pub fn set_notes(&mut self, value: impl Into<String>) {
        self.notes = value.into();
        self.notes_edit = rune::TextEdit::new(&self.notes);
    }

    pub fn set_slot_name(&mut self, index: usize, value: impl Into<String>) {
        if let Some(slot) = self.palette.get_mut(index) {
            slot.name = value.into();
            slot.name_edit = rune::TextEdit::new(&slot.name);
        }
    }

    pub fn set_slot_hex(&mut self, index: usize, value: impl Into<String>) {
        if let Some(slot) = self.palette.get_mut(index) {
            slot.hex = value.into();
            slot.hex_edit = rune::TextEdit::new(&slot.hex);
        }
    }

    pub fn add_color(&mut self) -> Result<(), String> {
        if self.palette.len() >= 32 {
            return Err("palette already has 32 colors".to_string());
        }
        let name = format!("color_{}", self.palette.len());
        let mut val: u32 = 0x888888;
        let hex = loop {
            let candidate = format!("#{:06x}", val & 0x00ff_ffff);
            if !self
                .palette
                .iter()
                .any(|c| c.hex.eq_ignore_ascii_case(&candidate))
            {
                break candidate;
            }
            val = val.wrapping_add(0x112233);
        };
        self.palette.push(PaletteSlotDraft::new(&name, &hex));
        Ok(())
    }

    pub fn remove_color(&mut self, index: usize) -> Result<(), String> {
        if index == 0 {
            return Err("cannot remove transparent slot 0".to_string());
        }
        if self.palette.len() <= 2 {
            return Err("palette must have at least 2 colors".to_string());
        }
        if index >= self.palette.len() {
            return Err(format!("invalid palette index {index}"));
        }
        self.palette.remove(index);
        for swap in &mut self.swaps {
            if index < swap.palette.len() {
                swap.palette.remove(index);
            }
        }
        Ok(())
    }

    pub fn move_color_up(&mut self, index: usize) -> Result<(), String> {
        if index <= 1 || index >= self.palette.len() {
            return Err(format!("cannot move slot {index} up"));
        }
        self.palette.swap(index - 1, index);
        for swap in &mut self.swaps {
            if index < swap.palette.len() {
                swap.palette.swap(index - 1, index);
            }
        }
        Ok(())
    }

    pub fn move_color_down(&mut self, index: usize) -> Result<(), String> {
        if index == 0 || index + 1 >= self.palette.len() {
            return Err(format!("cannot move slot {index} down"));
        }
        self.palette.swap(index, index + 1);
        for swap in &mut self.swaps {
            if index + 1 < swap.palette.len() {
                swap.palette.swap(index, index + 1);
            }
        }
        Ok(())
    }

    pub fn replace_palette(&mut self, palette: Vec<conjure_core::PaletteColor>) {
        self.palette = palette
            .into_iter()
            .map(|c| PaletteSlotDraft::new(c.name, c.hex))
            .collect();
    }

    pub fn set_new_swap_name(&mut self, value: impl Into<String>) {
        self.new_swap_name = value.into();
        self.new_swap_name_edit = rune::TextEdit::new(&self.new_swap_name);
    }

    pub fn add_swap(&mut self) -> Result<(), String> {
        let name = self.new_swap_name.trim().to_string();
        if name.is_empty() {
            return Err("swap name cannot be empty".to_string());
        }
        if self.swaps.iter().any(|s| s.name == name) {
            return Err(format!("swap '{name}' already exists"));
        }
        let palette = self
            .palette
            .iter()
            .map(|c| PaletteSlotDraft::new(&c.name, &c.hex))
            .collect();
        self.swaps.push(SwapDraft { name, palette });
        self.set_new_swap_name("");
        Ok(())
    }

    pub fn remove_swap(&mut self, name: &str) {
        self.swaps.retain(|s| s.name != name);
    }

    pub fn upsert_swap(
        &mut self,
        name: String,
        palette: Vec<conjure_core::PaletteColor>,
    ) -> Result<(), String> {
        let name = name.trim().to_string();
        if name.is_empty() {
            return Err("swap name cannot be empty".to_string());
        }
        let draft_palette: Vec<PaletteSlotDraft> = palette
            .into_iter()
            .map(|c| PaletteSlotDraft::new(c.name, c.hex))
            .collect();
        if let Some(existing) = self.swaps.iter_mut().find(|s| s.name == name) {
            existing.palette = draft_palette;
        } else {
            self.swaps.push(SwapDraft {
                name,
                palette: draft_palette,
            });
        }
        Ok(())
    }

    pub fn set_swap_slot_hex(&mut self, swap_name: &str, index: usize, value: impl Into<String>) {
        if let Some(swap) = self.swaps.iter_mut().find(|s| s.name == swap_name)
            && let Some(slot) = swap.palette.get_mut(index)
        {
            slot.hex = value.into();
            slot.hex_edit = rune::TextEdit::new(&slot.hex);
        }
    }

    pub fn to_style_card(&self) -> Result<conjure_core::StyleCard, String> {
        let tile_w: u32 = self
            .tile_w
            .trim()
            .parse()
            .map_err(|_| "invalid tile_w".to_string())?;
        let tile_h: u32 = self
            .tile_h
            .trim()
            .parse()
            .map_err(|_| "invalid tile_h".to_string())?;
        let unit_scale: u32 = self
            .unit_scale
            .trim()
            .parse()
            .map_err(|_| "invalid unit_scale".to_string())?;

        let card = conjure_core::StyleCard {
            id: self.id.trim().to_string(),
            name: self.name.trim().to_string(),
            grid: conjure_core::Grid {
                tile_size: conjure_core::Dimensions {
                    w: tile_w,
                    h: tile_h,
                },
                unit_scale,
            },
            style: conjure_core::style::Style {
                outline: self.outline,
                outline_color: self.outline_color.trim().to_string(),
                shading: self.shading,
                proportions: self.proportions.trim().to_string(),
                era: self.era.trim().to_string(),
                theme: self.theme.trim().to_string(),
                notes: non_empty(&self.notes),
            },
            palette: self
                .palette
                .iter()
                .map(|s| conjure_core::PaletteColor {
                    name: s.name.trim().to_string(),
                    hex: s.hex.trim().to_string(),
                })
                .collect(),
            swaps: self
                .swaps
                .iter()
                .map(|sw| {
                    (
                        sw.name.clone(),
                        sw.palette
                            .iter()
                            .map(|s| conjure_core::PaletteColor {
                                name: s.name.trim().to_string(),
                                hex: s.hex.trim().to_string(),
                            })
                            .collect(),
                    )
                })
                .collect(),
        };
        card.validate().map_err(|e| e.to_string())?;
        Ok(card)
    }
}
