const STEP: f32 = 1.0 / 240.0;
const GRAVITY: f32 = 3200.0;
const TOP_SPEED: f32 = 4000.0;
const BOUNCE: f32 = 0.35;
const BOUNCE_ABOVE: f32 = 150.0;
const FRICTION: f32 = 0.5;
const TIP: f32 = 900.0;
const SHOVE: f32 = 4000.0;
const SLOP: f32 = 0.5;
const PUSH_APART: f32 = 2500.0;
const STILL: f32 = 12.0;
const REST_AFTER: f32 = 0.4;
const TIPS_FOR: f32 = 8.0;
const LAYER_FILL: f32 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

#[derive(Clone, Debug)]
pub struct Body {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub vx: f32,
    pub vy: f32,
    pub hold: Option<(f32, f32)>,
    pub present: bool,
    layer: usize,
    support: Option<(f32, f32)>,
    slide: f32,
}

impl Body {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h, vx: 0.0, vy: 0.0, hold: None, present: true, layer: 0, support: None, slide: 0.0 }
    }

    fn lightness(&self) -> f32 {
        if self.hold.is_some() { 0.0 } else { 100_000.0 / (self.w * self.h).max(1.0) }
    }

    fn overlap(&self, other: &Body) -> (f32, f32) {
        (
            (self.x + self.w).min(other.x + other.w) - self.x.max(other.x),
            (self.y + self.h).min(other.y + other.h) - self.y.max(other.y),
        )
    }

    pub fn tipping(&self) -> f32 {
        let middle = self.x + self.w / 2.0;
        match self.support {
            Some((left, _)) if middle < left => -1.0,
            Some((_, right)) if middle > right => 1.0,
            _ => 0.0,
        }
    }
}

struct Contact {
    a: usize,
    b: Option<usize>,
    sideways: bool,
    away: f32,
    bounce: f32,
    slippery: bool,
    pressed: f32,
    rubbed: f32,
}

pub struct World {
    pub area: Area,
    pub bodies: Vec<Body>,
    pub open_top: bool,
    spare: f32,
    still: f32,
    awake: f32,
    stacked: Vec<(usize, usize)>,
}

impl World {
    pub fn new(area: Area) -> Self {
        Self { area, bodies: Vec::new(), open_top: true, spare: 0.0, still: 0.0, awake: 0.0, stacked: Vec::new() }
    }

    pub fn wake(&mut self) {
        self.still = 0.0;
        self.awake = 0.0;
    }

    pub fn resting(&self) -> bool {
        self.still >= REST_AFTER
    }

    pub fn add(&mut self, mut body: Body) {
        let Area { left, top, right, bottom } = self.area;
        let last_x = (right - body.w).max(left);
        let last_y = bottom - body.h;
        body.x = body.x.clamp(left, last_x);
        body.y = body.y.min(last_y);
        body.layer = self.bodies.iter().map(|other| other.layer).max().unwrap_or(0);
        let room = (right - left) * (bottom - top) * LAYER_FILL;
        let covered: f32 =
            self.bodies.iter().filter(|other| other.layer == body.layer).map(|other| other.w * other.h).sum();
        if covered > 0.0 && covered + body.w * body.h > room {
            body.layer += 1;
        }
        let (x, y) = self.nearest_gap(&body).unwrap_or_else(|| {
            body.layer += 1;
            (body.x, body.y)
        });
        (body.x, body.y) = (x, y);
        self.bodies.push(body);
        self.wake();
    }

    fn nearest_gap(&self, body: &Body) -> Option<(f32, f32)> {
        let Area { left, top, right, bottom } = self.area;
        let last_x = (right - body.w).max(left);
        let last_y = bottom - body.h;
        let neighbours: Vec<&Body> = self.bodies.iter().filter(|other| other.layer == body.layer).collect();
        let mut xs = vec![body.x, left, last_x];
        let mut ys = vec![body.y, last_y];
        for other in &neighbours {
            xs.extend([other.x - body.w - 1.0, other.x + other.w + 1.0]);
            ys.extend([other.y - body.h - 1.0, other.y + other.h + 1.0]);
        }
        let highest = if self.open_top { f32::MIN } else { top.min(last_y) };
        let mut nearest: Option<(f32, (f32, f32))> = None;
        for &x in xs.iter().filter(|&&x| x >= left && x <= last_x) {
            for &y in ys.iter().filter(|&&y| y >= highest && y <= last_y) {
                let spot = Body::new(x, y, body.w, body.h);
                let free = neighbours.iter().all(|other| {
                    let (across, down) = spot.overlap(other);
                    across <= 0.0 || down <= 0.0
                });
                let distance = (x - body.x).hypot(y - body.y);
                if free && nearest.is_none_or(|(best, _)| distance < best) {
                    nearest = Some((distance, (x, y)));
                }
            }
        }
        nearest.map(|(_, spot)| spot)
    }

