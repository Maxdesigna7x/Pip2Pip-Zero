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
    pub(crate) raw: Option<tungstenite::Bytes>,
    pub(crate) pixels: Vec<u32>,
    pub(crate) w: i32,
    pub(crate) h: i32,
}
impl Decoder {
    pub fn new() -> Self {
        let handle = unsafe { tjInitDecompress() };
        assert!(!handle.is_null());
        Self {
            handle,
            jpeg: vec![],
            raw: None,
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
            self.raw = None;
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
    pub fn render(&mut self, dst: &mut [u32], width: i32, height: i32) {
        assert!(width > 0 && height > 0 && dst.len() == width as usize * height as usize);
        if self.w == 0 {
            dst.fill(0);
            return;
        }
        if let Some(raw) = &self.raw {
            if self.w == width && self.h == height {
                convert(raw, self.w, self.h, dst);
                return;
            }
            self.pixels.resize((self.w * self.h) as usize, 0);
            convert(raw, self.w, self.h, &mut self.pixels);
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

#[link(name = "yuv")]
extern "C" {
    static kYuvH709Constants: u8;
    static kYuvI601Constants: u8;
    fn NV12ToARGBMatrix(
        y: *const u8,
        ys: i32,
        uv: *const u8,
        uvs: i32,
        dst: *mut u8,
        ds: i32,
        matrix: *const u8,
        w: i32,
        h: i32,
    ) -> i32;
    fn I420ToARGB(
        y: *const u8,
        ys: i32,
        u: *const u8,
        us: i32,
        v: *const u8,
        vs: i32,
        dst: *mut u8,
        ds: i32,
        w: i32,
        h: i32,
    ) -> i32;
    fn H420ToARGB(
        y: *const u8,
        ys: i32,
        u: *const u8,
        us: i32,
        v: *const u8,
        vs: i32,
        dst: *mut u8,
        ds: i32,
        w: i32,
        h: i32,
    ) -> i32;
}
impl Decoder {
    pub fn raw(&mut self, b: tungstenite::Bytes) -> bool {
        if b.len() < 8 {
            return false;
        }
        let w = u16::from_le_bytes([b[0], b[1]]) as i32;
        let h = u16::from_le_bytes([b[2], b[3]]) as i32;
        if !(2..=1920).contains(&w)
            || !(2..=1080).contains(&h)
            || w % 2 != 0
            || h % 2 != 0
            || b[4] > 1
        {
            return false;
        }
        let n = (w * h) as usize;
        if b.len() != 8 + n + n / 2 {
            return false;
        }
        self.raw = Some(b);
        self.w = w;
        self.h = h;
        true
    }
}
fn convert(b: &[u8], w: i32, h: i32, pixels: &mut [u32]) {
    let n = (w * h) as usize;
    assert!(pixels.len() == n && b.len() == 8 + n + n / 2);
    let dst = pixels.as_mut_ptr().cast();
    let y = b[8..].as_ptr();
    let u = b[8 + n..].as_ptr();
    let v = b[8 + n + n / 4..].as_ptr();
    // Packed, even dimensions and exact 4:2:0 length checked above.
    let code = unsafe {
        if b[4] == 1 {
            NV12ToARGBMatrix(
                y,
                w,
                u,
                w,
                dst,
                w * 4,
                if b[5] == 1 {
                    &kYuvH709Constants
                } else {
                    &kYuvI601Constants
                },
                w,
                h,
            )
        } else {
            let f = if b[5] == 1 { H420ToARGB } else { I420ToARGB };
            f(y, w, u, w / 2, v, w / 2, dst, w * 4, w, h)
        }
    };
    if code != 0 {
        pixels.fill(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_planes_are_rejected() {
        let mut d = Decoder::new();
        for (w, h, kind) in [(0, 2, 0), (3, 2, 0), (2, 2, 2), (4, 4, 0), (2, 4, 1)] {
            let mut b = vec![w, 0, h, 0, kind, 0, 0, 0];
            b.extend([16, 16, 16, 16, 128, 128]);
            assert!(!d.raw(b.into()));
        }
    }
    #[test]
    fn both_layouts_decode_black_and_white() {
        let mut d = Decoder::new();
        for kind in [0, 1] {
            for matrix in [0, 1] {
                let b = vec![2, 0, 2, 0, kind, matrix, 0, 0, 16, 235, 235, 16, 128, 128];
                assert!(d.raw(b.into()));
                let mut out = [0; 4];
                d.render(&mut out, 2, 2);
                assert_eq!(out[0] & 0xffffff, 0);
                assert_eq!(out[1] & 0xffffff, 0xffffff);
                let mut larger = [0; 16];
                d.render(&mut larger, 4, 4);
                // Bilinear scaling in libyuv uses fixed-point interpolation.
                for shift in [0, 8, 16] {
                    assert!((larger[3] >> shift) & 255 >= 252);
                }
            }
        }
    }
}
