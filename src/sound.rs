use std::sync::{Arc, Mutex, MutexGuard};

pub const RATE: u32 = 44_100;
const MOST_VOICES: usize = 20;

struct Voice {
    pitch: f32,
    length: f32,
    rumble: f32,
    loud: f32,
    right: f32,
    age: f32,
    turn: f32,
    noise: u32,
    smooth: f32,
}

impl Voice {
    fn next(&mut self) -> f32 {
        let step = 1.0 / RATE as f32;
        self.age += step;
        let fade = (-self.age * 5.0 / self.length).exp();
        self.turn += (self.pitch * (0.6 + 1.4 * (-self.age * 40.0).exp())) * step;
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        let hiss = (self.noise >> 8) as f32 / 8_388_608.0 - 1.0;
        self.smooth += (hiss - self.smooth) * 0.06;
        let click = hiss * (-self.age * 350.0).exp() * 0.25;
        let body = (self.turn * std::f32::consts::TAU).sin() * (1.0 - self.rumble) + self.smooth * 3.0 * self.rumble;
        let start = (self.age * 900.0).min(1.0);
        (body * fade + click) * self.loud * start
    }
}

#[derive(Clone, Default)]
pub struct Mixer {
    voices: Arc<Mutex<Vec<Voice>>>,
}

impl Mixer {
    fn voices(&self) -> MutexGuard<'_, Vec<Voice>> {
        self.voices.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    fn play(&self, pitch: f32, length: f32, rumble: f32, loud: f32, right: f32) {
        let mut voices = self.voices();
        if voices.len() < MOST_VOICES {
            let noise = 0x9E37_79B9 ^ (pitch * 1000.0) as u32 ^ voices.len() as u32;
            voices.push(Voice { pitch, length, rumble, loud, right, age: 0.0, turn: 0.0, noise, smooth: 0.0 });
        }
    }

    pub fn thud(&self, speed: f32, size: f32, right: f32) {
        let loud = ((speed - 150.0) / 3000.0).clamp(0.02, 1.0).powf(0.8) * 0.55;
        let big = (size / 400_000.0).clamp(0.05, 2.0).sqrt();
        self.play(150.0 / (0.6 + big), 0.16 + 0.12 * big, 0.12, loud, right);
    }

    pub fn boom(&self, right: f32) {
        self.play(48.0, 0.9, 0.55, 0.9, right);
    }

    pub fn fill(&self, frames: &mut [i16]) {
        let mut voices = self.voices();
        for frame in frames.chunks_exact_mut(2) {
            let (mut left, mut right) = (0.0, 0.0);
            for voice in voices.iter_mut() {
                let sound = voice.next();
                left += sound * (1.0 - voice.right * 0.7);
                right += sound * (0.3 + voice.right * 0.7);
            }
            frame[0] = (left.tanh() * 30_000.0) as i16;
            frame[1] = (right.tanh() * 30_000.0) as i16;
        }
        voices.retain(|voice| voice.age < voice.length * 1.4);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loudest(mixer: &Mixer) -> i32 {
        let mut frames = vec![0; RATE as usize * 2 / 5];
        mixer.fill(&mut frames);
        frames.iter().map(|&sample| (sample as i32).abs()).max().unwrap()
    }

    #[test]
    fn harder_hits_are_louder_and_everything_fades() {
        let mixer = Mixer::default();
        assert_eq!(loudest(&mixer), 0);
        mixer.thud(400.0, 200_000.0, 0.5);
        let soft = loudest(&mixer);
        for _ in 0..10 {
            loudest(&mixer);
        }
        assert_eq!(loudest(&mixer), 0);
        mixer.thud(3500.0, 200_000.0, 0.5);
        assert!(loudest(&mixer) > soft * 3 && soft > 100);
    }

    #[test]
    fn a_big_crash_never_piles_up_too_many_sounds() {
        let mixer = Mixer::default();
        for _ in 0..200 {
            mixer.thud(4000.0, 900_000.0, 0.2);
        }
        assert_eq!(mixer.voices().len(), MOST_VOICES);
        assert!(loudest(&mixer) <= 30_000);
    }
}
