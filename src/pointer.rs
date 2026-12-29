// Standard X11 cursorfont glyphs, resolved through the desktop's cursor theme.
use x11::xlib::*;
pub const EDGE: i32 = 6;
const ARROW: u32 = 68;
const HAND: u32 = 60;
const MOVE: u32 = 52;
pub fn edge(w: i32, h: i32, (x, y): (i32, i32)) -> Option<u32> {
    if !(0..w).contains(&x) || !(0..h).contains(&y) {
        return None;
    }
    let left = x < EDGE;
    let right = x >= w - EDGE;
    let top = y < EDGE;
    let bottom = y >= h - EDGE;
    Some(match (left, right, top, bottom) {
        (true, _, true, _) => 134,
        (_, true, true, _) => 136,
        (true, _, _, true) => 12,
        (_, true, _, true) => 14,
        (true, _, _, _) | (_, true, _, _) => 108,
        (_, _, true, _) | (_, _, _, true) => 116,
        _ => return None,
    })
}
#[derive(Default)]
pub struct Pointer {
    current: u32,
}
impl Pointer {
    pub unsafe fn update(
        &mut self,
        d: *mut Display,
        id: Window,
        ui: &crate::ui::Ui,
        w: i32,
        h: i32,
        action: &str,
    ) {
        let shape = match action {
            "resize" => return,
            "drag" => MOVE,
            "seek" | "volume" => HAND,
            _ => edge(w, h, ui.pos).unwrap_or_else(|| match ui.target(w, h) {
                "" | "move" | "dismiss" => ARROW,
                _ if ui.shown => HAND,
                _ => ARROW,
            }),
        };
        if self.current != shape {
            let cursor = XCreateFontCursor(d, shape);
            XDefineCursor(d, id, cursor);
            XFreeCursor(d, cursor);
            XFlush(d);
            self.current = shape;
        }
    }
}
#[test]
fn directions() {
    let shapes =
        [(1, 1), (639, 1), (1, 359), (639, 359), (300, 1), (1, 200)].map(|pos| edge(640, 360, pos));
    assert_eq!(shapes, [134, 136, 12, 14, 116, 108].map(Some));
    assert_eq!(edge(640, 360, (615, 25)), None);
    assert_eq!(edge(640, 360, (-1, -1)), None);
}