    pub fn advance(&mut self, seconds: f32) {
        self.spare += seconds.min(0.05);
        while self.spare >= STEP {
            self.spare -= STEP;
            if !self.resting() {
                self.step();
            }
        }
    }

    fn step(&mut self) {
        self.awake += STEP;
        self.plan_slides();
        for body in self.bodies.iter_mut().filter(|body| body.present) {
            if let Some((x, y)) = body.hold {
                body.vx = (x - body.x) / STEP * 0.15;
                body.vy = (y - body.y) / STEP * 0.15;
            } else {
                body.vy += GRAVITY * STEP;
                body.vx += body.slide * STEP;
            }
            let speed = body.vx.hypot(body.vy);
            if speed > TOP_SPEED {
                body.vx *= TOP_SPEED / speed;
                body.vy *= TOP_SPEED / speed;
            }
        }
        let mut contacts = self.contacts();
        for _ in 0..12 {
            for contact in &mut contacts {
                self.solve(contact);
            }
        }
        for body in self.bodies.iter_mut().filter(|body| body.present) {
            body.x += body.vx * STEP;
            body.y += body.vy * STEP;
        }
        self.separate();

        let moving =
            self.bodies.iter().any(|body| body.present && (body.hold.is_some() || body.vx.hypot(body.vy) > STILL));
        self.still = if moving { 0.0 } else { self.still + STEP };
        if self.resting() {
            for body in &mut self.bodies {
                (body.vx, body.vy) = (0.0, 0.0);
            }
        }
    }

    fn plan_slides(&mut self) {
        for body in &mut self.bodies {
            body.slide = if self.awake < TIPS_FOR { body.tipping() * TIP } else { 0.0 };
        }
        for index in 0..self.stacked.len() {
            let (upper, lower) = self.stacked[index];
            let slide = self.bodies[upper].slide;
            let blocked = self.bodies[upper].vx * slide.signum() < STILL;
            let below = &mut self.bodies[lower];
            if slide != 0.0 && blocked && below.slide == 0.0 && below.hold.is_none() {
                below.slide = -slide.signum() * SHOVE;
            }
        }
    }

    fn contacts(&mut self) -> Vec<Contact> {
        let area = self.area;
        let mut contacts = Vec::new();
        let tips: Vec<bool> = self.bodies.iter().map(|body| body.slide != 0.0).collect();
        for body in &mut self.bodies {
            body.support = None;
        }
        self.stacked.clear();
        let mut touch = |bodies: &[Body], a: usize, b: Option<usize>, sideways: bool, away: f32| {
            let speed = |body: &Body| if sideways { body.vx } else { body.vy };
            let closing = (speed(&bodies[a]) - b.map_or(0.0, |b| speed(&bodies[b]))) * away;
            contacts.push(Contact {
                a,
                b,
                sideways,
                away,
                bounce: if closing < -BOUNCE_ABOVE { -closing * BOUNCE } else { 0.0 },
                slippery: tips[a] || b.is_some_and(|b| tips[b]),
                pressed: 0.0,
                rubbed: 0.0,
            });
        };
        for a in 0..self.bodies.len() {
            if !self.bodies[a].present {
                continue;
            }
            let body = &self.bodies[a];
            if body.x <= area.left {
                touch(&self.bodies, a, None, true, 1.0);
            }
            if body.x + body.w >= area.right {
                touch(&self.bodies, a, None, true, -1.0);
            }
            if !self.open_top && body.y <= area.top {
                touch(&self.bodies, a, None, false, 1.0);
            }
            if body.y + body.h >= area.bottom {
                touch(&self.bodies, a, None, false, -1.0);
                self.bodies[a].support = Some((f32::MIN, f32::MAX));
            }
            for b in a + 1..self.bodies.len() {
                let (one, two) = (&self.bodies[a], &self.bodies[b]);
                let (across, down) = one.overlap(two);
                if !two.present || one.layer != two.layer || across <= 0.0 || down <= 0.0 {
                    continue;
                }
                if across < down {
                    let away = if one.x + one.w / 2.0 < two.x + two.w / 2.0 { -1.0 } else { 1.0 };
                    touch(&self.bodies, a, Some(b), true, away);
                } else {
                    let one_above = one.y + one.h / 2.0 < two.y + two.h / 2.0;
                    touch(&self.bodies, a, Some(b), false, if one_above { -1.0 } else { 1.0 });
                    let (left, right) = (one.x.max(two.x), (one.x + one.w).min(two.x + two.w));
                    let (upper, lower) = if one_above { (a, b) } else { (b, a) };
                    self.stacked.push((upper, lower));
                    let above = &mut self.bodies[upper];
                    let (far_left, far_right) = above.support.unwrap_or((left, right));
                    above.support = Some((far_left.min(left), far_right.max(right)));
                }
            }
        }
        contacts
    }

