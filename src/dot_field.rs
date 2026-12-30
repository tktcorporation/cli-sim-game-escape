//! 1点ごとに色を持てる点描の面。
//!
//! `Canvas` + `Marker::Braille` は1セルに前景色を1つしか持てない。弾と敵が
//! 同じセルに重なると片方の色に塗り潰され、光の濃淡もセル単位の四角い段に
//! なる。さらに1点動くだけでセルのDOMが書き換わり、ブラウザは画面全体を
//! 塗り直す。毎フレーム動く戦場には、どちらも向かない。
//!
//! `DotField` は点の並びをこちらで持ち、出口だけを環境で変える。
//!
//! - ブラウザ: 端末グリッドの**背面**に敷いた1枚の canvas へ点を渡す
//!   (`window.__paintDotField`、描画は index.html)。文字とクリック判定は
//!   これまでどおり前面の `<pre>` が持つ。canvas は `pointer-events: none`
//!   かつ `<pre>` より後ろなので、`elementFromPoint` によるセル特定に
//!   影響しない。
//! - それ以外 (テスト・文字 dump): 同じ点を Braille に落としてバッファへ書く。

use ratzilla::ratatui::layout::Rect;
use ratzilla::ratatui::Frame;

/// 光の強さ。各成分 0.0〜1.0。加算で重ねるため途中では 1.0 を超えてよい。
pub type Rgb = [f32; 3];

pub fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// 1セルを何点で描くか。ブラウザではセルがほぼ 11×22px なので、3×6 で点が
/// ほぼ正方形になる。Braille は字形が 2×4 と決まっている。
#[cfg(target_arch = "wasm32")]
const DOTS_PER_CELL: (usize, usize) = (3, 6);
#[cfg(not(target_arch = "wasm32"))]
const DOTS_PER_CELL: (usize, usize) = (2, 4);

pub struct DotField {
    width: usize,
    height: usize,
    dots: Vec<Rgb>,
}

