use ab_glyph::{point, Font, FontArc, PxScale, ScaleFont};
use std::collections::HashMap;
struct Glyph {
    dx: i32,
    dy: i32,
    adv: i32,
    dots: Vec<(i32, i32, u8)>,
}
pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub buf: crate::surface::Surface,
    font: FontArc,
    cache: HashMap<(char, i32), Glyph>,
}
fn blend(bg: u32, fg: u32, a: u32) -> u32 {
    let b = 256 - a;
    let alpha = ((bg >> 24) * b + 255 * a) >> 8;
    (alpha << 24)
        | (((bg & 0xff00ff) * b + (fg & 0xff00ff) * a) >> 8 & 0xff00ff)
        | (((bg & 0xff00) * b + (fg & 0xff00) * a) >> 8 & 0xff00)
}
impl Canvas {
    pub fn new() -> Self {
        let font = [
            "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/gnu-free/FreeSans.ttf",
        ]
        .iter()
        .find_map(|p| FontArc::try_from_vec(std::fs::read(p).ok()?).ok())
        .expect("Instala ttf-liberation o DejaVu Sans");
        Self {
            w: 640,
            h: 360,
            buf: Default::default(),
            font,
            cache: HashMap::new(),
        }
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, col: u32, a: u32) {
        let l = x.max(0);
        let r = (x + w).min(self.w);
        if l >= r {
            return;
        }
        for j in y.max(0)..(y + h).min(self.h) {
            let k = j * self.w;
            let row = &mut self.buf[(k + l) as usize..(k + r) as usize];
            if a == 256 {
                row.fill(col | 0xff000000)
            } else {
                for p in row {
                    *p = blend(*p, col, a)
                }
            }
        }
    }
    pub fn dot(&mut self, x: i32, y: i32, r: i32, c: u32) {
        for j in -r..=r {
            let d = (((r * r - j * j) as f32).sqrt()) as i32;
            self.rect(x - d, y + j, 2 * d + 1, 1, c, 256)
        }
    }
    pub fn line(&mut self, x: i32, y: i32, u: i32, v: i32, c: u32) {
        let n = (u - x).abs().max((v - y).abs()).max(1);
        for i in 0..=n {
            self.rect(x + (u - x) * i / n, y + (v - y) * i / n, 2, 2, c, 256)
        }
    }
    pub fn width(&mut self, s: &str, size: i32) -> i32 {
        if self.cache.len() > 3000 {
            self.cache.clear()
        }
        let font = self.font.as_scaled(PxScale::from(size as f32));
        s.chars()
            .map(|ch| {
                self.cache
                    .entry((ch, size))
                    .or_insert_with(|| {
                        let id = font.glyph_id(ch);
                        let mut g = Glyph {
                            dx: 0,
                            dy: 0,
                            adv: font.h_advance(id).round() as i32,
                            dots: vec![],
                        };
                        if let Some(out) = font.outline_glyph(
                            id.with_scale_and_position(font.scale(), point(0., font.ascent())),
                        ) {
                            let b = out.px_bounds();
                            g.dx = b.min.x as i32;
                            g.dy = b.min.y as i32;
                            out.draw(|x, y, a| {
                                if a > 0. {
                                    g.dots.push((x as i32, y as i32, (a * 255.) as u8))
                                }
                            });
                        }
                        g
                    })
                    .adv
            })
            .sum()
    }
    pub fn text(&mut self, mut x: i32, y: i32, s: &str, size: i32, col: u32) {
        self.width(s, size);
        for ch in s.chars() {
            let g = &self.cache[&(ch, size)];
            for &(i, j, a) in &g.dots {
                let (u, v) = (x + g.dx + i, y + g.dy + j);
                if u >= 0 && u < self.w && v >= 0 && v < self.h {
                    let p = &mut self.buf[(v * self.w + u) as usize];
                    *p = blend(*p, col, a as u32);
                }
            }
            x += g.adv;
        }
    }
}

#[test]
fn transparent_panel_uses_premultiplied_colors() {
    let half = blend(0, 0xff4000, 128);
    assert_eq!(half, 0x7f7f2000);
    let opaque = blend(0xff000000, 0xff4000, 128);
    assert_eq!(opaque, 0xff7f2000);
    assert_eq!(blend(half, 0xffffff, 0), half);
}
