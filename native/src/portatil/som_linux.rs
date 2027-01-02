//! Saída de som do Linux, pela ALSA. Ela é procurada na hora: sem ela o aplicativo abre mudo.
use super::{BLOCK, HZ};
use libloading::{Library, Symbol};
use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};

pub struct Device {
    alsa: Library,
    pcm: *mut c_void,
    data: [i16; BLOCK],
}
type Open = unsafe extern "C" fn(*mut *mut c_void, *const c_char, c_int, c_int) -> c_int;
type Params =
    unsafe extern "C" fn(*mut c_void, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int;
type Write = unsafe extern "C" fn(*mut c_void, *const c_void, c_ulong) -> c_long;
type Recover = unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int;
type Close = unsafe extern "C" fn(*mut c_void) -> c_int;

impl Device {
    pub fn open() -> Option<Self> {
        // SAFETY: as assinaturas são as da ALSA e a biblioteca vive junto com a saída aberta.
        unsafe {
            let alsa = Library::new("libasound.so.2").ok()?;
            let mut device = Self {
                pcm: std::ptr::null_mut(),
                data: [0; BLOCK],
                alsa,
            };
            let open: Symbol<Open> = device.alsa.get(b"snd_pcm_open\0").ok()?;
            let mut pcm = std::ptr::null_mut();
            if open(&mut pcm, c"default".as_ptr(), 0, 0) < 0 {
                return None;
            }
            device.pcm = pcm;
            let set: Symbol<Params> = device.alsa.get(b"snd_pcm_set_params\0").ok()?;
            // 16 bits, intercalado, um canal, 30 ms de fila.
            (set(pcm, 2, 3, 1, HZ as c_uint, 1, 30_000) >= 0).then_some(())?;
            Some(device)
        }
    }
    pub fn feed(&mut self, mut mix: impl FnMut(&mut [i16])) -> bool {
        mix(&mut self.data);
        unsafe {
            let Ok(write) = self.alsa.get::<Write>(b"snd_pcm_writei\0") else {
                return false;
            };
            let n = write(self.pcm, self.data.as_ptr().cast(), BLOCK as c_ulong);
            n >= 0
                || self
                    .alsa
                    .get::<Recover>(b"snd_pcm_recover\0")
                    .is_ok_and(|recover| recover(self.pcm, n as c_int, 1) >= 0)
        }
    }
}
impl Drop for Device {
    fn drop(&mut self) {
        if !self.pcm.is_null()
            && let Ok(close) = unsafe { self.alsa.get::<Close>(b"snd_pcm_close\0") }
        {
            unsafe { close(self.pcm) };
        }
    }
}
