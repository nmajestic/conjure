use serde::{Deserialize, Serialize};

use crate::compact::ErrorCollector;
use crate::style::{Dimensions, Outline, Shading, StyleCard, parse_hex_rgb};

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

fn decode_patch_char(ch: char) -> Option<u8> {
    match ch {
        '0'..='9' => Some(ch as u8 - b'0'),
        'a'..='v' => Some(10 + (ch as u8 - b'a')),
        _ => None,
    }
}

fn validate_color(
    color: u8,
    palette_len: usize,
    op_idx: usize,
    layer: &str,
    prefix: &str,
    errors: &mut ErrorCollector,
) {
    if usize::from(color) >= palette_len {
        errors.push(format!(
            "{prefix}{layer}[{op_idx}]: color index {color} out of range (palette has {palette_len} colors)"
        ));
    }
}

fn validate_ops(
    ops: &[DrawOp],
    palette_len: usize,
    layer: &str,
    prefix: &str,
    errors: &mut ErrorCollector,
) {
    for (i, op) in ops.iter().enumerate() {
        match op {
            DrawOp::Fill { color }
            | DrawOp::Rect { color, .. }
            | DrawOp::Ellipse { color, .. }
            | DrawOp::Line { color, .. }
            | DrawOp::FloodFill { color, .. }
            | DrawOp::Pixel { color, .. } => {
                validate_color(*color, palette_len, i, layer, prefix, errors);
            }
            DrawOp::Polygon { points, color } => {
                validate_color(*color, palette_len, i, layer, prefix, errors);
                if points.len() < 3 {
                    errors.push(format!(
                        "{prefix}{layer}[{i}]: polygon must have at least 3 points, got {}",
                        points.len()
                    ));
                }
            }
            DrawOp::Patch { rows, .. } => {
                for (r, row) in rows.iter().enumerate() {
                    for (c, ch) in row.chars().enumerate() {
                        if ch == '.' {
                            continue;
                        }
                        match decode_patch_char(ch) {
                            Some(idx) => {
                                if usize::from(idx) >= palette_len {
                                    errors.push(format!(
                                        "{prefix}{layer}[{i}]: patch ({r}, {c}) color index {idx} out of range (palette has {palette_len} colors)"
                                    ));
                                }
                            }
                            None => {
                                errors.push(format!(
                                    "{prefix}{layer}[{i}]: patch ({r}, {c}) invalid character '{ch}'"
                                ));
                            }
                        }
                    }
                }
            }
        }
    }
}

pub(crate) fn validate_canvas(
    canvas: &DrawCanvas,
    palette_len: usize,
    subject: &str,
    prefix: &str,
    errors: &mut ErrorCollector,
) {
    if canvas.ops.is_empty() && canvas.overlay.is_empty() {
        errors.push(format!("{prefix}{subject} has no draw ops"));
        return;
    }
    validate_ops(&canvas.ops, palette_len, "ops", prefix, errors);
    validate_ops(&canvas.overlay, palette_len, "overlay", prefix, errors);
}

fn set_px(buf: &mut [u8], w: i64, h: i64, x: i64, y: i64, color: u8) {
    if x >= 0 && x < w && y >= 0 && y < h {
        buf[(y * w + x) as usize] = color;
    }
}

fn get_px(buf: &[u8], w: i64, h: i64, x: i64, y: i64) -> Option<u8> {
    if x >= 0 && x < w && y >= 0 && y < h {
        Some(buf[(y * w + x) as usize])
    } else {
        None
    }
}

const CS_INSIDE: u8 = 0;
const CS_LEFT: u8 = 1;
const CS_RIGHT: u8 = 2;
const CS_BOTTOM: u8 = 4;
const CS_TOP: u8 = 8;

fn outcode(x: i64, y: i64, x_max: i64, y_max: i64) -> u8 {
    let mut code = CS_INSIDE;
    if x < 0 {
        code |= CS_LEFT;
    } else if x > x_max {
        code |= CS_RIGHT;
    }
    if y < 0 {
        code |= CS_TOP;
    } else if y > y_max {
        code |= CS_BOTTOM;
    }
    code
}

