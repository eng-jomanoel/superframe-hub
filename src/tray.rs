use crate::config::TrayIconStyle;
use tray_icon::Icon;

/// Pure-Rust 32x32 RGBA pixel canvas for crisp Windows system tray icons.
pub struct Canvas {
    w: usize,
    h: usize,
    data: Vec<u8>,
}

impl Canvas {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            data: vec![0u8; w * h * 4],
        }
    }

    fn blend_px(&mut self, x: i32, y: i32, r: u8, g: u8, b: u8, a: u8) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || a == 0 {
            return;
        }
        let idx = (y as usize * self.w + x as usize) * 4;
        let sa = a as f32 / 255.0;
        let da = self.data[idx + 3] as f32 / 255.0;
        let out_a = sa + da * (1.0 - sa);
        if out_a <= 0.0 {
            return;
        }
        for (c_idx, src) in [(0, r), (1, g), (2, b)] {
            let dst = self.data[idx + c_idx] as f32;
            let blended = (src as f32 * sa + dst * da * (1.0 - sa)) / out_a;
            self.data[idx + c_idx] = blended.round().clamp(0.0, 255.0) as u8;
        }
        self.data[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
    }

    fn fill_round_rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, rad: f32, color: [u8; 4]) {
        for y in 0..self.h as i32 {
            for x in 0..self.w as i32 {
                let px = x as f32 + 0.5;
                let py = y as f32 + 0.5;
                let cx = px.clamp(x0 + rad, x1 - rad);
                let cy = py.clamp(y0 + rad, y1 - rad);
                let dist = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - rad;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let a = (color[3] as f32 * cov).round() as u8;
                    self.blend_px(x, y, color[0], color[1], color[2], a);
                }
            }
        }
    }

    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: [u8; 4]) {
        for yy in y..(y + h) {
            for xx in x..(x + w) {
                self.blend_px(xx, yy, color[0], color[1], color[2], color[3]);
            }
        }
    }

    fn stroke_round_rect(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        rad: f32,
        thickness: f32,
        color: [u8; 4],
    ) {
        let half = thickness * 0.5;
        for y in 0..self.h as i32 {
            for x in 0..self.w as i32 {
                let px = x as f32 + 0.5;
                let py = y as f32 + 0.5;
                let cx = px.clamp(x0 + rad, x1 - rad);
                let cy = py.clamp(y0 + rad, y1 - rad);
                let sdf = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - rad;
                let ring = sdf.abs() - half;
                let cov = (0.5 - ring).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let a = (color[3] as f32 * cov).round() as u8;
                    self.blend_px(x, y, color[0], color[1], color[2], a);
                }
            }
        }
    }

    fn draw_glyph(&mut self, ch: char, x: i32, y: i32, scale: i32, color: [u8; 4]) {
        let rows = glyph_5x7(ch);
        for (ry, row) in rows.iter().enumerate() {
            for rx in 0..5 {
                if (row >> (4 - rx)) & 1 != 0 {
                    self.fill_rect(
                        x + rx * scale,
                        y + ry as i32 * scale,
                        scale,
                        scale,
                        color,
                    );
                }
            }
        }
    }

    fn draw_text_centered(&mut self, text: &str, cy: i32, scale: i32, color: [u8; 4]) {
        let chars: Vec<char> = text.chars().collect();
        if chars.is_empty() {
            return;
        }
        let spacing = scale;
        let total_w = (chars.len() as i32) * (5 * scale) + (chars.len() as i32 - 1) * spacing;
        let mut x = (self.w as i32 - total_w) / 2;
        let y = cy - (7 * scale) / 2;
        for ch in chars {
            self.draw_glyph(ch, x, y, scale, color);
            x += 5 * scale + spacing;
        }
    }

    fn draw_bolt(&mut self, ox: i32, oy: i32, color: [u8; 4]) {
        // Crisp 7x11 lightning bolt pixel mask
        let mask: [&str; 11] = [
            "   ### ",
            "  ###  ",
            " ###   ",
            "###### ",
            " ######",
            "   ### ",
            "  ###  ",
            " ###   ",
            "##     ",
            "#      ",
            "       ",
        ];
        for (ry, line) in mask.iter().enumerate() {
            for (rx, c) in line.chars().enumerate() {
                if c == '#' {
                    self.blend_px(ox + rx as i32, oy + ry as i32, color[0], color[1], color[2], color[3]);
                }
            }
        }
    }

    fn into_icon(self) -> Result<Icon, String> {
        Icon::from_rgba(self.data, self.w as u32, self.h as u32).map_err(|e| e.to_string())
    }
}

/// Bold, high-contrast 5x7 bitmap font for tray numbers & status indicators.
fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch {
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        'z' => [0b00000, 0b00000, 0b11111, 0b00010, 0b00100, 0b01000, 0b11111],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        _ => [0; 7],
    }
}

