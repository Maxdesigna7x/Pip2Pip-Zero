// Reuse a single private MIT-SHM image. XSync fences the server read before the
// client writes the same memory again. Fall back to XPutImage without MIT-SHM.
use std::{
    ops::{Deref, DerefMut},
    ptr,
};
use x11::{xlib::*, xshm::*};
#[link(name = "Xext")]
extern "C" {}
#[derive(Default)]
pub struct Surface {
    heap: Vec<u32>,
    image: Option<Image>,
}
struct Image {
    d: *mut Display,
    im: *mut XImage,
    seg: Box<XShmSegmentInfo>,
    w: i32,
    h: i32,
}
impl Image {
    unsafe fn new(d: *mut Display, w: i32, h: i32) -> Option<Self> {
        if w < 1 || h < 1 || w > 8192 || h > 8192 || XShmQueryExtension(d) == 0 {
            return None;
        }
        let s = XDefaultScreen(d);
        let mut seg: Box<XShmSegmentInfo> = Box::new(std::mem::zeroed());
        let im = XShmCreateImage(
            d,
            XDefaultVisual(d, s),
            24,
            ZPixmap,
            ptr::null_mut(),
            &mut *seg,
            w as u32,
            h as u32,
        );
        if im.is_null() {
            return None;
        }
        if (*im).bits_per_pixel != 32 || (*im).bytes_per_line != 4 * w {
            XDestroyImage(im);
            return None;
        }
        seg.shmid = libc::shmget(
            libc::IPC_PRIVATE,
            (w * h * 4) as usize,
            libc::IPC_CREAT | 0o600,
        );
        if seg.shmid < 0 {
            XDestroyImage(im);
            return None;
        }
        seg.shmaddr = libc::shmat(seg.shmid, ptr::null(), 0).cast();
        // Linux keeps a marked segment alive until its last attachment disappears.
        libc::shmctl(seg.shmid, libc::IPC_RMID, ptr::null_mut());
        if seg.shmaddr as isize == -1 {
            XDestroyImage(im);
            return None;
        }
        seg.readOnly = True;
        if XShmAttach(d, &mut *seg) == 0 {
            libc::shmdt(seg.shmaddr.cast());
            XDestroyImage(im);
            return None;
        }
        (*im).data = seg.shmaddr;
        Some(Self { d, im, seg, w, h })
    }
}
impl Drop for Image {
    fn drop(&mut self) {
        unsafe {
            XShmDetach(self.d, &mut *self.seg);
            (*self.im).data = ptr::null_mut();
            XDestroyImage(self.im);
            libc::shmdt(self.seg.shmaddr.cast());
        }
    }
}
impl Surface {
    pub fn clear_overlay(&mut self, w: i32, h: i32) {
        self.heap.resize((w * h) as usize, 0);
        self.heap.fill(0);
    }
    // Caller keeps the display alive longer than this surface.
    pub unsafe fn prepare(&mut self, d: *mut Display, w: i32, h: i32) {
        if self.image.as_ref().is_some_and(|i| i.w == w && i.h == h) {
            return;
        }
        if self.heap.is_empty() {
            self.image = Image::new(d, w, h)
        }
        if self.image.is_none() {
            self.heap.resize((w * h) as usize, 0)
        }
    }
    pub unsafe fn present(&self, win: Window, gc: GC) -> bool {
        if let Some(i) = &self.image {
            XShmPutImage(
                i.d, win, gc, i.im, 0, 0, 0, 0, i.w as u32, i.h as u32, False,
            );
            XSync(i.d, False);
            true
        } else {
            false
        }
    }
}
impl Deref for Surface {
    type Target = [u32];
    fn deref(&self) -> &[u32] {
        if let Some(i) = &self.image {
            unsafe { std::slice::from_raw_parts(i.seg.shmaddr.cast(), (i.w * i.h) as usize) }
        } else {
            &self.heap
        }
    }
}
impl DerefMut for Surface {
    fn deref_mut(&mut self) -> &mut [u32] {
        if let Some(i) = &self.image {
            unsafe { std::slice::from_raw_parts_mut(i.seg.shmaddr.cast(), (i.w * i.h) as usize) }
        } else {
            &mut self.heap
        }
    }
}
