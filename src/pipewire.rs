// Optional local module beside the executable. No PipeWire dependency on normal starts.
use libloading::Library;
use std::ffi::c_void;
use x11::xlib::{Display, Window};
type Handle = *mut c_void;
type Open = unsafe extern "C" fn(*mut Display, Window, u32) -> Handle;
type Next = unsafe extern "C" fn(Handle, *mut i32, *mut i32) -> i32;
type Get = unsafe extern "C" fn(Handle) -> i32;
type Close = unsafe extern "C" fn(Handle);
pub struct Source {
    _lib: Library,
    handle: Handle,
    close: Close,
    pub fd: i32,
    next: Next,
    swap: Get,
    pub size: (i32, i32),
}
impl Source {
    pub unsafe fn open(d: *mut Display, w: Window, node: u32) -> Result<Self, String> {
        let lib = Library::new(
            std::env::current_exe()
                .map_err(|e| e.to_string())?
                .with_file_name("libpipwire.so"),
        )
        .map_err(|e| e.to_string())?;
        macro_rules! load {
            ($sym:literal,$t:ty) => {
                *lib.get::<$t>($sym.as_bytes()).map_err(|e| e.to_string())?
            };
        }
        let open = load!("source_open", Open);
        let next = load!("source_next", Next);
        let swap = load!("source_swap", Get);
        let fd = load!("source_fd", Get);
        let close = load!("source_close", Close);
        let handle = open(d, w, node);
        if handle.is_null() {
            return Err("PipeWire/EGL".into());
        }
        Ok(Self {
            _lib: lib,
            handle,
            close,
            fd: fd(handle),
            next,
            swap,
            size: (0, 0),
        })
    }
    pub unsafe fn next(&mut self) -> i32 {
        (self.next)(self.handle, &mut self.size.0, &mut self.size.1)
    }
    pub unsafe fn swap(&self) -> bool {
        (self.swap)(self.handle) != 0
    }
}
impl Drop for Source {
    fn drop(&mut self) {
        unsafe { (self.close)(self.handle) }
    }
}
