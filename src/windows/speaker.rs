use crate::sound::{Mixer, RATE};
use std::ptr::null_mut;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread::JoinHandle;
use std::time::Duration;
use windows_sys::Win32::Media::Audio::*;

const FRAMES: usize = 512;
const BUFFERS: usize = 4;

pub struct Speaker {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Speaker {
    pub fn play(mixer: Mixer) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let thread = std::thread::spawn(move || pump(&mixer, &stopped));
        Self { stop, thread: Some(thread) }
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(thread) = self.thread.take() {
            _ = thread.join();
        }
    }
}

fn pump(mixer: &Mixer, stop: &AtomicBool) {
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 2,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * 4,
        nBlockAlign: 4,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let size = size_of::<WAVEHDR>() as u32;
    unsafe {
        let mut speaker = null_mut();
        if waveOutOpen(&mut speaker, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) != 0 {
            return;
        }
        let mut sounds = vec![[0i16; FRAMES * 2]; BUFFERS];
        let mut headers: Vec<WAVEHDR> = sounds
            .iter_mut()
            .map(|sound| WAVEHDR {
                lpData: sound.as_mut_ptr().cast(),
                dwBufferLength: (FRAMES * 4) as u32,
                ..Default::default()
            })
            .collect();
        for header in &mut headers {
            waveOutPrepareHeader(speaker, header, size);
            waveOutWrite(speaker, header, size);
        }
        while !stop.load(Relaxed) {
            for (header, sound) in headers.iter_mut().zip(&mut sounds) {
                if (&raw const header.dwFlags).read_volatile() & WHDR_DONE != 0 {
                    mixer.fill(sound);
                    waveOutWrite(speaker, header, size);
                }
            }
            std::thread::sleep(Duration::from_millis(3));
        }
        waveOutReset(speaker);
        for header in &mut headers {
            waveOutUnprepareHeader(speaker, header, size);
        }
        waveOutClose(speaker);
    }
}