    fn solve(&mut self, contact: &mut Contact) {
        let light_a = self.bodies[contact.a].lightness();
        let light_b = contact.b.map_or(0.0, |b| self.bodies[b].lightness());
        let lightness = light_a + light_b;
        if lightness == 0.0 {
            return;
        }
        let (along, _) = self.closing(contact);
        let before = contact.pressed;
        contact.pressed = (before + (contact.bounce - along * contact.away) / lightness).max(0.0);
        let push = (contact.pressed - before) * contact.away;
        self.kick(contact, push, contact.sideways);

        if contact.slippery {
            return;
        }
        let (_, sliding) = self.closing(contact);
        let before = contact.rubbed;
        let grip = FRICTION * contact.pressed;
        contact.rubbed = (before - sliding / lightness).clamp(-grip, grip);
        self.kick(contact, contact.rubbed - before, !contact.sideways);
    }

    fn closing(&self, contact: &Contact) -> (f32, f32) {
        let one = &self.bodies[contact.a];
        let (vx, vy) = contact.b.map_or((0.0, 0.0), |b| (self.bodies[b].vx, self.bodies[b].vy));
        let (dx, dy) = (one.vx - vx, one.vy - vy);
        if contact.sideways { (dx, dy) } else { (dy, dx) }
    }

    fn kick(&mut self, contact: &Contact, push: f32, sideways: bool) {
        for (index, push) in [(Some(contact.a), push), (contact.b, -push)] {
            if let Some(index) = index {
                let body = &mut self.bodies[index];
                let change = push * body.lightness();
                if sideways { body.vx += change } else { body.vy += change }
            }
        }
    }

    fn separate(&mut self) {
        for _ in 0..4 {
            for a in 0..self.bodies.len() {
                for b in a + 1..self.bodies.len() {
                    let (one, two) = (&self.bodies[a], &self.bodies[b]);
                    if one.present && two.present && one.layer == two.layer {
                        self.push_apart(a, b);
                    }
                }
            }
            let area = self.area;
            for body in self.bodies.iter_mut().filter(|body| body.present) {
                body.x = body.x.min(area.right - body.w).max(area.left);
                body.y = body.y.min(area.bottom - body.h);
            }
        }
    }

    fn push_apart(&mut self, a: usize, b: usize) {
        let (one, two) = (&self.bodies[a], &self.bodies[b]);
        let (across, down) = one.overlap(two);
        let deep = across.min(down) - SLOP;
        let lightness = one.lightness() + two.lightness();
        if deep <= 0.0 || lightness == 0.0 {
            return;
        }
        let sideways = across < down;
        let first = if sideways {
            one.x + one.w / 2.0 < two.x + two.w / 2.0
        } else {
            one.y + one.h / 2.0 < two.y + two.h / 2.0
        };
        let push = (deep * 0.4).min(PUSH_APART * STEP) / lightness * if first { -1.0 } else { 1.0 };
        for (index, push) in [(a, push), (b, -push)] {
            let body = &mut self.bodies[index];
            let change = push * body.lightness();
            if sideways { body.x += change } else { body.y += change }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area { left: 0.0, top: 0.0, right: 1920.0, bottom: 1040.0 };

    fn run(world: &mut World, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            world.advance(1.0 / 60.0);
        }
    }

    #[test]
    fn piles_look_like_something_that_could_stand() {
        let mut seed = 7u32;
        let mut random = |low: f32, high: f32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            low + (seed >> 8) as f32 / 16_777_216.0 * (high - low)
        };
        let (mut piles, mut hanging) = (0, 0);
        for count in [3, 5, 7, 10] {
            for _ in 0..60 {
                let mut world = World::new(SCREEN);
                let size = (1000.0 / count as f32).sqrt() * 32.0;
                for _ in 0..count {
                    let (w, h) = (size * random(0.6, 1.4), size * random(0.4, 1.0));
                    let mut body = Body::new(random(0.0, 1920.0 - w), random(0.0, 1040.0 - h), w, h);
                    (body.vx, body.vy) = (random(-450.0, 450.0), random(-800.0, -250.0));
                    world.add(body);
                }
                run(&mut world, 14.0);
                check_pile(&world);
                assert!(world.resting(), "{:?}", world.bodies);
                piles += 1;
                hanging += world.bodies.iter().any(|body| body.tipping() != 0.0) as usize;
            }
        }
        assert!(hanging * 7 < piles, "{hanging} of {piles} piles have a window hanging in the air");
    }

