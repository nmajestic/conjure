#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Pivot {
    pub x: u32,
    pub y: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PivotPreset {
    TopLeft,
    Center,
    BottomCenter,
}

impl Pivot {
    pub const ZERO: Self = Self { x: 0, y: 0 };

    pub fn validate(&self, width: u32, height: u32) -> Result<(), String> {
        if width == 0 || height == 0 {
            return Err(format!(
                "invalid asset dimensions {width}x{height} for pivot"
            ));
        }
        if self.x > width || self.y > height {
            return Err(format!(
                "pivot ({}, {}) out of bounds for {width}x{height} asset (valid: 0..={width}, 0..={height})",
                self.x, self.y
            ));
        }
        Ok(())
    }
}

impl PivotPreset {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "top-left" => Some(Self::TopLeft),
            "center" => Some(Self::Center),
            "bottom-center" => Some(Self::BottomCenter),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::TopLeft => "top-left",
            Self::Center => "center",
            Self::BottomCenter => "bottom-center",
        }
    }

    pub fn resolve(self, width: u32, height: u32) -> Pivot {
        match self {
            Self::TopLeft => Pivot { x: 0, y: 0 },
            Self::Center => Pivot {
                x: width / 2,
                y: height / 2,
            },
            Self::BottomCenter => Pivot {
                x: width / 2,
                y: height,
            },
        }
    }
}

pub fn parse_pivot_spec(spec: &str, width: u32, height: u32) -> Result<Pivot, String> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Err("pivot cannot be empty (expected x,y or top-left|center|bottom-center)".into());
    }
    if let Some(preset) = PivotPreset::parse(trimmed) {
        let pivot = preset.resolve(width, height);
        pivot.validate(width, height)?;
        return Ok(pivot);
    }
    let Some((raw_x, raw_y)) = trimmed.split_once(',') else {
        return Err(format!(
            "invalid pivot '{trimmed}' (expected x,y or top-left|center|bottom-center)"
        ));
    };
    if raw_y.contains(',') {
        return Err(format!(
            "invalid pivot '{trimmed}' (expected x,y or top-left|center|bottom-center)"
        ));
    }
    let x: u32 = raw_x.trim().parse().map_err(|_| {
        format!("invalid pivot x coordinate in '{trimmed}' (expected non-negative integer)")
    })?;
    let y: u32 = raw_y.trim().parse().map_err(|_| {
        format!("invalid pivot y coordinate in '{trimmed}' (expected non-negative integer)")
    })?;
    let pivot = Pivot { x, y };
    pivot.validate(width, height)?;
    Ok(pivot)
}
