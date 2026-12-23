use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

pub const SIZE: usize = 512;
pub const BLAST_LASTS: f32 = 0.6;

const MIDDLE: f32 = SIZE as f32 / 2.0;
const INK: u32 = 0x17152B;
const CREAM: u32 = 0xFFF6E5;
const TOMATO: u32 = 0xFF5A4E;
const SUN: u32 = 0xFFC93C;
const SKY: u32 = 0x4CC9F0;
const VIOLET: u32 = 0x7B5CFF;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Blast,
    BlackHole,
}

pub fn draw(kind: Kind, time: f32, pixels: &mut [u32]) {
    pixels.fill(0);
    let mut canvas = Canvas(pixels);
    match kind {
        Kind::Blast => blast(&mut canvas, (time / BLAST_LASTS).clamp(0.0, 1.0)),
        Kind::BlackHole => black_hole(&mut canvas, time.max(0.0)),
    }
}

struct Canvas<'a>(&'a mut [u32]);

#[derive(Clone, Copy)]
struct Spot {
    x: f32,
    y: f32,
    far: f32,
    angle: f32,
    log: f32,
}

fn spots() -> &'static [Spot] {
    static SPOTS: OnceLock<Vec<Spot>> = OnceLock::new();
    SPOTS.get_or_init(|| {
        (0..SIZE * SIZE)
            .map(|index| {
                let x = (index % SIZE) as f32 + 0.5 - MIDDLE;
                let y = (index / SIZE) as f32 + 0.5 - MIDDLE;
                let far = x.hypot(y);
                Spot { x, y, far, angle: y.atan2(x), log: far.max(1.0).ln() }
            })
            .collect()
    })
}

impl Canvas<'_> {
    fn each(&mut self, (x, y): (f32, f32), inner: f32, outer: f32, mut work: impl FnMut(&mut u32, Spot)) {
        let clip = |value: f32| (value + MIDDLE).clamp(0.0, SIZE as f32) as usize;
        let spots = spots();
        for row in clip(y - outer)..clip(y + outer + 1.0) {
            let down = (row as f32 + 0.5 - MIDDLE - y).abs();
            let wide = (outer * outer - down * down).max(0.0).sqrt();
            let gap = (inner * inner - down * down).max(0.0).sqrt();
            let (from, to) = (clip(x - wide), clip(x + wide + 1.0));
            let spans =
                if gap > 1.0 { [(from, clip(x - gap + 1.0)), (clip(x + gap), to)] } else { [(from, to), (0, 0)] };
            for (from, to) in spans {
                if from < to {
                    let span = row * SIZE + from..row * SIZE + to;
                    for (pixel, &spot) in self.0[span.clone()].iter_mut().zip(&spots[span]) {
                        work(pixel, spot);
                    }
                }
            }
        }
    }

    fn paint(&mut self, centre: (f32, f32), reach: f32, colour: u32, opacity: f32, edge: impl Fn(Spot) -> f32) {
        if opacity <= 0.0 || reach <= 0.0 {
            return;
        }
        self.each(centre, 0.0, reach + 1.0, |pixel, spot| lay(pixel, colour, edge(spot), opacity));
    }

    fn ring(&mut self, radius: f32, thick: f32, colour: u32, opacity: f32) {
        self.each((0.0, 0.0), radius - thick - 1.0, radius + thick + 1.0, |pixel, spot| {
            lay(pixel, colour, (spot.far - radius).abs() - thick, opacity);
        });
    }

    fn disc(&mut self, (x, y): (f32, f32), radius: f32, colour: u32, opacity: f32) {
        self.paint((x, y), radius, colour, opacity, |spot| length(spot.x - x, spot.y - y) - radius);
    }

    fn block(&mut self, centre: (f32, f32), turn: (f32, f32), half: (f32, f32), round: f32, colour: u32, fade: f32) {
        let ((x, y), (sine, cosine), (wide, tall)) = (centre, turn, half);
        self.paint(centre, wide.hypot(tall), colour, fade, |spot| {
            let (dx, dy) = (spot.x - x, spot.y - y);
            let across = (dx * cosine + dy * sine).abs() - wide + round;
            let down = (dy * cosine - dx * sine).abs() - tall + round;
            length(across.max(0.0), down.max(0.0)) + across.max(down).min(0.0) - round
        });
    }

    fn tiny_window(&mut self, (x, y): (f32, f32), angle: f32, (wide, tall): (f32, f32), colour: u32, fade: f32) {
        if wide < 3.0 || tall < 3.0 {
            return;
        }
        let turn = angle.sin_cos();
        let edge = (wide * 0.16).clamp(1.5, 4.0);
        let down = |by: f32| (x - turn.0 * by, y + turn.1 * by);
        self.block((x, y), turn, (wide + edge, tall + edge), edge * 2.0, INK, fade);
        self.block((x, y), turn, (wide, tall), edge, colour, fade);
        self.block(down(tall * 0.3), turn, (wide - edge * 0.6, tall * 0.55), edge * 0.5, CREAM, fade);
    }

    fn eye(&mut self, at: (f32, f32), radius: f32, look: (f32, f32), open: f32) {
        self.paint(at, radius, CREAM, 1.0, |spot| {
            let (dx, dy) = (spot.x - at.0, (spot.y - at.1) / open);
            (length(dx, dy) - radius) * open
        });
        if open > 0.5 {
            self.disc((at.0 + look.0 * radius * 0.45, at.1 + look.1 * radius * 0.45), radius * 0.46, INK, 1.0);
        }
    }
}

