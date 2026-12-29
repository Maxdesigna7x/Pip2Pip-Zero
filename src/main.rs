use std::os::fd::FromRawFd;
mod draw;
mod gpu;
mod link;
mod pipewire;
mod pointer;
use pointer::EDGE;
mod surface;
mod ui;
mod video;
use serde_json::{json, Value};
use std::{
    ffi::CString,
    io::{self, Read, Write},
    mem, ptr,
    time::Instant,
};
use x11::xlib::*;
fn send(m: Value) {
    let bytes = serde_json::to_vec(&m).unwrap();
    let mut out = io::stdout().lock();
    if out
        .write_all(&(bytes.len() as u32).to_ne_bytes())
        .and_then(|_| out.write_all(&bytes))
        .and_then(|_| out.flush())
        .is_err()
    {
        std::process::exit(0)
    }
}
struct DisplayWindow {
    d: *mut Display,
    id: Window,
    s: i32,
}
impl DisplayWindow {
    unsafe fn atom(&self, name: &str) -> Atom {
        XInternAtom(self.d, CString::new(name).unwrap().as_ptr(), False)
    }
    unsafe fn new() -> Self {
        let d = XOpenDisplay(ptr::null());
        assert!(!d.is_null(), "Se requiere X11 o XWayland");
        let s = XDefaultScreen(d);
        assert_eq!(XDefaultDepth(d, s), 24, "Se necesita TrueColor de 24 bits");
        let id = XCreateSimpleWindow(d, XRootWindow(d, s), 80, 100, 640, 360, 0, 0, 0);
        let win = Self { d, s, id };
        XStoreName(d, id, c"Pip2Pip Zero".as_ptr());
        let hints = win.atom("_MOTIF_WM_HINTS");
        XChangeProperty(
            d,
            id,
            hints,
            hints,
            32,
            PropModeReplace,
            [2u64, 0, 0, 0, 0].as_ptr().cast(),
            5,
        );
        XChangeProperty(
            d,
            id,
            win.atom("_NET_WM_STATE"),
            XA_ATOM,
            32,
            PropModeReplace,
            [win.atom("_NET_WM_STATE_ABOVE")].as_ptr().cast(),
            1,
        );
        XSetWMProtocols(d, id, &mut win.atom("WM_DELETE_WINDOW"), 1);
        XSelectInput(
            d,
            id,
            ExposureMask
                | StructureNotifyMask
                | PointerMotionMask
                | ButtonPressMask
                | ButtonReleaseMask
                | KeyPressMask
                | LeaveWindowMask
                | EnterWindowMask,
        );
        // Preserve the overlapping pixels during ConfigureNotify instead of
        // clearing the whole drawable to black before the next presentation.
        let mut attrs: XSetWindowAttributes = mem::zeroed();
        attrs.bit_gravity = NorthWestGravity;
        attrs.background_pixmap = 0;
        XChangeWindowAttributes(d, id, CWBitGravity | CWBackPixmap, &mut attrs);
        win.aspect(16. / 9., 640);
        XMapRaised(d, id);
        XFlush(d);
        win
    }
    unsafe fn aspect(&self, a: f64, w: i32) {
        let mut hints: XSizeHints = mem::zeroed();
        hints.flags = PAspect | PMinSize;
        hints.min_width = 240;
        hints.min_height = 130;
        hints.min_aspect.x = (a * 10000.).round() as i32;
        hints.min_aspect.y = 10000;
        hints.max_aspect = hints.min_aspect;
        XSetWMNormalHints(self.d, self.id, &mut hints);
        let width = w.min((a * 800.) as i32).max(240);
        XResizeWindow(
            self.d,
            self.id,
            width as u32,
            (width as f64 / a).round() as u32,
        );
    }
    unsafe fn present(&self, c: &mut draw::Canvas) {
        if c.buf.present(self.id, XDefaultGC(self.d, self.s)) {
            return;
        }
        // XPutImage copies our buffer. Disarm the XImage destructor before releasing its header.
        let im = XCreateImage(
            self.d,
            XDefaultVisual(self.d, self.s),
            24,
            ZPixmap,
            0,
            c.buf.as_mut_ptr().cast(),
            c.w as u32,
            c.h as u32,
            32,
            c.w * 4,
        );
        assert!(!im.is_null() && (*im).bits_per_pixel == 32);
        XPutImage(
            self.d,
            self.id,
            XDefaultGC(self.d, self.s),
            im,
            0,
            0,
            0,
            0,
            c.w as u32,
            c.h as u32,
        );
        (*im).data = ptr::null_mut();
        XDestroyImage(im);
        XFlush(self.d);
    }
}
impl Drop for DisplayWindow {
    fn drop(&mut self) {
        unsafe {
            XCloseDisplay(self.d);
        }
    }
}
#[derive(PartialEq, Copy, Clone)]
enum Mode {
    Auto,
    Gpu,
    Cpu,
}
fn preference() -> (Mode, bool) {
    let mode = std::env::var("PIP2PIP_RENDERER").ok().or_else(|| {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".config"))
            })?;
        std::fs::read_to_string(base.join("pip2pip-zero/renderer")).ok()
    });
    match mode.as_deref().map(str::trim) {
        Some("cpu") => (Mode::Cpu, false),
        Some("gpu") => (Mode::Gpu, false),
        Some("pipewire") => (Mode::Auto, true),
        _ => (Mode::Auto, false),
    }
}
fn auto_gpu(width: i32, height: i32, active: bool) -> bool {
    // Hysteresis avoids reinitializing GLX on every resize event near 720p.
    width * height >= if active { 960 * 540 } else { 1280 * 720 }
}
#[test]
fn resize_policy() {
    assert!(!auto_gpu(640, 360, true));
    assert!(auto_gpu(1920, 1080, false));
    assert!(auto_gpu(720, 1280, false));
    assert!(auto_gpu(1024, 576, true));
    assert!(!auto_gpu(1024, 576, false));
}
fn main() {
    unsafe { run() }
}
#[allow(non_upper_case_globals)]
unsafe fn run() {
    let win = DisplayWindow::new();
    let d = win.d;
    let id = win.id;
    let (mut mode, portal) = preference();
    let pipe = std::env::var("PIP2PIP_NODE")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .filter(|&v| v != u32::MAX && v != 0 && mode != Mode::Cpu)
        .or(portal.then_some(0));
    let mut renderer = if let Some(node) = pipe {
        gpu::Gpu::pipe(d, id, node)
            .map_err(|e| eprintln!("Pip2Pip · {e}"))
            .ok()
    } else if mode == Mode::Gpu {
        gpu::Gpu::open(d, id)
            .map_err(|e| eprintln!("Pip2Pip Zero CPU · {e}"))
            .ok()
    } else {
        None
    };
    let mut c = draw::Canvas::new();
    let mut ui = ui::Ui::new();
    let mut dec = video::Decoder::new();
    let mut packet = Vec::new();
    let mut dirty = true;
    let mut new_frame = false;
    let mut ack = false;
    let mut a = 16. / 9.;
    let mut action = "";
    let mut pointer = pointer::Pointer::default();
    let mut settle = Instant::now();
    let mut last_size = (640, 360);
    let mut start = (0, 0, 0, 0, 0, 0, 0, 0);
    let mut visible = true;
    use std::os::fd::AsRawFd;
    let link = link::Link::open();
    let mut raw_ack = false;
    let pipe_fd = renderer.as_ref().and_then(gpu::Gpu::pipe_fd).unwrap_or(-1);
    let mut active = pipe_fd >= 0;
    let mut received = false;
    let deadline = Instant::now() + std::time::Duration::from_secs(3);
    let mut fds =
        [0, XConnectionNumber(d), link.wake.as_raw_fd(), pipe_fd].map(|fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        });
    // Avoid read-ahead so poll() sees every complete Native Messaging packet.
    let mut input = std::fs::File::from_raw_fd(0);
    if active {
        send(json!({"op":"pipe"}))
    } else {
        send(json!({"op":"ready","url":link.url}));
    }
    loop {
        while XPending(d) > 0 {
            let mut e: XEvent = mem::zeroed();
            XNextEvent(d, &mut e);
            let (w, h) = (c.w, c.h);
            match e.get_type() {
                ClientMessage
                    if e.client_message.data.get_long(0) as u64 == win.atom("WM_DELETE_WINDOW") =>
                {
                    return
                }
                DestroyNotify => return,
                Expose => dirty = true,
                UnmapNotify => {
                    visible = false;
                    send(json!({"op":"visible","visible":false}));
                }
                MapNotify => {
                    if !visible {
                        send(json!({"op":"visible","visible":true}));
                    }
                    visible = true;
                    dirty = true
                }
                ConfigureNotify => {
                    let ev = e.configure;
                    if !(1..=8192).contains(&ev.width) || !(1..=8192).contains(&ev.height) {
                        return;
                    }
                    if ev.width != c.w || ev.height != c.h {
                        settle = Instant::now() + std::time::Duration::from_millis(140);
                        dirty = true;
                    }
                    c.w = ev.width;
                    c.h = ev.height;
                }
                EnterNotify => {
                    ui.pos = (e.crossing.x, e.crossing.y);
                    ui.wake();
                    dirty = true;
                }
                LeaveNotify => {
                    ui.pos = (-1, -1);
                    if action.is_empty() {
                        ui.hide();
                    }
                    dirty = true
                }
                ButtonPress => {
                    let b = e.button;
                    let (x, y) = (b.x, b.y);
                    let was_shown = ui.shown;
                    ui.pos = (x, y);
                    ui.wake();
                    dirty = true;
                    if b.button == 4 || b.button == 5 {
                        ui.wheel(h, b.button == 4);
                        continue;
                    }
                    if b.button != 1 {
                        continue;
                    }
                    start = (b.x_root, b.y_root, b.x_root - x, b.y_root - y, w, h, x, y);
                    action = if pointer::edge(w, h, (x, y)).is_some() {
                        "resize"
                    } else if !was_shown {
                        // An invisible button must not accidentally close or seek.
                        "move"
                    } else {
                        ui.hit(w, h)
                    };
                    match action {
                        "close" => return,
                        "move" | "resize" | "" => {}
                        "volume" | "seek" => ui.slider(action, w),
                        _ => {
                            send(json!({"op":action}));
                            action = ""
                        }
                    }
                }
                MotionNotify => {
                    // Coalesce only consecutive motion events. Never skip a release.
                    while XPending(d) > 0 {
                        let mut next: XEvent = mem::zeroed();
                        XPeekEvent(d, &mut next);
                        if next.get_type() != MotionNotify {
                            break;
                        }
                        XNextEvent(d, &mut e);
                    }
                    let m = e.motion;
                    dirty |= !ui.shown
                        || ui.menu
                        || ui.pos.1 >= h - 40
                        || m.y >= h - 40
                        || ui.pos.1 < 43
                        || m.y < 43;
                    ui.pos = (m.x, m.y);
                    ui.wake();
                    let (sx, sy, left, top, ow, oh, ox, oy) = start;
                    let (dx, dy) = (m.x_root - sx, m.y_root - sy);
                    if action == "move" && dx.abs() + dy.abs() > 4 {
                        action = "drag"
                    }
                    match action {
                        "drag" => {
                            XMoveWindow(d, id, left + dx, top + dy);
                        }
                        "resize" => {
                            let ww = if ox < EDGE {
                                ow - dx
                            } else if ox >= ow - EDGE {
                                ow + dx
                            } else {
                                ((if oy < EDGE { oh - dy } else { oh + dy }) as f64 * a).round()
                                    as i32
                            };
                            let nw = ww.clamp(240.max((130. * a).ceil() as i32), 4096);
                            let nh = (nw as f64 / a).round() as i32;
                            XMoveResizeWindow(
                                d,
                                id,
                                if ox < EDGE { left + ow - nw } else { left },
                                if oy < EDGE { top + oh - nh } else { top },
                                nw as u32,
                                nh as u32,
                            );
                        }
                        "volume" | "seek" => ui.slider(action, w),
                        _ => {}
                    }
                }
                ButtonRelease if e.button.button == 1 => {
                    if action == "move" {
                        send(json!({"op":"toggle"}))
                    }
                    action = "";
                    ui.pos = (e.button.x, e.button.y);
                    if !(0..w).contains(&ui.pos.0) || !(0..h).contains(&ui.pos.1) {
                        ui.hide()
                    } else {
                        ui.wake()
                    }
                    dirty = true
                }
                KeyPress => {
                    let key = XLookupKeysym(&mut e.key, 0);
                    ui.wake();
                    dirty = true;
                    match key {
                        0xff1b => {
                            if ui.menu {
                                ui.menu = false
                            } else {
                                return;
                            }
                        }
                        32 | 107 => send(json!({"op":"toggle"})),
                        109 => send(json!({"op":"mute"})),
                        99 => send(json!({"op":"cc"})),
                        114 => win.aspect(a, w),
                        103 if active => {
                            renderer = None;
                            mode = Mode::Auto;
                        }
                        103 => {
                            mode = if renderer.is_some() {
                                Mode::Cpu
                            } else {
                                Mode::Gpu
                            };
                            if renderer.is_some() {
                                renderer = None;
                                ui.notice("CPU".into());
                            } else {
                                renderer = gpu::Gpu::open(d, id).ok();
                                ui.notice(
                                    renderer
                                        .as_ref()
                                        .map(|r| format!("GPU · {}", r.name))
                                        .unwrap_or_else(|| "GPU no disponible · CPU".into()),
                                );
                            }
                            c.buf = Default::default();
                            new_frame = true;
                        }
                        105 => ui.notice(
                            renderer
                                .as_ref()
                                .map(|r| format!("GPU · {}", r.name))
                                .unwrap_or_else(|| "CPU".into()),
                        ),
                        0xff51 | 0xff53 => send(json!({"op":"skip","v":if key==0xff51{-5}else{5}})),
                        0xff52 | 0xff54 => ui.adjust(if key == 0xff52 { 0.05 } else { -0.05 }),
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        let now = Instant::now();
        dirty |= ui.expire(now, !action.is_empty());
        pointer.update(d, id, &ui, c.w, c.h, action);
        // Keep the same renderer and transport scale throughout a resize gesture.
        let stable = action != "resize" && now >= settle;
        if stable && last_size != (c.w, c.h) {
            last_size = (c.w, c.h);
            send(json!({"op":"size","w":c.w,"h":c.h}));
            dirty = true;
        }
        if active && (renderer.is_none() || (!received && Instant::now() >= deadline)) {
            renderer = None;
            active = false;
            fds[3].fd = -1;
            send(json!({"op":"ready","url":link.url}));
            dirty = true;
        }
        if dirty && visible {
            if stable
                && !active
                && mode == Mode::Auto
                && auto_gpu(c.w, c.h, renderer.is_some()) != renderer.is_some()
            {
                if renderer.is_some() {
                    renderer = None;
                } else {
                    match gpu::Gpu::open(d, id) {
                        Ok(r) => renderer = Some(r),
                        Err(e) => {
                            mode = Mode::Cpu;
                            eprintln!("Pip2Pip Zero CPU · {e}");
                        }
                    }
                }
                c.buf = Default::default();
                new_frame = true;
            }
            if renderer
                .as_mut()
                .is_some_and(|r| !r.paint(&mut c, &ui, &dec, new_frame))
            {
                renderer = None;
                if active {
                    continue;
                }
                mode = Mode::Cpu;
                c.buf = Default::default();
                eprintln!("Pip2Pip Zero · Recuperación por CPU");
            }
            if renderer.is_none() {
                c.buf.prepare(d, c.w, c.h);
                dec.render(&mut c.buf, c.w, c.h);
                ui.draw(&mut c);
                win.present(&mut c);
            }
            new_frame = false;
            dirty = false;
        }
        if raw_ack {
            send(json!({"op":"rendered"}));
            raw_ack = false;
        }
        if ack {
            send(json!({"op":"ack"}));
            ack = false
        }
        let now = Instant::now();
        // A deadline can pass while presenting the frame, including on pause.
        if (ui.shown && action.is_empty() && ui.until <= now)
            || (!stable && action != "resize" && settle <= now)
        {
            continue;
        }
        let timeout = [ui.until, ui.expiry, settle]
            .into_iter()
            .filter(|t| *t > now)
            .map(|t| (t - now).as_millis() as i32 + 1)
            .min()
            .unwrap_or(-1);
        if XPending(d) > 0 {
            continue;
        }
        let timeout = if active && !received {
            if timeout < 0 {
                100
            } else {
                timeout.min(100)
            }
        } else {
            timeout
        };
        let n = libc::poll(fds.as_mut_ptr(), fds.len() as _, timeout);
        if n < 0 {
            if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return;
        }
        if n == 0 {
            dirty = true;
            continue;
        }
        if active && fds[3].revents != 0 {
            match renderer.as_mut().unwrap().receive() {
                1 => {
                    received = true;
                    dirty = true;
                    raw_ack = visible;
                }
                0 => (),
                _ => renderer = None,
            }
        }
        if fds[2].revents != 0 {
            if let Some(b) = link.pop() {
                new_frame |= dec.raw(b);
                dirty |= new_frame;
                raw_ack = true;
            }
        }
        if fds[0].revents != 0 {
            let mut header = [0; 4];
            if input.read_exact(&mut header).is_err() {
                return;
            }
            let size = u32::from_ne_bytes(header) as usize;
            if size > 4194304 {
                return;
            }
            packet.resize(size, 0);
            if input.read_exact(&mut packet).is_err() {
                return;
            }
            let Ok(mut m) = serde_json::from_slice::<Value>(&packet) else {
                continue;
            };
            if active && m["releaseSurface"] == true {
                renderer = None;
                mode = Mode::Auto;
                continue;
            }
            if let Some(data) = m["frame"].as_str().filter(|_| !active) {
                ack = true;
                new_frame |= dec.read(data);
                dirty |= new_frame
            }
            if m["video"].is_object() {
                let v = m["video"].take();
                if let Some(r) = v["a"].as_f64().filter(|r| *r >= 0.3 && *r <= 4.) {
                    if (r - a).abs() > 0.003 {
                        a = r;
                        win.aspect(a, c.w)
                    }
                }
                if v != ui.v {
                    dirty |= ui.shown || v["subs"] != ui.v["subs"] || v["paused"] != ui.v["paused"];
                    ui.v = v
                }
            }
            if let Some(s) = m["notice"].as_str() {
                ui.menu = false;
                ui.notice(s.into());
                dirty = true
            }
            if let Some(list) = m["options"].as_array() {
                ui.opts = list.clone();
                ui.offset = 0;
                dirty = true
            }
        }
    }
}