fn clip_line(
    mut x0: i64,
    mut y0: i64,
    mut x1: i64,
    mut y1: i64,
    w: i64,
    h: i64,
) -> Option<(i64, i64, i64, i64)> {
    let x_max = w - 1;
    let y_max = h - 1;
    if x_max < 0 || y_max < 0 {
        return None;
    }
    let mut code0 = outcode(x0, y0, x_max, y_max);
    let mut code1 = outcode(x1, y1, x_max, y_max);

    loop {
        if (code0 | code1) == 0 {
            return Some((x0, y0, x1, y1));
        }
        if (code0 & code1) != 0 {
            return None;
        }
        let code_out = if code0 != 0 { code0 } else { code1 };
        let dx = x1 - x0;
        let dy = y1 - y0;
        let (nx, ny) = if (code_out & CS_BOTTOM) != 0 {
            let x = if dy != 0 {
                x0 + (i128::from(dx) * i128::from(y_max - y0) / i128::from(dy)) as i64
            } else {
                x0
            };
            (x, y_max)
        } else if (code_out & CS_TOP) != 0 {
            let x = if dy != 0 {
                x0 + (i128::from(dx) * i128::from(-y0) / i128::from(dy)) as i64
            } else {
                x0
            };
            (x, 0)
        } else if (code_out & CS_RIGHT) != 0 {
            let y = if dx != 0 {
                y0 + (i128::from(dy) * i128::from(x_max - x0) / i128::from(dx)) as i64
            } else {
                y0
            };
            (x_max, y)
        } else {
            let y = if dx != 0 {
                y0 + (i128::from(dy) * i128::from(-x0) / i128::from(dx)) as i64
            } else {
                y0
            };
            (0, y)
        };

        if code_out == code0 {
            x0 = nx;
            y0 = ny;
            code0 = outcode(x0, y0, x_max, y_max);
        } else {
            x1 = nx;
            y1 = ny;
            code1 = outcode(x1, y1, x_max, y_max);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_line(buf: &mut [u8], w: i64, h: i64, x0: i64, y0: i64, x1: i64, y1: i64, color: u8) {
    let Some((mut x0, mut y0, x1, y1)) = clip_line(x0, y0, x1, y1, w, h) else {
        return;
    };
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        set_px(buf, w, h, x0, y0, color);
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_rect(
    buf: &mut [u8],
    w: i64,
    h: i64,
    x: i64,
    y: i64,
    rw: i64,
    rh: i64,
    color: u8,
    filled: bool,
) {
    if rw <= 0 || rh <= 0 {
        return;
    }
    let x1 = x + rw - 1;
    let y1 = y + rh - 1;
    if filled {
        let cx0 = x.max(0);
        let cy0 = y.max(0);
        let cx1 = x1.min(w - 1);
        let cy1 = y1.min(h - 1);
        for py in cy0..=cy1 {
            for px in cx0..=cx1 {
                buf[(py * w + px) as usize] = color;
            }
        }
    } else {
        draw_line(buf, w, h, x, y, x1, y, color);
        draw_line(buf, w, h, x, y1, x1, y1, color);
        draw_line(buf, w, h, x, y, x, y1, color);
        draw_line(buf, w, h, x1, y, x1, y1, color);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_ellipse(
    buf: &mut [u8],
    w: i64,
    h: i64,
    cx: i64,
    cy: i64,
    rx: i64,
    ry: i64,
    color: u8,
    filled: bool,
) {
    if rx == 0 && ry == 0 {
        set_px(buf, w, h, cx, cy, color);
        return;
    }
    if rx == 0 {
        draw_line(buf, w, h, cx, cy - ry, cx, cy + ry, color);
        return;
    }
    if ry == 0 {
        draw_line(buf, w, h, cx - rx, cy, cx + rx, cy, color);
        return;
    }
    let rx_u = u128::from(rx as u64);
    let ry_u = u128::from(ry as u64);
    let rx2 = rx_u * rx_u;
    let ry2 = ry_u * ry_u;
    let rhs = rx2 * ry2;
    let y_min = (cy - ry).max(0);
    let y_max = (cy + ry).min(h - 1);
    let x_min = (cx - rx).max(0);
    let x_max = (cx + rx).min(w - 1);

    let inside = |px: i64, py: i64| -> bool {
        let dx = u128::from(px.abs_diff(cx));
        let dy = u128::from(py.abs_diff(cy));
        if dx > rx_u || dy > ry_u {
            return false;
        }
        let term_x = (dx * dx) * ry2;
        let term_y = (dy * dy) * rx2;
        term_x <= rhs - term_y
    };

    for py in y_min..=y_max {
        for px in x_min..=x_max {
            if !inside(px, py) {
                continue;
            }
            if filled
                || !inside(px - 1, py)
                || !inside(px + 1, py)
                || !inside(px, py - 1)
                || !inside(px, py + 1)
            {
                buf[(py * w + px) as usize] = color;
            }
        }
    }
}

fn draw_polygon(buf: &mut [u8], w: i64, h: i64, points: &[[i32; 2]], color: u8) {
    if points.len() < 3 {
        return;
    }
    let mut y_min = i64::MAX;
    let mut y_max = i64::MIN;
    for p in points {
        let py = i64::from(p[1]);
        y_min = y_min.min(py);
        y_max = y_max.max(py);
    }
    let cy_min = y_min.max(0);
    let cy_max = y_max.min(h - 1);
    let mut xs = Vec::with_capacity(points.len());

    for y in cy_min..=cy_max {
        xs.clear();
        for i in 0..points.len() {
            let p0 = points[i];
            let p1 = points[(i + 1) % points.len()];
            let x0 = i64::from(p0[0]);
            let y0 = i64::from(p0[1]);
            let x1 = i64::from(p1[0]);
            let y1 = i64::from(p1[1]);
            if (y0 <= y && y1 > y) || (y1 <= y && y0 > y) {
                let x_int =
                    x0 + (i128::from(y - y0) * i128::from(x1 - x0) / i128::from(y1 - y0)) as i64;
                xs.push(x_int);
            }
        }
        xs.sort_unstable();
        for pair in xs.as_chunks::<2>().0 {
            let sx = pair[0].max(0);
            let ex = pair[1].min(w - 1);
            for px in sx..=ex {
                buf[(y * w + px) as usize] = color;
            }
        }
    }
}

fn flood_fill(buf: &mut [u8], w: i64, h: i64, x: i64, y: i64, color: u8) {
    let Some(target) = get_px(buf, w, h, x, y) else {
        return;
    };
    if target == color {
        return;
    }
    buf[(y * w + x) as usize] = color;
    let mut stack = vec![(x, y)];
    while let Some((cx, cy)) = stack.pop() {
        let neighbors = [
            (cx > 0).then_some((cx - 1, cy)),
            (cx + 1 < w).then_some((cx + 1, cy)),
            (cy > 0).then_some((cx, cy - 1)),
            (cy + 1 < h).then_some((cx, cy + 1)),
        ];
        for (nx, ny) in neighbors.into_iter().flatten() {
            let idx = (ny * w + nx) as usize;
            if buf[idx] == target {
                buf[idx] = color;
                stack.push((nx, ny));
            }
        }
    }
}

fn apply_ops(buf: &mut [u8], w: i64, h: i64, ops: &[DrawOp]) {
    for op in ops {
        match op {
            DrawOp::Fill { color } => buf.fill(*color),
            DrawOp::Rect {
                x,
                y,
                w: rw,
                h: rh,
                color,
                filled,
            } => draw_rect(
                buf,
                w,
                h,
                i64::from(*x),
                i64::from(*y),
                i64::from(*rw),
                i64::from(*rh),
                *color,
                *filled,
            ),
            DrawOp::Ellipse {
                cx,
                cy,
                rx,
                ry,
                color,
                filled,
            } => draw_ellipse(
                buf,
                w,
                h,
                i64::from(*cx),
                i64::from(*cy),
                i64::from(*rx),
                i64::from(*ry),
                *color,
                *filled,
            ),
            DrawOp::Line {
                x0,
                y0,
                x1,
                y1,
                color,
            } => draw_line(
                buf,
                w,
                h,
                i64::from(*x0),
                i64::from(*y0),
                i64::from(*x1),
                i64::from(*y1),
                *color,
            ),
            DrawOp::Polygon { points, color } => draw_polygon(buf, w, h, points, *color),
            DrawOp::FloodFill { x, y, color } => {
                flood_fill(buf, w, h, i64::from(*x), i64::from(*y), *color);
            }
            DrawOp::Pixel { x, y, color } => {
                set_px(buf, w, h, i64::from(*x), i64::from(*y), *color);
            }
            DrawOp::Patch { x, y, rows } => {
                let bx = i64::from(*x);
                let by = i64::from(*y);
                for (dy, row) in rows.iter().enumerate() {
                    for (dx, ch) in row.chars().enumerate() {
                        if ch == '.' {
                            continue;
                        }
                        if let Some(color) = decode_patch_char(ch) {
                            set_px(buf, w, h, bx + dx as i64, by + dy as i64, color);
                        }
                    }
                }
            }
        }
    }
}

fn luminance(r: u8, g: u8, b: u8) -> u32 {
    299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b)
}

fn darker_palette_index(card: &StyleCard, color: u8) -> u8 {
    let Some(cur_hex) = card.palette.get(usize::from(color)).map(|c| c.hex.as_str()) else {
        return color;
    };
    let Ok([cr, cg, cb]) = parse_hex_rgb(cur_hex) else {
        return color;
    };
    let cur_lum = luminance(cr, cg, cb);
    let mut best: Option<(u32, u8)> = None;
    for (idx, entry) in card.palette.iter().enumerate().skip(1) {
        let Ok([r, g, b]) = parse_hex_rgb(&entry.hex) else {
            continue;
        };
        let lum = luminance(r, g, b);
        if lum < cur_lum {
            match best {
                Some((best_lum, _)) if lum <= best_lum => {}
                _ => best = Some((lum, idx as u8)),
            }
        }
    }
    best.map_or(color, |(_, idx)| idx)
}

fn resolve_outline_index(card: &StyleCard) -> u8 {
    if let Ok(target_rgb) = parse_hex_rgb(&card.style.outline_color) {
        for (idx, entry) in card.palette.iter().enumerate().skip(1) {
            if parse_hex_rgb(&entry.hex).ok() == Some(target_rgb) {
                return idx as u8;
            }
        }
    }
    let mut darkest: Option<(u32, u8)> = None;
    for (idx, entry) in card.palette.iter().enumerate().skip(1) {
        let Ok([r, g, b]) = parse_hex_rgb(&entry.hex) else {
            continue;
        };
        let lum = luminance(r, g, b);
        match darkest {
            Some((d_lum, _)) if lum >= d_lum => {}
            _ => darkest = Some((lum, idx as u8)),
        }
    }
    darkest.map_or(1, |(_, idx)| idx)
}

fn apply_outline_pass(buf: &mut [u8], w: usize, h: usize, outline_idx: u8, eight_connected: bool) {
    let orig = buf.to_vec();
    let has_opaque = |x: isize, y: isize| -> bool {
        if x < 0 || y < 0 || x >= w as isize || y >= h as isize {
            return false;
        }
        orig[y as usize * w + x as usize] != 0
    };

    for y in 0..h {
        for x in 0..w {
            if orig[y * w + x] != 0 {
                continue;
            }
            let ix = x as isize;
            let iy = y as isize;
            let mut hit = has_opaque(ix - 1, iy)
                || has_opaque(ix + 1, iy)
                || has_opaque(ix, iy - 1)
                || has_opaque(ix, iy + 1);
            if !hit && eight_connected {
                hit = has_opaque(ix - 1, iy - 1)
                    || has_opaque(ix + 1, iy - 1)
                    || has_opaque(ix - 1, iy + 1)
                    || has_opaque(ix + 1, iy + 1);
            }
            if hit {
                buf[y * w + x] = outline_idx;
            }
        }
    }
}

pub(crate) fn rasterize_canvas(canvas: &DrawCanvas, size: Dimensions, card: &StyleCard) -> Vec<u8> {
    let w = size.w as usize;
    let h = size.h as usize;
    let mut buf = vec![0u8; w * h];
    if w == 0 || h == 0 {
        return buf;
    }
    let wi = w as i64;
    let hi = h as i64;

    apply_ops(&mut buf, wi, hi, &canvas.ops);

    if canvas.mirror_x {
        for y in 0..h {
            for x in 0..(w / 2) {
                let rx = w - 1 - x;
                let left = buf[y * w + x];
                let right = buf[y * w + rx];
                if left != 0 {
                    buf[y * w + rx] = left;
                } else if right != 0 {
                    buf[y * w + x] = right;
                }
            }
        }
    }

    if canvas.mirror_y {
        for y in 0..(h / 2) {
            let by = h - 1 - y;
            for x in 0..w {
                let top = buf[y * w + x];
                let bot = buf[by * w + x];
                if top != 0 {
                    buf[by * w + x] = top;
                } else if bot != 0 {
                    buf[y * w + x] = bot;
                }
            }
        }
    }

    if canvas.auto_shade && card.style.shading != Shading::Flat {
        let mut shade_lut = [0u8; 256];
        for (i, slot) in shade_lut
            .iter_mut()
            .enumerate()
            .take(card.palette.len().min(256))
        {
            *slot = darker_palette_index(card, i as u8);
        }
        let orig = buf.clone();
        for y in 0..h {
            for x in 0..w {
                let c = orig[y * w + x];
                if c == 0 {
                    continue;
                }
                let right_empty = x + 1 >= w || orig[y * w + x + 1] == 0;
                let down_empty = y + 1 >= h || orig[(y + 1) * w + x] == 0;
                if (right_empty || down_empty)
                    && (card.style.shading == Shading::TwoTone || (x + y) % 2 == 0)
                {
                    buf[y * w + x] = shade_lut[usize::from(c)];
                }
            }
        }
    }

    if canvas.auto_outline && card.style.outline != Outline::None {
        let outline_idx = resolve_outline_index(card);
        match card.style.outline {
            Outline::None => {}
            Outline::One => apply_outline_pass(&mut buf, w, h, outline_idx, false),
            Outline::Two => {
                apply_outline_pass(&mut buf, w, h, outline_idx, false);
                apply_outline_pass(&mut buf, w, h, outline_idx, false);
            }
            Outline::Heavy => apply_outline_pass(&mut buf, w, h, outline_idx, true),
        }
    }

    apply_ops(&mut buf, wi, hi, &canvas.overlay);

    buf
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{Grid, PaletteColor, Style};

    #[test]
    fn extreme_coordinates_do_not_overflow_or_panic() {
        let card = StyleCard {
            id: "c".to_string(),
            name: "c".to_string(),
            palette: vec![
                PaletteColor {
                    name: "t".to_string(),
                    hex: "#00000000".to_string(),
                },
                PaletteColor {
                    name: "a".to_string(),
                    hex: "#ffffff".to_string(),
                },
            ],
            grid: Grid {
                tile_size: Dimensions { w: 8, h: 8 },
                unit_scale: 1,
            },
            style: Style {
                outline: Outline::None,
                outline_color: "#000000".to_string(),
                shading: Shading::Flat,
                proportions: "1:1".to_string(),
                era: "modern".to_string(),
                theme: "pixel".to_string(),
                notes: None,
            },
            swaps: Default::default(),
        };
        let canvas = DrawCanvas {
            ops: vec![
                DrawOp::Ellipse {
                    cx: 4,
                    cy: 4,
                    rx: u32::MAX,
                    ry: u32::MAX,
                    color: 1,
                    filled: true,
                },
                DrawOp::Line {
                    x0: i32::MIN,
                    y0: i32::MIN,
                    x1: i32::MAX,
                    y1: i32::MAX,
                    color: 1,
                },
                DrawOp::Polygon {
                    points: vec![[i32::MIN, i32::MIN], [i32::MAX, 0], [0, i32::MAX]],
                    color: 1,
                },
            ],
            mirror_x: false,
            mirror_y: false,
            auto_outline: false,
            auto_shade: false,
            overlay: Vec::new(),
        };
        let out = rasterize_canvas(&canvas, Dimensions { w: 8, h: 8 }, &card);
        assert_eq!(out.len(), 64);
    }
}
