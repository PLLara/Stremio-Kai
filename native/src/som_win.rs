//! Saída de som do Windows.
use super::{BLOCK, HZ};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE},
    Media::Audio::*,
    System::Threading::{CreateEventW, WaitForSingleObject},
};
const QUEUE: usize = 3;
const HEADER: u32 = size_of::<WAVEHDR>() as u32;
#[repr(C, align(8))]
struct Block {
    head: WAVEHDR,
    pcm: [i16; BLOCK],
}
pub struct Device {
    out: HWAVEOUT,
    done: HANDLE,
    // Os endereços foram entregues ao Windows, então ficam fixos no heap.
    blocks: Vec<Box<Block>>,
}
impl Device {
    pub fn open() -> Option<Self> {
        let format = WAVEFORMATEX {
            wFormatTag: 1,
            nChannels: 1,
            nSamplesPerSec: HZ as u32,
            nAvgBytesPerSec: HZ as u32 * 2,
            nBlockAlign: 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        unsafe {
            let done = CreateEventW(std::ptr::null(), 0, 0, std::ptr::null());
            let mut out = std::ptr::null_mut();
            if done.is_null()
                || waveOutOpen(
                    &mut out,
                    WAVE_MAPPER,
                    &format,
                    done as usize,
                    0,
                    CALLBACK_EVENT,
                ) != 0
            {
                CloseHandle(done);
                return None;
            }
            let mut device = Self {
                out,
                done,
                blocks: vec![],
            };
            for _ in 0..QUEUE {
                let mut b = Box::new(Block {
                    head: WAVEHDR::default(),
                    pcm: [0; BLOCK],
                });
                b.head.lpData = b.pcm.as_mut_ptr().cast();
                b.head.dwBufferLength = BLOCK as u32 * 2;
                if waveOutPrepareHeader(out, &mut b.head, HEADER) != 0 {
                    return None;
                }
                b.head.dwFlags |= WHDR_DONE;
                device.blocks.push(b);
            }
            Some(device)
        }
    }
    /// Enche os blocos livres e espera o próximo. Falso quando a saída não responde.
    pub fn feed(&mut self, mut mix: impl FnMut(&mut [i16])) -> bool {
        unsafe {
            for b in &mut self.blocks {
                // O Windows altera as marcas por fora.
                if std::ptr::read_volatile(&raw const b.head.dwFlags) & WHDR_DONE == 0 {
                    continue;
                }
                mix(&mut b.pcm);
                b.head.dwFlags &= !WHDR_DONE;
                if waveOutWrite(self.out, &mut b.head, HEADER) != 0 {
                    return false;
                }
            }
            WaitForSingleObject(self.done, 500) == 0
        }
    }
}
impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            waveOutReset(self.out);
            for b in &mut self.blocks {
                waveOutUnprepareHeader(self.out, &mut b.head, HEADER);
            }
            waveOutClose(self.out);
            CloseHandle(self.done);
        }
    }
}
