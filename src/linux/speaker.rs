use crate::sound::{Mixer, RATE};
use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread::JoinHandle;

const FRAMES: usize = 512;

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

fn open_player() -> Option<Child> {
    let rate = RATE.to_string();
    let pacat = ["--raw", "--format=s16le", "--channels=2", "--latency-msec=40", "--rate", &rate];
    let aplay = ["-q", "-t", "raw", "-f", "S16_LE", "-c", "2", "--buffer-time=60000", "-r", &rate, "-"];
    let start = |name: &str, options: &[&str]| {
        let mut player = Command::new(name);
        player.args(options).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()
    };
    start("pacat", &pacat).or_else(|| start("aplay", &aplay))
}

fn pump(mixer: &Mixer, stop: &AtomicBool) {
    let Some(mut player) = open_player() else { return };
    let mut sound = [0i16; FRAMES * 2];
    if let Some(mut input) = player.stdin.take() {
        while !stop.load(Relaxed) {
            mixer.fill(&mut sound);
            let bytes: Vec<u8> = sound.iter().flat_map(|sample| sample.to_le_bytes()).collect();
            if input.write_all(&bytes).is_err() {
                break;
            }
        }
    }
    _ = player.kill();
    _ = player.wait();
}