    fn check_pile(world: &World) {
        for (index, body) in world.bodies.iter().enumerate() {
            assert!(body.x >= -0.1 && body.x + body.w <= 1920.1, "outside: {body:?}");
            assert!(body.y + body.h <= 1040.1, "through the floor: {body:?}");
            for other in &world.bodies[index + 1..] {
                let (across, down) = body.overlap(other);
                assert!(body.layer != other.layer || across.min(down) < 3.0, "{body:?} is inside {other:?}");
            }
        }
    }

    #[test]
    fn one_window_falls_bounces_and_rests_on_the_floor() {
        let mut world = World::new(SCREEN);
        world.add(Body::new(500.0, 100.0, 600.0, 400.0));
        let mut bounced = false;
        for _ in 0..300 {
            world.advance(1.0 / 60.0);
            bounced |= world.bodies[0].vy < -100.0;
        }
        assert!(bounced);
        assert!(world.resting());
        assert!((world.bodies[0].y - 640.0).abs() < 1.0);
    }

    #[test]
    fn windows_that_start_in_the_same_place_make_a_pile() {
        for count in 2..=15 {
            let mut world = World::new(SCREEN);
            for index in 0..count {
                let size = 300.0 + (index * 37 % 200) as f32;
                world.add(Body::new(600.0, 200.0, size, size * 0.7));
            }
            run(&mut world, 12.0);
            check_pile(&world);
            assert!(world.resting(), "{count} windows never settled");
        }
    }

    #[test]
    fn a_window_hanging_off_an_edge_slides_down() {
        let mut world = World::new(SCREEN);
        world.add(Body::new(600.0, 640.0, 500.0, 400.0));
        world.add(Body::new(1050.0, 200.0, 500.0, 300.0));
        run(&mut world, 8.0);
        check_pile(&world);
        assert!((world.bodies[1].y - 740.0).abs() < 2.0, "{:?}", world.bodies[1]);
    }

    #[test]
    fn a_held_window_follows_the_hand_and_keeps_its_speed_when_let_go() {
        let mut world = World::new(SCREEN);
        world.add(Body::new(100.0, 640.0, 400.0, 400.0));
        run(&mut world, 2.0);
        world.wake();
        for frame in 0..20 {
            world.bodies[0].hold = Some((100.0 + frame as f32 * 20.0, 640.0 - frame as f32 * 20.0));
            world.advance(1.0 / 60.0);
        }
        assert!((world.bodies[0].x - 480.0).abs() < 40.0);
        world.bodies[0].hold = None;
        assert!(world.bodies[0].vx > 600.0);
        run(&mut world, 0.2);
        assert!(world.bodies[0].x > 600.0);
    }

    #[test]
    fn a_held_window_knocks_the_others_away() {
        let mut world = World::new(SCREEN);
        world.add(Body::new(100.0, 740.0, 300.0, 300.0));
        world.add(Body::new(600.0, 740.0, 300.0, 300.0));
        world.bodies[0].hold = Some((900.0, 700.0));
        run(&mut world, 1.0);
        assert!(world.bodies[1].x > 1150.0);
        world.bodies[0].hold = Some((1620.0, 740.0));
        run(&mut world, 1.0);
        world.bodies[0].hold = None;
        run(&mut world, 8.0);
        check_pile(&world);
    }

    #[test]
    fn windows_that_refuse_to_shrink_stay_on_the_screen() {
        let mut world = World::new(SCREEN);
        for index in 0..8 {
            world.add(Body::new(100.0 + index as f32 * 30.0, 50.0, 800.0, 600.0));
        }
        run(&mut world, 12.0);
        check_pile(&world);
        assert!(world.bodies.iter().all(|body| body.y > -300.0), "{:?}", world.bodies);
    }

    #[test]
    fn windows_stay_below_a_monitor_that_sits_on_top() {
        let mut world = World::new(SCREEN);
        world.open_top = false;
        for _ in 0..8 {
            world.add(Body::new(600.0, 100.0, 500.0, 350.0));
        }
        world.bodies[0].vy = -4000.0;
        for _ in 0..600 {
            world.advance(1.0 / 60.0);
            assert!(world.bodies.iter().all(|body| body.y > -60.0), "{:?}", world.bodies);
        }
        check_pile(&world);
    }
}
