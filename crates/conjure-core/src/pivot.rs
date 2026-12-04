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

    pub fn validate(&self, _width: u32, _height: u32) -> Result<(), String> {
        Err("not implemented: Pivot::validate".to_string())
    }
}

impl PivotPreset {
    pub fn parse(_s: &str) -> Option<Self> {
        None
    }

    pub fn as_str(self) -> &'static str {
        ""
    }

    pub fn resolve(self, _width: u32, _height: u32) -> Pivot {
        Pivot::ZERO
    }
}

pub fn parse_pivot_spec(_spec: &str, _width: u32, _height: u32) -> Result<Pivot, String> {
    Err("not implemented: parse_pivot_spec".to_string())
}