impl DotField {
    pub fn for_area(area: Rect) -> Self {
        let width = area.width as usize * DOTS_PER_CELL.0;
        let height = area.height as usize * DOTS_PER_CELL.1;
        Self { width, height, dots: vec![[0.0; 3]; width * height] }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height)
            .then(|| y as usize * self.width + x as usize)
    }

    /// 1点を塗り替える。後ろにあった光は残らない。
    pub fn set(&mut self, x: i32, y: i32, color: Rgb) {
        if let Some(i) = self.index(x, y) {
            self.dots[i] = color;
        }
    }

    /// 今の色。面の外は暗闇。
    pub fn get(&self, x: i32, y: i32) -> Rgb {
        self.index(x, y).map_or([0.0; 3], |i| self.dots[i])
    }

    /// 光を足す。重なるほど明るくなる。
    pub fn add(&mut self, x: i32, y: i32, color: Rgb, strength: f32) {
        if let Some(i) = self.index(x, y) {
            for (dot, c) in self.dots[i].iter_mut().zip(color) {
                *dot += c * strength;
            }
        }
    }

    /// 物で覆う。後ろの光は `opacity` のぶんだけ隠れる。
    pub fn cover(&mut self, x: i32, y: i32, color: Rgb, opacity: f32) {
        if let Some(i) = self.index(x, y) {
            self.dots[i] = mix(self.dots[i], color, opacity);
        }
    }

    /// 中心が一番明るく、`radius` 点先で消える光。
    pub fn glow(&mut self, cx: f32, cy: f32, radius: f32, color: Rgb, strength: f32) {
        let reach = radius.ceil() as i32;
        let (ix, iy) = (cx.round() as i32, cy.round() as i32);
        let (x0, x1) = ((ix - reach).max(0), (ix + reach + 1).min(self.width as i32));
        let (y0, y1) = ((iy - reach).max(0), (iy + reach + 1).min(self.height as i32));
        if x0 >= x1 {
            return;
        }
        let edge = radius * radius;
        for y in y0..y1 {
            let dy = (y as f32 - cy).powi(2);
            let row = y as usize * self.width;
            for (x, dot) in (x0..x1).zip(&mut self.dots[row + x0 as usize..row + x1 as usize]) {
                let d2 = (x as f32 - cx).powi(2) + dy;
                if d2 < edge {
                    let k = strength * (1.0 - d2.sqrt() / radius).powi(2);
                    dot.iter_mut().zip(color).for_each(|(v, c)| *v += c * k);
                }
            }
        }
    }

    /// 横1列をまとめて書く。毎フレーム全面を塗る下地に使う。
    pub fn row_mut(&mut self, y: usize) -> &mut [Rgb] {
        &mut self.dots[y * self.width..(y + 1) * self.width]
    }

    /// 面全体を暗くする。前面に選択肢を出す間、背景へ下がらせる。
    pub fn dim(&mut self, keep: f32) {
        for c in self.dots.iter_mut().flatten() {
            *c *= keep;
        }
    }

    #[cfg(test)]
    pub fn brightness(&self, x: usize, y: usize) -> f32 {
        self.dots[y * self.width + x].into_iter().fold(0.0, f32::max)
    }

    /// 面をその領域へ出力する。
    #[cfg(target_arch = "wasm32")]
    pub fn present(&self, _f: &mut Frame, area: Rect) {
        use js_sys::{Function, Reflect, Uint8ClampedArray};
        use web_sys::wasm_bindgen::{JsCast, JsValue};
        let Some(win) = web_sys::window() else { return };
        let Ok(paint) = Reflect::get(&win, &"__paintDotField".into()) else { return };
        let Ok(paint) = paint.dyn_into::<Function>() else { return };
        let bytes = Uint8ClampedArray::from(self.to_rgba().as_slice());
        let args = js_sys::Array::of5(
            &area.x.into(),
            &area.y.into(),
            &area.width.into(),
            &area.height.into(),
            &(self.width as u32).into(),
        );
        args.push(&(self.height as u32).into());
        args.push(&bytes);
        let _ = Reflect::apply(&paint, &JsValue::NULL, &args);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn present(&self, f: &mut Frame, area: Rect) {
        self.write_braille(f.buffer_mut(), area);
    }

    /// 明るさを不透明度に、色味を RGB に分ける。暗い点ほど透けて、ページの
    /// 背景がそのまま夜の暗さになる。
    #[cfg(any(target_arch = "wasm32", test))]
    fn to_rgba(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.dots.len() * 4);
        for dot in &self.dots {
            let peak = dot.iter().copied().fold(0.0, f32::max);
            if peak <= 0.004 {
                out.extend_from_slice(&[0; 4]);
                continue;
            }
            for c in dot {
                out.push((c / peak * 255.0) as u8);
            }
            out.push((peak.min(1.0) * 255.0) as u8);
        }
        out
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn write_braille(&self, buf: &mut ratzilla::ratatui::buffer::Buffer, area: Rect) {
        use ratzilla::ratatui::style::Color;
        /// これより暗い点は、文字にすると背景の雰囲気ではなく物に見える。
        const VISIBLE: f32 = 0.16;
        const BITS: [[u32; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];
        for row in 0..area.height {
            for col in 0..area.width {
                let (mut bits, mut brightest, mut peak) = (0, [0.0; 3], 0.0);
                for (dy, line) in BITS.iter().enumerate() {
                    for (dx, bit) in line.iter().enumerate() {
                        let dot = self.dots[(row as usize * 4 + dy) * self.width + col as usize * 2 + dx];
                        let level = dot.iter().copied().fold(0.0, f32::max);
                        if level >= VISIBLE {
                            bits |= bit;
                        }
                        if level > peak {
                            (peak, brightest) = (level, dot);
                        }
                    }
                }
                if bits != 0 {
                    let [r, g, b] = brightest.map(|c| (c.min(1.0) * 255.0) as u8);
                    let symbol = char::from_u32(0x2800 + bits).unwrap_or(' ');
                    buf[(area.x + col, area.y + row)].set_char(symbol).set_fg(Color::Rgb(r, g, b));
                }
            }
        }
    }
}

/// 点描の面を画面から消す。面を出すゲームが別の画面へ移る時に呼ぶ。
#[cfg(target_arch = "wasm32")]
pub fn hide() {
    use js_sys::{Function, Reflect};
    use web_sys::wasm_bindgen::{JsCast, JsValue};
    let Some(win) = web_sys::window() else { return };
    if let Some(hide) = Reflect::get(&win, &"__hideDotField".into()).ok().and_then(|f| f.dyn_into::<Function>().ok()) {
        let _ = hide.call0(&JsValue::NULL);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn hide() {}

/// 8×8 の組織的ディザのしきい値 (0.0〜1.0)。明るさを点の密度へ変え、濃淡を
/// 四角い段ではなく点描の粗密で見せるために使う。
pub fn dither(x: i32, y: i32) -> f32 {
    let (x, y) = (x.rem_euclid(8) as u32, y.rem_euclid(8) as u32);
    let mut v = 0;
    for bit in 0..3 {
        let (bx, by) = ((x >> bit) & 1, (y >> bit) & 1);
        v |= ((bx ^ by) << 1 | by) << (2 * (2 - bit));
    }
    (v as f32 + 0.5) / 64.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratzilla::ratatui::backend::TestBackend;
    use ratzilla::ratatui::Terminal;

    #[test]
    fn dither_uses_every_threshold_once_per_tile() {
        let mut seen: Vec<u32> = (0..64).map(|i| (dither(i % 8, i / 8) * 64.0) as u32).collect();
        seen.sort_unstable();
        assert_eq!(seen, (0..64).collect::<Vec<_>>());
    }

    #[test]
    fn each_dot_keeps_its_own_color() {
        let mut field = DotField::for_area(Rect::new(0, 0, 1, 1));
        field.cover(0, 0, [1.0, 0.0, 0.0], 1.0);
        field.cover(1, 0, [0.0, 0.0, 1.0], 1.0);
        let rgba = field.to_rgba();
        assert_eq!(rgba[0..4], [255, 0, 0, 255]);
        assert_eq!(rgba[4..8], [0, 0, 255, 255]);
        assert_eq!(rgba[8..12], [0, 0, 0, 0], "光の無い点は透明にする");
    }

    #[test]
    fn drawing_outside_the_field_is_ignored() {
        let mut field = DotField::for_area(Rect::new(0, 0, 2, 2));
        field.add(-1, 0, [1.0; 3], 1.0);
        field.cover(999, 999, [1.0; 3], 1.0);
        field.glow(-5.0, -5.0, 3.0, [1.0; 3], 1.0);
        assert!(field.to_rgba().iter().all(|&b| b == 0));
    }

    #[test]
    fn braille_output_lands_in_the_given_area() {
        let mut terminal = Terminal::new(TestBackend::new(6, 3)).unwrap();
        terminal
            .draw(|f| {
                let area = Rect::new(2, 1, 3, 2);
                let mut field = DotField::for_area(area);
                field.cover(0, 0, [1.0; 3], 1.0);
                field.present(f, area);
            })
            .unwrap();
        assert_eq!(terminal.backend().buffer()[(2, 1)].symbol(), "⠁");
    }
}
