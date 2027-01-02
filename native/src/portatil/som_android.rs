//! Saída de som do Android, pelo AAudio que já vem no sistema.
use super::{BLOCK, HZ};
use std::{ffi::c_void, ptr::null_mut};

#[link(name = "aaudio")]
unsafe extern "C" {
    fn AAudio_createStreamBuilder(builder: *mut *mut c_void) -> i32;
    fn AAudioStreamBuilder_setSampleRate(builder: *mut c_void, rate: i32);
    fn AAudioStreamBuilder_setChannelCount(builder: *mut c_void, count: i32);
    fn AAudioStreamBuilder_setFormat(builder: *mut c_void, format: i32);
    fn AAudioStreamBuilder_setPerformanceMode(builder: *mut c_void, mode: i32);
    fn AAudioStreamBuilder_openStream(builder: *mut c_void, stream: *mut *mut c_void) -> i32;
    fn AAudioStreamBuilder_delete(builder: *mut c_void) -> i32;
    fn AAudioStream_requestStart(stream: *mut c_void) -> i32;
    fn AAudioStream_write(s: *mut c_void, data: *const c_void, frames: i32, wait: i64) -> i32;
    fn AAudioStream_close(stream: *mut c_void) -> i32;
}
pub struct Device {
    stream: *mut c_void,
    pcm: [i16; BLOCK],
}
impl Device {
    pub fn open() -> Option<Self> {
        let (mut builder, mut stream) = (null_mut(), null_mut());
        // SAFETY: o construtor só é usado se foi criado, e some antes de sair daqui.
        unsafe {
            if AAudio_createStreamBuilder(&mut builder) != 0 {
                return None;
            }
            AAudioStreamBuilder_setSampleRate(builder, HZ as i32);
            AAudioStreamBuilder_setChannelCount(builder, 1);
            AAudioStreamBuilder_setFormat(builder, 1);
            AAudioStreamBuilder_setPerformanceMode(builder, 12);
            let opened = AAudioStreamBuilder_openStream(builder, &mut stream);
            AAudioStreamBuilder_delete(builder);
            if opened != 0 {
                return None;
            }
            let device = Self {
                stream,
                pcm: [0; BLOCK],
            };
            (AAudioStream_requestStart(stream) == 0).then_some(device)
        }
    }
    pub fn feed(&mut self, mut mix: impl FnMut(&mut [i16])) -> bool {
        mix(&mut self.pcm);
        let n = BLOCK as i32;
        // Espera até meio segundo por espaço, como no Windows.
        unsafe { AAudioStream_write(self.stream, self.pcm.as_ptr().cast(), n, 500_000_000) == n }
    }
}
impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            AAudioStream_close(self.stream);
        }
    }
}
