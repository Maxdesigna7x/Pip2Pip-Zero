use crate::{draw::Canvas, send};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
const WHITE: u32 = 0xffffff;
const RED: u32 = 0xff0033;
fn clock(t: f64) -> String {
    let s = t as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}
pub struct Ui {
    pub v: Value,
    pub pos: (i32, i32),
    pub menu: bool,
    pub opts: Vec<Value>,
    pub offset: usize,
    pub until: Instant,
    pub shown: bool,
    pub toast: String,
    pub expiry: Instant,
}
impl Ui {
    pub fn new() -> Self {
        Self {
            v: Value::Null,
            pos: (-1, -1),
            menu: false,
            opts: vec![],
            offset: 0,
            until: Instant::now(),
            shown: false,
            toast: String::new(),
            expiry: Instant::now(),
        }
    }
    pub fn wake(&mut self) {
        self.shown = true;
        self.until = Instant::now() + Duration::from_secs(1)
    }
    pub fn notice(&mut self, s: String) {
        self.toast = s;
        self.expiry = Instant::now() + Duration::from_secs(1)
    }
    pub fn hide(&mut self) {
        self.shown = false;
        self.menu = false;
        self.until = Instant::now();
        self.expiry = self.until;
    }
    pub fn expire(&mut self, now: Instant, held: bool) -> bool {
        if self.shown && !held && now >= self.until {
            self.hide();
            return true;
        }
        false
    }
    fn volume(&self) -> f64 {
        if self.v["muted"] == true {
            0.
        } else {
            self.v["volume"].as_f64().unwrap_or(0.)
        }
    }
    pub fn adjust(&mut self, d: f64) {
        let v = (self.volume() + d).clamp(0., 1.);
        send(json!({"op":"volume","v":v}));
        self.notice(format!("{} %", (v * 100.).round()));
    }
    pub fn rows(&self, h: i32) -> usize {
        self.opts.len().min(((h - 98) / 29).max(1) as usize)
    }
    fn menu_top(&self, h: i32) -> i32 {
        h - 66 - self.rows(h) as i32 * 29
    }
    pub fn wheel(&mut self, h: i32, up: bool) {
        if self.menu {
            if up {
                self.offset = self.offset.saturating_sub(1)
            } else {
                self.offset = (self.offset + 1).min(self.opts.len() - self.rows(h))
            }
        } else {
            self.adjust(if up { 0.05 } else { -0.05 })
        }
    }
    // Hover must never open a menu or send a command.
    pub fn target(&self, w: i32, h: i32) -> &'static str {
        let (x, y) = self.pos;
        if x < 0 || y < 0 || x >= w || y >= h {
            return "";
        }
        if self.menu {
            let start = self.menu_top(h);
            return if x >= w - 211 && x < w - 10 && y >= start && y < h - 66 {
                "row"
            } else {
                "dismiss"
            };
        }
        if (8..43).contains(&y) {
            if (w - 42..w - 7).contains(&x) {
                return "close";
            }
            if (w - 80..w - 45).contains(&x) {
                return "returnToTab";
            }
        }
        if y >= h - 64 && y < h - 38 && self.v["duration"].as_f64().unwrap_or(0.) > 0. {
            return "seek";
        }
        if y >= h - 38 {
            if x < 49 {
                return "toggle";
            }
            if x < 87 {
                return "mute";
            }
            if self.v["yt"] == true && x > w - 50 {
                return "quality";
            }
            if x > w - 90 && x <= w - 50 {
                return "cc";
            }
            if x < volume_end(w) + 6 {
                return "volume";
            }
        }
        "move"
    }
    pub fn hit(&mut self, w: i32, h: i32) -> &'static str {
        let op = self.target(w, h);
        if self.menu {
            if op == "row" {
                let index = self.offset + ((self.pos.1 - self.menu_top(h)) / 29) as usize;
                if let Some(o) = self.opts.get(index) {
                    send(json!({"op":"quality","label":o["label"]}));
                }
            }
            self.menu = false;
            return "";
        }
        if op == "quality" {
            self.menu = true;
            self.opts.clear();
            self.offset = 0;
        }
        op
    }
    pub fn slider(&self, op: &str, w: i32) {
        let x = self.pos.0;
        let val = if op == "volume" {
            (x - 88) as f64 / (volume_end(w) - 88) as f64
        } else {
            (x - 14) as f64 / (w - 28) as f64
        };
        send(json!({"op":op,"v":val.clamp(0.,1.)}))
    }
    pub fn draw(&self, c: &mut Canvas) {
        let (w, h) = (c.w, c.h);
        let shown = self.shown;
        let (mx, my) = self.pos;
        if shown {
            for i in 0..90 {
                c.rect(0, h - 90 + i, w, 1, 0, i as u32 * 2)
            }
            let y = h - 24;
            let t = self.v["currentTime"].as_f64().unwrap_or(0.);
            let d = self.v["duration"].as_f64().unwrap_or(0.);
            let f = if d > 0. { (t / d).clamp(0., 1.) } else { 0. };
            let px = ((w - 28) as f64 * f) as i32;
            c.rect(14, h - 53, w - 28, 4, WHITE, 95);
            c.rect(14, h - 53, px, 4, RED, 256);
            c.dot(14 + px, h - 51, 6, RED);
            let hover = self.target(w, h);
            let x = w - 63;
            c.dot(
                w - 25,
                25,
                15,
                if hover == "close" { 0x45454a } else { 0x18181b },
            );
            c.dot(
                x,
                25,
                15,
                if hover == "returnToTab" {
                    0x45454a
                } else {
                    0x18181b
                },
            );
            // A browser window with an arrow pointing back into it.
            c.line(x - 8, 28, x - 8, 18, WHITE);
            c.line(x - 8, 18, x + 6, 18, WHITE);
            c.line(x + 6, 18, x + 6, 22, WHITE);
            c.line(x - 8, 31, x - 3, 31, WHITE);
            c.line(x + 1, 22, x - 4, 22, WHITE);
            c.line(x - 4, 22, x - 4, 27, WHITE);
            c.line(x - 4, 22, x + 5, 31, WHITE);
            c.rect(x + 2, 28, 7, 6, WHITE, 256);
            if !self.menu && h > 145 && matches!(hover, "returnToTab" | "close") {
                let label = if hover == "close" {
                    "Cerrar"
                } else {
                    "Volver a la pestaña"
                };
                let width = c.width(label, 15);
                c.rect(w - width - 26, 46, width + 16, 24, 0x18181b, 238);
                c.text(w - width - 18, 50, label, 15, WHITE);
            }
            for i in [-1, 1] {
                c.line(w - 30, 25 - i * 5, w - 20, 25 + i * 5, WHITE)
            }
            if self.v["paused"] == true {
                for j in -8i32..=8 {
                    c.rect(25, y + j, 14 - j.abs() * 14 / 8, 1, WHITE, 256)
                }
            } else {
                for x in [24, 33] {
                    c.rect(x, y - 8, 5, 16, WHITE, 256)
                }
            }
            c.rect(60, y - 3, 6, 7, WHITE, 256);
            for i in 0..7 {
                c.rect(64 + i, y - 2 - i, 1, 5 + 2 * i, WHITE, 256)
            }
            let v = self.volume();
            if v == 0. {
                for i in [-1, 1] {
                    c.line(73, y - i * 3, 79, y + i * 3, WHITE)
                }
            } else {
                for i in -6i32..=6 {
                    c.rect(77 - i * i / 10, y + i, 2, 1, WHITE, 256)
                }
            }
            let show_volume = my > h - 40 && mx >= 49 && mx < volume_end(w) + 10;
            if show_volume {
                let len = volume_end(w) - 88;
                let n = (len as f64 * v) as i32;
                c.rect(88, y - 2, len, 4, WHITE, 92);
                c.rect(88, y - 2, n, 4, WHITE, 256);
                c.dot(88 + n, y, 5, WHITE)
            }
            let time = if d > 0. {
                format!("{} / {}", clock(t), clock(d))
            } else {
                "En directo".into()
            };
            let x = if show_volume { volume_end(w) + 16 } else { 93 };
            if x + c.width(&time, 15) < w - 87 {
                c.text(x, y - 8, &time, 15, WHITE)
            }
            c.rect(w - 81, y - 8, 22, 16, WHITE, 256);
            c.rect(w - 79, y - 6, 18, 12, 0x19191c, 256);
            for (a, b) in [(0, 4), (6, 8)] {
                c.rect(w - 77 + a, y - 3, b, 2, WHITE, 256);
                c.rect(w - 63 - a - b, y + 1, b, 2, WHITE, 256)
            }
            if self.v["cc"] == true {
                c.rect(w - 80, y + 10, 20, 3, RED, 256)
            }
            if self.v["yt"] == true {
                let x = w - 30;
                for j in 0..8 {
                    let a = j as f32 * std::f32::consts::FRAC_PI_4;
                    c.dot(
                        x + (9. * a.cos()).round() as i32,
                        y + (9. * a.sin()).round() as i32,
                        2,
                        WHITE,
                    )
                }
                c.dot(x, y, 8, WHITE);
                c.dot(x, y, 6, 0x202022);
                c.dot(x, y, 3, WHITE);
            }
        }
        if let Some(s) = self.v["subs"].as_str().filter(|s| !s.is_empty()) {
            let sz = (w / 26).clamp(16, 43);
            let mut lines = vec![];
            for line in s.lines().take(6) {
                let mut row = String::new();
                for word in line.split_whitespace().take(100) {
                    if !row.is_empty() && c.width(&row, sz) + c.width(word, sz) > w - 32 {
                        lines.push(std::mem::take(&mut row))
                    }
                    if !row.is_empty() {
                        row.push(' ')
                    }
                    row.push_str(word)
                }
                lines.push(row)
            }
            let mut y = h - if shown { 70 } else { 16 };
            for row in lines.iter().rev().take(4) {
                y -= sz + 4;
                let width = c.width(row, sz);
                let x = (w - width) / 2;
                c.rect(x - 6, y - 2, width + 12, sz + 4, 0, 182);
                c.text(x, y, row, sz, WHITE)
            }
        }
        if self.menu {
            let start = self.menu_top(h);
            c.rect(w - 211, start - 30, 201, h - start - 36, 0x17171a, 246);
            c.text(
                w - 196,
                start - 24,
                if self.opts.is_empty() {
                    "Cargando…"
                } else {
                    "Calidad"
                },
                16,
                WHITE,
            );
            for (i, o) in self
                .opts
                .iter()
                .skip(self.offset)
                .take(self.rows(h))
                .enumerate()
            {
                let y = start + i as i32 * 29;
                if mx >= w - 211 && mx < w - 10 && my >= y && my < y + 29 {
                    c.rect(w - 211, y, 201, 29, WHITE, 36)
                }
                if o["checked"] == true {
                    c.dot(w - 195, y + 14, 4, RED)
                }
                c.text(w - 182, y + 6, o["label"].as_str().unwrap_or(""), 16, WHITE);
            }
        }
        if self.expiry > Instant::now() {
            let len = c.width(&self.toast, 16);
            c.rect((w - len) / 2 - 8, 10, len + 16, 30, 0, 186);
            c.text((w - len) / 2, 17, &self.toast, 16, WHITE)
        }
    }
}
fn volume_end(w: i32) -> i32 {
    (w - 100).min(181)
}
#[test]
fn timecode() {
    assert_eq!(clock(3661.), "1:01:01");
    assert_eq!(clock(25.), "0:25")
}

