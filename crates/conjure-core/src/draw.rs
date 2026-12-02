use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum DrawOp {
    Fill {
        color: u8,
    },
    Rect {
        x: i32,
        y: i32,
        w: u32,
        h: u32,
        color: u8,
        #[serde(default = "default_true")]
        filled: bool,
    },
    Ellipse {
        cx: i32,
        cy: i32,
        rx: u32,
        ry: u32,
        color: u8,
        #[serde(default = "default_true")]
        filled: bool,
    },
    Line {
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        color: u8,
    },
    Polygon {
        points: Vec<[i32; 2]>,
        color: u8,
    },
    FloodFill {
        x: i32,
        y: i32,
        color: u8,
    },
    Pixel {
        x: i32,
        y: i32,
        color: u8,
    },
    Patch {
        x: i32,
        y: i32,
        rows: Vec<String>,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawCanvas {
    #[serde(default)]
    pub ops: Vec<DrawOp>,
    #[serde(default)]
    pub mirror_x: bool,
    #[serde(default)]
    pub mirror_y: bool,
    #[serde(default)]
    pub auto_outline: bool,
    #[serde(default)]
    pub auto_shade: bool,
    #[serde(default)]
    pub overlay: Vec<DrawOp>,
}
