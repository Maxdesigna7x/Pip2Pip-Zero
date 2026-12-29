//! Optional GLX and EGL backends. No GL library is required to start the CPU renderer.
use crate::{draw::Canvas, ui::Ui, video::Decoder};
use glow::{HasContext, PixelUnpackData};
use libloading::Library;
use std::{
    ffi::{c_void, CString},
    ptr,
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};
use x11::xlib::*;

type Context = *mut c_void;
type Make = unsafe extern "C" fn(*mut Display, Window, Context) -> i32;
type Destroy = unsafe extern "C" fn(*mut Display, Context);
type Swap = unsafe extern "C" fn(*mut Display, Window);
type GetProc = unsafe extern "C" fn(*const u8) -> *const c_void;
type Create = unsafe extern "C" fn(*mut Display, *mut XVisualInfo, Context, i32) -> Context;
type Config = unsafe extern "C" fn(*mut Display, *mut XVisualInfo, i32, *mut i32) -> i32;
struct Session {
    _lib: Library,
    d: *mut Display,
    win: Window,
    ctx: Context,
    make: Make,
    destroy: Destroy,
    swap: Swap,
}
impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            (self.make)(self.d, 0, ptr::null_mut());
            (self.destroy)(self.d, self.ctx);
        }
    }
}
// Xlib normally terminates the process on GLX protocol errors. Trap only
// initialization errors on this application's one X11 thread.
static INIT_FAILED: AtomicBool = AtomicBool::new(false);
unsafe extern "C" fn trap(_: *mut Display, _: *mut XErrorEvent) -> i32 {
    INIT_FAILED.store(true, Ordering::Relaxed);
    0
}
enum Backend {
    Glx(Session),
    Pipe(crate::pipewire::Source),
}
pub struct Gpu {
    pub name: String,
    backend: Backend,
    gl: glow::Context,
    program: glow::Program,
    shapes: [(i32, i32, u32); 4],
    last_ui: Option<String>,
}
impl Gpu {
    // All GL state belongs to this single-threaded renderer and is released with its context.
    pub unsafe fn open(d: *mut Display, win: Window) -> Result<Self, String> {
        XSync(d, False);
        INIT_FAILED.store(false, Ordering::Relaxed);
        let old = XSetErrorHandler(Some(trap));
        let result = Self::try_open(d, win);
        XSync(d, False);
        let result = if INIT_FAILED.load(Ordering::Relaxed) {
            drop(result);
            XSync(d, False);
            Err("Error del controlador GLX".into())
        } else {
            result
        };
        XSetErrorHandler(old);
        result
    }
    unsafe fn try_open(d: *mut Display, win: Window) -> Result<Self, String> {
        let lib = Library::new("libGL.so.1").map_err(|e| e.to_string())?;
        macro_rules! symbol {
            ($name:literal,$ty:ty) => {
                *lib.get::<$ty>($name.as_bytes())
                    .map_err(|e| e.to_string())?
            };
        }
        let make = symbol!("glXMakeCurrent", Make);
        let destroy = symbol!("glXDestroyContext", Destroy);
        let swap = symbol!("glXSwapBuffers", Swap);
        let create = symbol!("glXCreateContext", Create);
        let config = symbol!("glXGetConfig", Config);
        let proc = symbol!("glXGetProcAddressARB", GetProc);
        let query = symbol!(
            "glXQueryExtension",
            unsafe extern "C" fn(*mut Display, *mut i32, *mut i32) -> i32
        );
        if query(d, &mut 0, &mut 0) == 0 {
            return Err("GLX no disponible".into());
        }
        let mut info: XVisualInfo = std::mem::zeroed();
        info.visualid = XVisualIDFromVisual(XDefaultVisual(d, XDefaultScreen(d)));
        let vi = XGetVisualInfo(d, VisualIDMask, &mut info, &mut 0);
        if vi.is_null() {
            return Err("Visual X11 incompatible".into());
        }
        let mut double = 0;
        let ctx = if config(d, vi, 5, &mut double) == 0 && double != 0 {
            create(d, vi, ptr::null_mut(), True)
        } else {
            ptr::null_mut()
        };
        XFree(vi.cast());
        if ctx.is_null() {
            return Err("GLX sin doble búfer".into());
        }
        let session = Session {
            _lib: lib,
            d,
            win,
            ctx,
            make,
            destroy,
            swap,
        };
        if make(d, win, ctx) == 0 {
            return Err("No se pudo activar GLX".into());
        }
        XSync(d, False);
        if INIT_FAILED.load(Ordering::Relaxed) {
            return Err("Error de contexto GLX".into());
        }
        let gl =
            glow::Context::from_loader_function(|s| proc(CString::new(s).unwrap().as_ptr().cast()));
        Self::init(gl, Backend::Glx(session))
    }
    pub unsafe fn pipe(d: *mut Display, win: Window, node: u32) -> Result<Self, String> {
        let source = crate::pipewire::Source::open(d, win, node)?;
        let lib = Library::new("libEGL.so.1").map_err(|e| e.to_string())?;
        let proc = *lib
            .get::<GetProc>(b"eglGetProcAddress")
            .map_err(|e| e.to_string())?;
        let gl =
            glow::Context::from_loader_function(|s| proc(CString::new(s).unwrap().as_ptr().cast()));
        Self::init(gl, Backend::Pipe(source))
    }
    pub fn pipe_fd(&self) -> Option<i32> {
        match &self.backend {
            Backend::Pipe(s) => Some(s.fd),
            Backend::Glx(_) => None,
        }
    }
    pub unsafe fn receive(&mut self) -> i32 {
        self.gl.active_texture(glow::TEXTURE0);
        match &mut self.backend {
            Backend::Pipe(s) => s.next(),
            Backend::Glx(_) => -1,
        }
    }
    unsafe fn init(gl: glow::Context, backend: Backend) -> Result<Self, String> {
        let name = gl.get_parameter_string(glow::RENDERER);
        if gl.version().major < 3
            || ["llvmpipe", "softpipe", "swrast", "software", "swiftshader"]
                .iter()
                .any(|s| name.to_lowercase().contains(s))
        {
            return Err(format!("Dispositivo incompatible: {name}"));
        }
        let name = if matches!(backend, Backend::Pipe(_)) {
            format!("DMA-BUF · {name}")
        } else {
            name
        };
        let program = gl.create_program()?;
        for (kind, src) in [
            (glow::VERTEX_SHADER, include_str!("video.vert")),
            (glow::FRAGMENT_SHADER, include_str!("video.frag")),
        ] {
            let sh = gl.create_shader(kind)?;
            gl.shader_source(sh, src);
            gl.compile_shader(sh);
            if !gl.get_shader_compile_status(sh) {
                return Err(gl.get_shader_info_log(sh));
            }
            gl.attach_shader(program, sh);
            gl.delete_shader(sh);
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            return Err(gl.get_program_info_log(program));
        }
        gl.use_program(Some(program));
        gl.bind_vertex_array(Some(gl.create_vertex_array()?));
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
        for (index, label) in ["planeY", "planeU", "planeV", "panel"].iter().enumerate() {
            gl.active_texture(glow::TEXTURE0 + index as u32);
            gl.bind_texture(glow::TEXTURE_2D, Some(gl.create_texture()?));
            for (k, v) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
            }
            gl.uniform_1_i32(
                gl.get_uniform_location(program, label).as_ref(),
                index as i32,
            );
        }
        if gl.get_error() != glow::NO_ERROR {
            return Err("Error de inicialización OpenGL".into());
        }
        eprintln!("Pip2Pip Zero GPU · {name}");
        Ok(Self {
            name,
            backend,
            gl,
            program,
            shapes: [(0, 0, 0); 4],
            last_ui: None,
        })
    }
    unsafe fn upload(&mut self, index: usize, w: i32, h: i32, format: u32, data: &[u8]) {
        let gl = &self.gl;
        let (internal, bpp) = match format {
            glow::RED => (glow::R8, 1),
            glow::RG => (glow::RG8, 2),
            _ => (glow::RGBA8, 4),
        };
        assert_eq!(data.len(), (w * h * bpp) as usize);
        gl.active_texture(glow::TEXTURE0 + index as u32);
        if self.shapes[index] != (w, h, format) {
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                internal as i32,
                w,
                h,
                0,
                format,
                glow::UNSIGNED_BYTE,
                PixelUnpackData::Slice(Some(data)),
            );
            self.shapes[index] = (w, h, format);
        } else {
            gl.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                0,
                0,
                w,
                h,
                format,
                glow::UNSIGNED_BYTE,
                PixelUnpackData::Slice(Some(data)),
            );
        }
    }
    pub unsafe fn paint(
        &mut self,
        c: &mut Canvas,
        ui: &Ui,
        dec: &Decoder,
        new_frame: bool,
    ) -> bool {
        let (w, h) = match &self.backend {
            Backend::Pipe(s) => s.size,
            Backend::Glx(_) => (dec.w, dec.h),
        };
        if w == 0 || h == 0 {
            return true;
        }
        let n = (w * h) as usize;
        let (mode, bt) = if matches!(self.backend, Backend::Pipe(_)) {
            (2, 0)
        } else if let Some(data) = &dec.raw {
            if new_frame || self.shapes[0].0 == 0 {
                self.upload(0, w, h, glow::RED, &data[8..8 + n]);
                if data[4] == 1 {
                    self.upload(1, w / 2, h / 2, glow::RG, &data[8 + n..]);
                } else {
                    self.upload(1, w / 2, h / 2, glow::RED, &data[8 + n..8 + n + n / 4]);
                    self.upload(2, w / 2, h / 2, glow::RED, &data[8 + n + n / 4..])
                }
            }
            (data[4] as i32, data[5] as i32)
        } else {
            if new_frame || self.shapes[0].0 == 0 {
                self.upload(0, w, h, glow::BGRA, as_bytes(&dec.pixels));
            }
            (2, 0)
        };
        let shown = ui.shown(c.h) || ui.expiry > Instant::now();
        let subs = ui.v["subs"].as_str().unwrap_or_default();
        let overlay = shown || !subs.is_empty();
        if overlay {
            let key = if shown {
                format!(
                    "{}x{}:{}:{:?}:{}:{}:{:?}:{}",
                    c.w,
                    c.h,
                    ui.v,
                    ui.pos,
                    ui.menu,
                    ui.offset,
                    ui.opts,
                    if ui.expiry > Instant::now() {
                        &ui.toast
                    } else {
                        ""
                    }
                )
            } else {
                format!("{}x{}:{}", c.w, c.h, subs)
            };
            if self.last_ui.as_ref() != Some(&key) {
                c.buf.clear_overlay(c.w, c.h);
                ui.draw(c);
                self.upload(3, c.w, c.h, glow::BGRA, as_bytes(&c.buf));
                self.last_ui = Some(key);
            }
        }
        let g = &self.gl;
        let loc = |s| g.get_uniform_location(self.program, s);
        let ratio = (c.w * h) as f32 / (c.h * w) as f32;
        g.uniform_2_f32(loc("fit").as_ref(), ratio.max(1.), (1. / ratio).max(1.));
        g.uniform_3_i32(loc("params").as_ref(), mode, bt, overlay as i32);
        g.viewport(0, 0, c.w, c.h);
        g.draw_arrays(glow::TRIANGLES, 0, 3);
        if g.get_error() != glow::NO_ERROR {
            return false;
        }
        match &self.backend {
            Backend::Pipe(s) => s.swap(),
            Backend::Glx(s) => {
                (s.swap)(s.d, s.win);
                true
            }
        }
    }
}
fn as_bytes(data: &[u32]) -> &[u8] {
    // Every byte of a u32 is initialized. The returned view never outlives data.
    unsafe { std::slice::from_raw_parts(data.as_ptr().cast(), std::mem::size_of_val(data)) }
}
