// Local change: a minimal EGL surface, so the femtovg renderer used on the other platforms also draws here.
use crate::AndroidApp;
use crate::ndk;
use core::ffi::{CStr, c_char, c_void};
use i_slint_renderer_femtovg::opengl::OpenGLInterface;
use std::{num::NonZeroU32, ptr::null_mut};

type Ptr = *mut c_void;
type Error = Box<dyn std::error::Error + Send + Sync>;

#[link(name = "EGL")]
unsafe extern "C" {
    fn eglGetDisplay(native: Ptr) -> Ptr;
    fn eglInitialize(display: Ptr, major: *mut i32, minor: *mut i32) -> u32;
    fn eglChooseConfig(d: Ptr, attribs: *const i32, configs: *mut Ptr, size: i32, n: *mut i32) -> u32;
    fn eglGetConfigAttrib(d: Ptr, config: Ptr, attribute: i32, value: *mut i32) -> u32;
    fn eglCreateContext(d: Ptr, config: Ptr, share: Ptr, attribs: *const i32) -> Ptr;
    fn eglCreateWindowSurface(d: Ptr, config: Ptr, window: Ptr, attribs: *const i32) -> Ptr;
    fn eglMakeCurrent(d: Ptr, draw: Ptr, read: Ptr, context: Ptr) -> u32;
    fn eglGetCurrentContext() -> Ptr;
    fn eglSwapBuffers(d: Ptr, surface: Ptr) -> u32;
    fn eglDestroySurface(d: Ptr, surface: Ptr) -> u32;
    fn eglDestroyContext(d: Ptr, context: Ptr) -> u32;
    fn eglGetError() -> i32;
    fn eglGetProcAddress(name: *const c_char) -> *const c_void;
}
#[link(name = "GLESv2")]
unsafe extern "C" {}
unsafe extern "C" {
    fn dlsym(handle: Ptr, name: *const c_char) -> *const c_void;
}

pub struct Surface {
    display: Ptr,
    surface: Ptr,
    context: Ptr,
    /// The surface draws into this window, so it has to outlive it.
    _window: ndk::native_window::NativeWindow,
}

fn failure(what: &str) -> Error {
    format!("{what}: EGL 0x{:x}", unsafe { eglGetError() }).into()
}

impl Surface {
    pub fn new(app: &AndroidApp) -> Result<Self, Error> {
        let window = app.native_window().ok_or("no native window")?;
        // SAFETY: the calls below receive live handles and buffers that outlive them.
        unsafe {
            let display = eglGetDisplay(null_mut());
            if eglInitialize(display, null_mut(), null_mut()) == 0 {
                return Err(failure("eglInitialize"));
            }
            const ALPHA: i32 = 0x3021;
            const SAMPLES: i32 = 0x3031;
            // RGBA 8888, 8 bits of stencil for paths, on a window, for OpenGL ES 2 or newer.
            let want =
                [0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3026, 8, 0x3033, 4, 0x3040, 4, 0x3038];
            let mut configs = [null_mut(); 64];
            let mut n = 0;
            eglChooseConfig(display, want.as_ptr(), configs.as_mut_ptr(), 64, &mut n);
            let read = |config, name| {
                let mut value = 0;
                eglGetConfigAttrib(display, config, name, &mut value);
                value
            };
            let config = *configs[..n as usize]
                .iter()
                .min_by_key(|c| (read(**c, SAMPLES), (read(**c, ALPHA) - 8).abs()))
                .ok_or_else(|| failure("eglChooseConfig"))?;
            let context = [3, 2]
                .into_iter()
                .map(|version| {
                    eglCreateContext(display, config, null_mut(), [0x3098, version, 0x3038].as_ptr())
                })
                .find(|c| !c.is_null())
                .ok_or_else(|| failure("eglCreateContext"))?;
            let surface = eglCreateWindowSurface(
                display,
                config,
                window.ptr().as_ptr().cast(),
                [0x3038].as_ptr(),
            );
            if surface.is_null() {
                let e = failure("eglCreateWindowSurface");
                eglDestroyContext(display, context);
                return Err(e);
            }
            let this = Self { display, surface, context, _window: window };
            this.ensure_current()?;
            Ok(this)
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        // The display is shared by the whole process, so it stays initialized.
        unsafe {
            if eglGetCurrentContext() == self.context {
                eglMakeCurrent(self.display, null_mut(), null_mut(), null_mut());
            }
            eglDestroySurface(self.display, self.surface);
            eglDestroyContext(self.display, self.context);
        }
    }
}
unsafe impl OpenGLInterface for Surface {
    fn ensure_current(&self) -> Result<(), Error> {
        unsafe {
            if eglGetCurrentContext() != self.context
                && eglMakeCurrent(self.display, self.surface, self.surface, self.context) == 0
            {
                return Err(failure("eglMakeCurrent"));
            }
        }
        Ok(())
    }
    fn swap_buffers(&self) -> Result<(), Error> {
        match unsafe { eglSwapBuffers(self.display, self.surface) } {
            0 => Err(failure("eglSwapBuffers")),
            _ => Ok(()),
        }
    }
    fn resize(&self, _: NonZeroU32, _: NonZeroU32) -> Result<(), Error> {
        Ok(())
    }
    fn get_proc_address(&self, name: &CStr) -> *const c_void {
        unsafe {
            let p = eglGetProcAddress(name.as_ptr());
            if p.is_null() { dlsym(null_mut(), name.as_ptr()) } else { p }
        }
    }
}
