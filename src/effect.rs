use std::f32::consts::TAU;

pub const SIZE: usize = 480;
pub const BLAST_LASTS: f32 = 0.45;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Blast,
    BlackHole,
}

pub fn draw(kind: Kind, time: f32, pixels: &mut [u32]) {
    let middle = SIZE as f32 / 2.0;
    for (row, line) in pixels.chunks_exact_mut(SIZE).enumerate() {
        for (column, pixel) in line.iter_mut().enumerate() {
            let (dx, dy) = (column as f32 + 0.5 - middle, row as f32 + 0.5 - middle);
            let far = dx.hypot(dy) / middle;
            *pixel = if far >= 1.0 {
                0
            } else {
                match kind {
                    Kind::Blast => blast(far, time / BLAST_LASTS),
                    Kind::BlackHole => black_hole(far, dy.atan2(dx), time),
                }
            };
        }
    }
}

fn blast(far: f32, time: f32) -> u32 {
    let reach = 1.0 - (1.0 - time.clamp(0.0, 1.0)).powi(3);
    let ring = (1.0 - ((far - reach * 0.9) / 0.09).abs()).max(0.0);
    let fire = (1.0 - far / (reach * 0.7 + 0.01)).clamp(0.0, 1.0);
    let fade = (1.0 - time).clamp(0.0, 1.0);
    premultiplied((255.0, 150.0 + 100.0 * fire, 60.0 + 160.0 * fire * fade), (ring + fire).min(1.0) * fade)
}

fn black_hole(far: f32, angle: f32, time: f32) -> u32 {
    let grown = (time * 5.0).min(1.0);
    let far = far / (0.2 + 0.8 * grown);
    if far >= 1.0 {
        return 0;
    }
    if far < 0.3 {
        return premultiplied((8.0, 6.0, 20.0), ((0.3 - far) * 60.0).min(1.0));
    }
    let arms = ((angle * 3.0 + time * 9.0 + 7.0 * far.ln()) % TAU).sin() * 0.5 + 0.5;
    let edge = (1.0 - (far - 0.3) / 0.7).powi(2);
    premultiplied((150.0 + 105.0 * edge, 90.0 + 110.0 * edge, 255.0), edge * (0.35 + 0.65 * arms))
}

fn premultiplied((red, green, blue): (f32, f32, f32), alpha: f32) -> u32 {
    let part = |value: f32| (value.clamp(0.0, 255.0) * alpha) as u32;
    ((alpha * 255.0) as u32) << 24 | part(red) << 16 | part(green) << 8 | part(blue)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_never_outshine_their_transparency() {
        let mut pixels = vec![0; SIZE * SIZE];
        for kind in [Kind::Blast, Kind::BlackHole] {
            for step in 0..5 {
                draw(kind, step as f32 * 0.1, &mut pixels);
                for pixel in &pixels {
                    let alpha = pixel >> 24;
                    assert!([16, 8, 0].iter().all(|shift| pixel >> shift & 255 <= alpha), "{pixel:x}");
                }
            }
        }
        assert!(pixels.iter().any(|&pixel| pixel != 0));
    }
}
