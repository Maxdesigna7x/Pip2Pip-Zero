use base64::{engine::general_purpose::STANDARD, Engine};
use std::ffi::c_void;
#[link(name = "turbojpeg")]
extern "C" {
    fn tjInitDecompress() -> *mut c_void;
    fn tjDestroy(handle: *mut c_void) -> i32;
    fn tjDecompressHeader3(
        handle: *mut c_void,
        src: *const u8,
        len: usize,
        w: *mut i32,
        h: *mut i32,
        sub: *mut i32,
        color: *mut i32,
    ) -> i32;
    fn tjDecompress2(
        handle: *mut c_void,
        src: *const u8,
        len: usize,
        dst: *mut u8,
        w: i32,
        pitch: i32,
        h: i32,
        format: i32,
        flags: i32,
    ) -> i32;
}
#[link(name = "yuv")]
extern "C" {
    fn ARGBScale(
        src: *const u8,
        stride: i32,
        w: i32,
        h: i32,
        dst: *mut u8,
        pitch: i32,
        width: i32,
        height: i32,
        filter: i32,
    ) -> i32;
}
pub struct Decoder {
    handle: *mut c_void,
    jpeg: Vec<u8>,
    pixels: Vec<u32>,
    w: i32,
    h: i32,
}
impl Decoder {
    pub fn new() -> Self {
        let handle = unsafe { tjInitDecompress() };
        assert!(!handle.is_null());
        Self {
            handle,
            jpeg: vec![],
            pixels: vec![],
            w: 0,
            h: 0,
        }
    }
    pub fn read(&mut self, data: &str) -> bool {
        self.jpeg.clear();
        if STANDARD
            .decode_vec(
                data.trim_start_matches("data:image/jpeg;base64,"),
                &mut self.jpeg,
            )
            .is_err()
        {
            return false;
        }
        let (mut w, mut h, mut sub, mut color) = (0, 0, 0, 0);
        let (p, n) = (self.jpeg.as_ptr(), self.jpeg.len());
        // TurboJPEG receives an exact BGRX buffer only after validating the header.
        unsafe {
            if tjDecompressHeader3(self.handle, p, n, &mut w, &mut h, &mut sub, &mut color) != 0
                || !(1..=1920).contains(&w)
                || !(1..=1080).contains(&h)
            {
                return false;
            }
            self.pixels.resize((w * h) as usize, 0);
            self.w = 0;
            if tjDecompress2(
                self.handle,
                p,
                n,
                self.pixels.as_mut_ptr().cast(),
                w,
                w * 4,
                h,
                3,
                0,
            ) != 0
            {
                return false;
            }
            self.w = w;
            self.h = h;
            true
        }
    }
    pub fn render(&self, dst: &mut [u32], width: i32, height: i32) {
        assert!(width > 0 && height > 0 && dst.len() == width as usize * height as usize);
        if self.w == 0 {
            dst.fill(0);
            return;
        }
        let w = width.min((height * self.w / self.h).max(1));
        let h = height.min((width * self.h / self.w).max(1));
        if w != width || h != height {
            dst.fill(0)
        }
        let off = ((height - h) / 2 * width + (width - w) / 2) as usize;
        // The centered rectangle always fits the full destination stride.
        unsafe {
            ARGBScale(
                self.pixels.as_ptr().cast(),
                self.w * 4,
                self.w,
                self.h,
                dst[off..].as_mut_ptr().cast(),
                width * 4,
                w,
                h,
                2,
            );
        }
    }
}
impl Drop for Decoder {
    fn drop(&mut self) {
        unsafe {
            tjDestroy(self.handle);
        }
    }
}
#[test]
fn rejects_bad_frame() {
    let mut d = Decoder::new();
    assert!(!d.read("AAAA"));
    assert!(!d.read("@"));
    let mut out = [1; 4];
    d.render(&mut out, 2, 2);
    assert_eq!(out, [0; 4]);
}