fn over(under: u32, colour: u32, alpha: u32) -> u32 {
    let top = colour | 0xFF00_0000;
    if alpha >= 255 {
        return top;
    }
    let mix = |shift: u32| {
        let pair = (top >> shift & 0x00FF_00FF) * alpha + (under >> shift & 0x00FF_00FF) * (255 - alpha) + 0x0080_0080;
        ((pair + (pair >> 8 & 0x00FF_00FF)) >> 8 & 0x00FF_00FF) << shift
    };
    mix(0) | mix(8)
}

fn lay(pixel: &mut u32, colour: u32, edge: f32, opacity: f32) {
    let cover = (0.5 - edge).min(1.0);
    if cover > 0.0 {
        *pixel = over(*pixel, colour, (cover * opacity.min(1.0) * 255.0) as u32);
    }
}

fn length(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

fn part(value: f32) -> f32 {
    value - (value as i32) as f32
}

fn scatter(index: u32) -> f32 {
    (index as f32 * 0.618_034 + 0.13).fract()
}

struct Star {
    radius: f32,
    points: f32,
    lean: f32,
}

impl Star {
    fn edge(&self, spot: Spot) -> f32 {
        const DEPTH: f32 = 0.3;
        if spot.far < self.radius * (1.0 - DEPTH) - 12.0 {
            return -12.0;
        }
        let turns = (spot.angle + self.lean) / TAU * self.points + 64.0;
        let tooth = (part(turns) * 2.0 - 1.0).abs();
        let long = 1.0 - 0.07 * (turns as u32 % 3) as f32;
        let edge = self.radius * (1.0 - DEPTH + DEPTH * tooth * tooth * long);
        let slope = self.radius * DEPTH * self.points / PI / spot.far.max(1.0) * tooth;
        (spot.far - edge) / (1.0 + slope * slope).sqrt()
    }
}

fn starburst(canvas: &mut Canvas, size: f32, hole: f32, lean: f32, fade: f32) {
    if size <= hole {
        return;
    }
    let flame = Star { radius: size, points: 13.0, lean };
    let heart = Star { radius: size * 0.74, points: 11.0, lean: -lean };
    let white = Star { radius: size * 0.46, points: 9.0, lean: lean * 2.0 };
    canvas.each((0.0, 0.0), hole - 1.0, size + 11.0, |pixel, spot| {
        let outer = flame.edge(spot);
        if outer >= 9.5 {
            return;
        }
        let gap = hole - spot.far;
        lay(pixel, INK, (outer - 9.0).max(gap), fade);
        lay(pixel, TOMATO, outer.max(gap + 7.0), fade);
        if spot.far < heart.radius + 1.0 {
            lay(pixel, SUN, heart.edge(spot).max(gap + hole * 0.12 + 7.0), fade);
        }
        if spot.far < white.radius + 1.0 {
            lay(pixel, CREAM, white.edge(spot).max(gap + hole * 0.3 + 7.0), fade);
        }
    });
}

fn blast(canvas: &mut Canvas, time: f32) {
    let burst = 1.0 - (1.0 - time).powi(4);
    let fade = ((1.0 - time) * 3.2).min(1.0);
    let ring = MIDDLE * (0.2 + 0.77 * burst);
    let thick = 15.0 * (1.0 - time);
    let lean = time * 0.5;

    if thick > 0.5 {
        canvas.ring(ring, thick + 4.0, INK, fade * 0.9);
        canvas.ring(ring, thick, CREAM, fade);
    }

    let size = MIDDLE * (0.26 + 0.48 * burst);
    let hole = size * ((time - 0.3) * 1.7).max(0.0);
    starburst(canvas, size, hole, lean, ((1.0 - time) * 2.6).min(1.0));

    let colours = [SKY, SUN, VIOLET, TOMATO, CREAM];
    for index in 0..11 {
        let angle = (index as f32 + scatter(index) * 0.7) / 11.0 * TAU;
        let distance = MIDDLE * burst * (0.55 + 0.33 * scatter(index + 3));
        let drop = 34.0 * time * time;
        let at = (angle.cos() * distance, angle.sin() * distance + drop);
        let spin = angle + time * (5.0 + 5.0 * scatter(index + 7)) * if index % 2 == 0 { 1.0 } else { -1.0 };
        let grow = (0.75 + 0.55 * scatter(index + 1)) * (1.0 - time * 0.45);
        canvas.tiny_window(at, spin, (21.0 * grow, 16.0 * grow), colours[index as usize % 5], fade);
    }

    for index in 0..9 {
        let angle = (index as f32 + 0.5) / 9.0 * TAU + 0.2;
        let near = MIDDLE * (0.3 + 0.55 * burst);
        let long = 26.0 * (1.0 - time);
        let at = (angle.cos() * near, angle.sin() * near);
        let turn = angle.sin_cos();
        canvas.block(at, turn, (long + 3.0, 7.0), 7.0, INK, fade * 0.8);
        canvas.block(at, turn, (long, 4.0), 4.0, SUN, fade);
    }
}

struct Arms {
    colour: u32,
    count: f32,
    twist: f32,
    speed: f32,
    share: f32,
    reach: f32,
    thin: f32,
}

impl Arms {
    fn lay(&self, pixel: &mut u32, spot: Spot, core: f32, time: f32) {
        if spot.far >= self.reach + 5.0 {
            return;
        }
        let out = ((spot.far - core) / (self.reach - core)).clamp(0.0, 1.0);
        let phase = (spot.angle * self.count + spot.log * self.twist + time * self.speed) / TAU + 64.0;
        let off = (part(phase) - 0.5).abs() * TAU;
        let half = self.share * PI * (1.0 - out * out);
        let scale = spot.far * self.thin;
        if (off - half) * scale >= 0.5 + 4.5 * (1.0 - out) {
            return;
        }
        lay(pixel, INK, (off - half) * scale - 4.0 * (1.0 - out) - 0.5, 1.0);
        lay(pixel, self.colour, (off - half) * scale, 1.0);
    }
}

fn black_hole(canvas: &mut Canvas, time: f32) {
    let grown = (time * 3.5).min(1.0);
    let pop = 1.0 + (grown * PI).sin() * 0.14;
    let reach = MIDDLE * 0.96 * (0.25 + 0.75 * grown) * pop.min(1.04);
    let core = MIDDLE * 0.25 * grown.sqrt() * pop * (1.0 + 0.025 * (time * 9.0).sin());

    let wide =
        Arms { colour: VIOLET, count: 3.0, twist: 5.0, speed: 6.0, share: 0.6, reach, thin: 1.0 / length(3.0, 5.0) };
    let thin = Arms {
        colour: SKY,
        count: 5.0,
        twist: 7.0,
        speed: 10.0,
        share: 0.26,
        reach: reach * 0.78,
        thin: 1.0 / length(5.0, 7.0),
    };
    canvas.each((0.0, 0.0), core, reach + 5.0, |pixel, spot| {
        wide.lay(pixel, spot, core, time);
        thin.lay(pixel, spot, core, time);
    });

    let colours = [SUN, TOMATO, CREAM, SKY, VIOLET, SUN, TOMATO];
    for index in 0..7 {
        let along = (time * 0.55 + index as f32 / 7.0).fract();
        let left = 1.0 - along * along * 0.6 - along * 0.4;
        let distance = core * 0.9 + (reach * 0.86 - core * 0.9) * left;
        let angle = scatter(index) * TAU + index as f32 - time * 1.6 - along * 4.5;
        let at = (angle.cos() * distance, angle.sin() * distance);
        let size = grown * (0.35 + 0.65 * left);
        let stretch = 1.0 + along * along * 1.3;
        let lie = angle - PI / 2.0 + left * (time * 3.0 + index as f32).sin();
        let fade = (along * 6.0).min(1.0) * ((1.0 - along) * 7.0).min(1.0);
        canvas.tiny_window(at, lie, (23.0 * size * stretch, 17.0 * size / stretch), colours[index as usize], fade);
    }

    canvas.disc((0.0, 0.0), core + 13.0, INK, 1.0);
    canvas.disc((0.0, 0.0), core + 8.0, SUN, 1.0);
    canvas.disc((0.0, 0.0), core, INK, 1.0);

    let blink = ((time % 2.3 - 2.15).abs() * 14.0).clamp(0.12, 1.0);
    let glance = (-time * 2.4 + 1.0).sin_cos();
    let eye = core * 0.25;
    for side in [-1.0_f32, 1.0] {
        canvas.eye((side * core * 0.34, -core * 0.14), eye * (1.0 + side * 0.12), (glance.1, glance.0), blink);
    }
    let mouth = core * (0.17 + 0.035 * (time * 11.0).sin());
    canvas.disc((0.0, core * 0.42), mouth, TOMATO, 1.0);
    canvas.disc((0.0, core * 0.42 - mouth * 0.42), mouth * 0.82, INK, 1.0);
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