#[test]
fn video_area_and_controls_do_not_overlap() {
    let mut ui = Ui::new();
    ui.v = json!({"duration":120,"yt":true});
    for (w, h) in [(240, 135), (640, 360), (360, 640)] {
        for (x, y, op) in [
            (w / 2, h / 3, "move"),
            (w - 23, 24, "close"),
            (w - 63, 24, "returnToTab"),
            (w / 2, h - 51, "seek"),
            (30, h - 24, "toggle"),
            (70, h - 24, "mute"),
            (100, h - 24, "volume"),
            (w - 70, h - 24, "cc"),
            (w - 30, h - 24, "quality"),
        ] {
            ui.pos = (x, y);
            assert_eq!(ui.hit(w, h), op);
        }
        assert!(ui.menu);
        ui.menu = false;
    }
}
#[test]
fn quality_scroll_stays_in_range() {
    let mut ui = Ui::new();
    ui.menu = true;
    ui.opts = vec![Value::Null; 14];
    for _ in 0..40 {
        ui.wheel(135, false)
    }
    assert_eq!(ui.offset, 13);
    for _ in 0..40 {
        ui.wheel(135, true)
    }
    assert_eq!(ui.offset, 0);
}

#[test]
fn idle_hides_paused_controls_and_menu() {
    let mut ui = Ui::new();
    ui.v = json!({"paused":true,"yt":true});
    ui.pos = (610, 336);
    ui.wake();
    assert_eq!(ui.target(640, 360), "quality");
    assert!(!ui.menu);
    ui.hit(640, 360);
    assert!(!ui.expire(ui.until - Duration::from_millis(1), false));
    assert!(!ui.expire(ui.until, true));
    assert!(ui.expire(ui.until, false));
    assert!(!ui.shown && !ui.menu);
}