fn battery_color(percent: u8, charging: bool) -> [u8; 4] {
    if charging {
        [34, 211, 238, 255] // Cyan
    } else if percent <= 20 {
        [239, 68, 68, 255] // Red
    } else if percent <= 40 {
        [245, 158, 11, 255] // Amber
    } else {
        [16, 185, 129, 255] // Emerald
    }
}

/// Generate raw 32x32 RGBA bytes for the main app icon.
pub fn build_app_icon_rgba() -> Vec<u8> {
    let mut c = Canvas::new(32, 32);
    c.fill_round_rect(1.0, 1.0, 31.0, 31.0, 8.0, [11, 16, 28, 255]);
    c.stroke_round_rect(1.5, 1.5, 30.5, 30.5, 8.0, 2.0, [34, 211, 238, 230]);
    c.draw_text_centered("SF", 16, 2, [240, 249, 255, 255]);
    c.data
}

/// Generate the main app icon (used for fallback tray icon).
pub fn build_app_icon() -> Result<Icon, String> {
    Icon::from_rgba(build_app_icon_rgba(), 32, 32).map_err(|e| e.to_string())
}

/// Generate a live 32x32 dynamic system tray icon reflecting battery state.
pub fn build_battery_icon(
    percent: Option<u8>,
    charging: bool,
    sleeping: bool,
    style: TrayIconStyle,
) -> Result<Icon, String> {
    let mut c = Canvas::new(32, 32);

    // Dark high-contrast rounded badge background
    c.fill_round_rect(0.5, 0.5, 31.5, 31.5, 7.0, [10, 14, 24, 245]);

    match (percent, sleeping) {
        (None, _) => {
            c.stroke_round_rect(1.5, 1.5, 30.5, 30.5, 6.5, 1.8, [100, 116, 139, 220]);
            c.draw_text_centered("--", 16, 2, [148, 163, 184, 255]);
        }
        (Some(_), true) => {
            c.stroke_round_rect(1.5, 1.5, 30.5, 30.5, 6.5, 1.8, [99, 102, 241, 220]);
            c.draw_text_centered("zZ", 16, 2, [199, 210, 254, 255]);
        }
        (Some(pct), false) => {
            let accent = battery_color(pct, charging);
            match style {
                TrayIconStyle::NumberBadge => {
                    c.stroke_round_rect(1.5, 1.5, 30.5, 30.5, 6.5, 1.8, accent);
                    if pct >= 100 {
                        // Draw compact "100" cleanly using tight pixel spacing
                        let x_start = 4;
                        let y_start = 8;
                        // '1' (3px wide)
                        c.fill_rect(x_start + 1, y_start, 2, 13, [255, 255, 255, 255]);
                        c.fill_rect(x_start, y_start + 2, 2, 2, [255, 255, 255, 255]);
                        // '0'
                        draw_narrow_zero(&mut c, x_start + 6, y_start, [255, 255, 255, 255]);
                        // '0'
                        draw_narrow_zero(&mut c, x_start + 16, y_start, [255, 255, 255, 255]);
                    } else {
                        let txt = format!("{pct}");
                        c.draw_text_centered(&txt, 14, 2, [255, 255, 255, 255]);
                    }
                    // Bottom progress bar strip
                    let bar_w = ((pct as f32 / 100.0) * 22.0).round().clamp(2.0, 22.0) as i32;
                    c.fill_rect(5, 25, 22, 3, [30, 41, 59, 255]);
                    c.fill_rect(5, 25, bar_w, 3, accent);
                    if charging {
                        c.draw_bolt(24, 1, [250, 204, 21, 255]);
                    }
                }
                TrayIconStyle::BatteryBar => {
                    // Horizontal battery outline centered inside the dark badge
                    c.stroke_round_rect(3.5, 8.5, 25.5, 23.5, 3.0, 2.0, [226, 232, 240, 255]);
                    c.fill_round_rect(26.0, 12.5, 29.0, 19.5, 1.0, [226, 232, 240, 255]);
                    let fill_w = ((pct as f32 / 100.0) * 18.0).round().clamp(2.0, 18.0) as i32;
                    c.fill_rect(6, 11, fill_w, 10, accent);
                    if charging {
                        c.draw_bolt(11, 10, [250, 204, 21, 255]);
                    }
                }
            }
        }
    }

    c.into_icon()
}

fn draw_narrow_zero(c: &mut Canvas, x: i32, y: i32, color: [u8; 4]) {
    // Crisp 8x13 '0'
    c.fill_rect(x + 1, y, 6, 2, color);
    c.fill_rect(x + 1, y + 11, 6, 2, color);
    c.fill_rect(x, y + 1, 2, 11, color);
    c.fill_rect(x + 6, y + 1, 2, 11, color);
}
