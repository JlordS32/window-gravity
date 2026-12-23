const STEP: f32 = 1.0 / 240.0;
const EARTH: f32 = 3200.0;
const TOP_SPEED: f32 = 4000.0;
const BOUNCE_ABOVE: f32 = 150.0;
const HEARD_ABOVE: f32 = 220.0;
const FRICTION: f32 = 0.5;
const TIP: f32 = 900.0;
const SHOVE: f32 = 4000.0;
const SLOP: f32 = 0.5;
const PUSH_APART: f32 = 2500.0;
const STILL: f32 = 25.0;
const REST_AFTER: f32 = 0.4;
const TIPS_FOR: f32 = 8.0;
const JAMMED_AFTER: f32 = 0.9;
const LAYER_FILL: f32 = 0.7;
const NEIGHBOUR_GAP: f32 = 120.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Area {
    fn distance(&self, x: f32, y: f32) -> f32 {
        let across = (self.left - x).max(x - self.right).max(0.0);
        let down = (self.top - y).max(y - self.bottom).max(0.0);
        across.hypot(down)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Left,
    Top,
    Right,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gravity {
    pub strength: f32,
    pub bounce: f32,
    pub towards: Side,
}

impl Default for Gravity {
    fn default() -> Self {
        Self { strength: EARTH, bounce: 0.35, towards: Side::Bottom }
    }
}

impl Gravity {
    fn pull(&self) -> (f32, f32) {
        match self.towards {
            Side::Left => (-self.strength, 0.0),
            Side::Right => (self.strength, 0.0),
            Side::Top => (0.0, -self.strength),
            Side::Bottom => (0.0, self.strength),
        }
    }

    fn sideways(&self) -> bool {
        matches!(self.towards, Side::Left | Side::Right)
    }

    fn sign(&self) -> f32 {
        if matches!(self.towards, Side::Right | Side::Bottom) { 1.0 } else { -1.0 }
    }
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
    hanging: f32,
}

impl Body {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            x,
            y,
            w,
            h,
            vx: 0.0,
            vy: 0.0,
            hold: None,
            present: true,
            layer: 0,
            support: None,
            slide: 0.0,
            hanging: 0.0,
        }
    }

    pub fn middle(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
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

    fn touches(&self, other: &Body) -> bool {
        let (across, down) = self.overlap(other);
        across > 0.0 && down > 0.0
    }

    fn tipping(&self, sideways_gravity: bool) -> f32 {
        let (x, y) = self.middle();
        let middle = if sideways_gravity { y } else { x };
        match self.support {
            Some((start, _)) if middle < start => -1.0,
            Some((_, end)) if middle > end => 1.0,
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

struct Room {
    walls: Area,
    open_top: bool,
    floor: (f32, f32),
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub speed: f32,
    pub size: f32,
    pub x: f32,
}

pub struct World {
    pub areas: Vec<Area>,
    pub bodies: Vec<Body>,
    pub gravity: Gravity,
    pub black_hole: Option<(f32, f32)>,
    pub hits: Vec<Hit>,
    spare: f32,
    still: f32,
    awake: f32,
    stacked: Vec<(usize, usize)>,
    seed: u32,
}

impl World {
    pub fn new(areas: Vec<Area>, gravity: Gravity) -> Self {
        Self {
            areas,
            bodies: Vec::new(),
            gravity,
            black_hole: None,
            hits: Vec::new(),
            spare: 0.0,
            still: 0.0,
            awake: 0.0,
            stacked: Vec::new(),
            seed: 20_261_223,
        }
    }

    pub fn wake(&mut self) {
        self.still = 0.0;
        self.awake = 0.0;
    }

    pub fn resting(&self) -> bool {
        self.still >= REST_AFTER
    }

    pub fn shake(&mut self) {
        let (against_x, against_y) = self.gravity.pull();
        let strength = self.gravity.strength.max(1.0);
        for index in 0..self.bodies.len() {
            let lift = self.random(900.0, 1900.0);
            let (across, down) = (self.random(-1300.0, 1300.0), self.random(-1300.0, 1300.0));
            let body = &mut self.bodies[index];
            body.vx += -against_x / strength * lift + across * if self.gravity.sideways() { 0.2 } else { 1.0 };
            body.vy += -against_y / strength * lift + down * if self.gravity.sideways() { 1.0 } else { 0.2 };
        }
        self.wake();
    }

    pub fn blast(&mut self, x: f32, y: f32) {
        for body in &mut self.bodies {
            let (middle_x, middle_y) = body.middle();
            let (dx, dy) = (middle_x - x, middle_y - y);
            let distance = dx.hypot(dy).max(1.0);
            let push = 4200.0 * (-distance / 700.0).exp();
            body.vx += dx / distance * push;
            body.vy += dy / distance * push - push * 0.35;
        }
        self.wake();
    }

    fn random(&mut self, low: f32, high: f32) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        low + (self.seed >> 8) as f32 / 16_777_216.0 * (high - low)
    }

    pub fn add(&mut self, mut body: Body) {
        let (x, y) = body.middle();
        let home = self.area_at(x, y);
        let Area { left, top, right, bottom } = self.areas[home];
        body.x = body.x.min(right - body.w).max(left);
        body.y = body.y.min(bottom - body.h);
        (body.vx, body.vy) = (self.random(-450.0, 450.0), self.random(-800.0, -250.0));
        let here: Vec<usize> = (0..self.bodies.len())
            .filter(|&index| {
                let (x, y) = self.bodies[index].middle();
                self.area_at(x, y) == home
            })
            .collect();
        body.layer = here.iter().map(|&index| self.bodies[index].layer).max().unwrap_or(0);
        let room = (right - left) * (bottom - top) * LAYER_FILL;
        let covered: f32 = here
            .iter()
            .map(|&index| &self.bodies[index])
            .filter(|other| other.layer == body.layer)
            .map(|other| other.w * other.h)
            .sum();
        if covered > 0.0 && covered + body.w * body.h > room {
            body.layer += 1;
        }
        let spot = self.nearest_gap(&body, home);
        if let Some(spot) = spot {
            (body.x, body.y) = spot;
        } else {
            body.layer = self.free_layer(&body, usize::MAX);
        }
        self.bodies.push(body);
        self.wake();
    }

    fn free_layer(&self, body: &Body, itself: usize) -> usize {
        (0..)
            .find(|&layer| {
                self.bodies
                    .iter()
                    .enumerate()
                    .all(|(index, other)| index == itself || other.layer != layer || !body.touches(other))
            })
            .unwrap_or(0)
    }

    fn nearest_gap(&self, body: &Body, home: usize) -> Option<(f32, f32)> {
        let Area { left, top, right, bottom } = self.areas[home];
        let last_x = (right - body.w).max(left);
        let last_y = bottom - body.h;
        let neighbours: Vec<&Body> = self.bodies.iter().filter(|other| other.layer == body.layer).collect();
        let mut xs = vec![body.x, left, last_x];
        let mut ys = vec![body.y, last_y];
        for other in &neighbours {
            xs.extend([other.x - body.w - 1.0, other.x + other.w + 1.0]);
            ys.extend([other.y - body.h - 1.0, other.y + other.h + 1.0]);
        }
        let highest = if self.open_top(home) { top - (bottom - top) } else { top }.min(last_y);
        let mut nearest: Option<(f32, (f32, f32))> = None;
        for &x in xs.iter().filter(|&&x| x >= left && x <= last_x) {
            for &y in ys.iter().filter(|&&y| y >= highest && y <= last_y) {
                let spot = Body::new(x, y, body.w, body.h);
                let distance = (x - body.x).hypot(y - body.y);
                let better = nearest.is_none_or(|(best, _)| distance < best);
                if better && !neighbours.iter().any(|other| spot.touches(other)) {
                    nearest = Some((distance, (x, y)));
                }
            }
        }
        nearest.map(|(_, spot)| spot)
    }

    fn area_at(&self, x: f32, y: f32) -> usize {
        let far = |index: &usize| self.areas[*index].distance(x, y);
        (0..self.areas.len()).min_by(|one, two| far(one).total_cmp(&far(two))).unwrap_or(0)
    }

    fn open_top(&self, index: usize) -> bool {
        let area = self.areas[index];
        let falls_down = self.gravity.towards == Side::Bottom && self.gravity.strength > 0.0;
        falls_down
            && !self
                .areas
                .iter()
                .any(|other| other.bottom <= area.top + 1.0 && other.left < area.right && other.right > area.left)
    }

    fn room_for(&self, body: &Body) -> Room {
        let (x, y) = body.middle();
        let index = self.area_at(x, y);
        let home = self.areas[index];
        let open_top = self.open_top(index);
        let mut walls = home;
        let mut floor = (f32::MIN, f32::MAX);
        for other in &self.areas {
            let on_the_right = (0.0..NEIGHBOUR_GAP).contains(&(other.left - home.right + 1.0));
            let on_the_left = (0.0..NEIGHBOUR_GAP).contains(&(home.left - other.right + 1.0));
            let above_all = open_top && y < home.top;
            let level = y > other.top || above_all;
            let clear_top = open_top || body.y >= other.top - 2.0;
            if !(on_the_right || on_the_left) || !level || !clear_top || body.y + body.h > other.bottom + 2.0 {
                continue;
            }
            let crossing = if on_the_right { body.x + body.w > home.right } else { body.x < home.left };
            if on_the_right {
                walls.right = other.right;
            } else {
                walls.left = other.left;
            }
            if crossing {
                if !self.gravity.sideways() && (other.bottom - home.bottom).abs() > 1.0 {
                    let higher = if other.bottom < home.bottom { *other } else { home };
                    floor = (higher.left, higher.right);
                }
                walls.bottom = walls.bottom.min(other.bottom);
                walls.top = walls.top.max(other.top);
            }
        }
        Room { walls, open_top, floor }
    }

    pub fn advance(&mut self, seconds: f32) {
        self.spare += seconds.min(0.05);
        while self.spare >= STEP {
            self.spare -= STEP;
            if self.black_hole.is_some() {
                self.wake();
            }
            if !self.resting() {
                self.step();
            }
        }
    }

    fn step(&mut self) {
        self.awake += STEP;
        self.plan_slides();
        let sideways = self.gravity.sideways();
        let (pull_x, pull_y) = self.gravity.pull();
        let weight = if self.black_hole.is_some() { 0.1 } else { 1.0 };
        for body in self.bodies.iter_mut().filter(|body| body.present) {
            if let Some((x, y)) = body.hold {
                body.vx = (x - body.x) / STEP * 0.15;
                body.vy = (y - body.y) / STEP * 0.15;
            } else {
                body.vx += pull_x * weight * STEP;
                body.vy += pull_y * weight * STEP;
                *if sideways { &mut body.vy } else { &mut body.vx } += body.slide * STEP;
                if let Some((x, y)) = self.black_hole {
                    let (middle_x, middle_y) = body.middle();
                    let (dx, dy) = (x - middle_x, y - middle_y);
                    let distance = dx.hypot(dy).max(1.0);
                    let force = (4_500_000.0 / (distance + 150.0)).min(14_000.0) * STEP;
                    body.vx += (dx - dy * 0.35) / distance * force;
                    body.vy += (dy + dx * 0.35) / distance * force;
                    body.vx *= 1.0 - 2.5 * STEP;
                    body.vy *= 1.0 - 2.5 * STEP;
                }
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
        self.free_the_jammed();

        let moving = self
            .bodies
            .iter()
            .any(|body| body.present && (body.hold.is_some() || body.hanging > 0.0 || body.vx.hypot(body.vy) > STILL));
        self.still = if moving { 0.0 } else { self.still + STEP };
        if self.resting() {
            for body in &mut self.bodies {
                (body.vx, body.vy) = (0.0, 0.0);
            }
        }
    }

    fn plan_slides(&mut self) {
        let sideways = self.gravity.sideways();
        let force = self.gravity.strength / EARTH;
        let tips = self.awake < TIPS_FOR && self.black_hole.is_none();
        for body in &mut self.bodies {
            body.slide = if tips { body.tipping(sideways) * TIP * force } else { 0.0 };
        }
        for index in 0..self.stacked.len() {
            let (upper, lower) = self.stacked[index];
            let above = &self.bodies[upper];
            let slide = above.slide;
            let blocked = if sideways { above.vy } else { above.vx } * slide.signum() < STILL;
            let below = &mut self.bodies[lower];
            if slide != 0.0 && blocked && below.slide == 0.0 && below.hold.is_none() {
                below.slide = -slide.signum() * SHOVE * force;
            }
        }
    }

    fn free_the_jammed(&mut self) {
        let sideways = self.gravity.sideways();
        for index in 0..self.bodies.len() {
            let body = &mut self.bodies[index];
            let stuck = body.present
                && body.hold.is_none()
                && body.tipping(sideways) != 0.0
                && body.vx.hypot(body.vy) < STILL * 3.0
                && self.awake < TIPS_FOR
                && self.gravity.strength > 0.0;
            body.hanging = if stuck { body.hanging + STEP } else { 0.0 };
            if body.hanging > JAMMED_AFTER {
                body.hanging = 0.0;
                body.support = None;
                self.bodies[index].layer = self.free_layer(&self.bodies[index], index);
                self.still = 0.0;
            }
        }
    }

    fn contacts(&mut self) -> Vec<Contact> {
        let sideways_gravity = self.gravity.sideways();
        let sign = self.gravity.sign();
        let bounce = self.gravity.bounce;
        let rooms: Vec<Room> = self.bodies.iter().map(|body| self.room_for(body)).collect();
        let slides: Vec<bool> = self.bodies.iter().map(|body| body.slide != 0.0).collect();
        for body in &mut self.bodies {
            body.support = None;
        }
        self.stacked.clear();
        let mut contacts = Vec::new();
        let hits = &mut self.hits;
        let mut touch = |bodies: &[Body], a: usize, b: Option<usize>, sideways: bool, away: f32| {
            let speed = |body: &Body| if sideways { body.vx } else { body.vy };
            let closing = (speed(&bodies[a]) - b.map_or(0.0, |b| speed(&bodies[b]))) * away;
            if closing < -HEARD_ABOVE && hits.len() < 32 {
                let size = |body: &Body| body.w * body.h;
                let size = b.map_or(size(&bodies[a]), |b| size(&bodies[a]).min(size(&bodies[b])));
                hits.push(Hit { speed: -closing, size, x: bodies[a].middle().0 });
            }
            contacts.push(Contact {
                a,
                b,
                sideways,
                away,
                bounce: if closing < -BOUNCE_ABOVE { -closing * bounce } else { 0.0 },
                slippery: slides[a] || b.is_some_and(|b| slides[b]),
                pressed: 0.0,
                rubbed: 0.0,
            });
        };
        for (a, room) in rooms.into_iter().enumerate() {
            if !self.bodies[a].present {
                continue;
            }
            let Room { walls, open_top, floor } = room;
            let body = &self.bodies[a];
            let sides = [
                (body.x <= walls.left, true, 1.0),
                (body.x + body.w >= walls.right, true, -1.0),
                (!open_top && body.y <= walls.top, false, 1.0),
                (body.y + body.h >= walls.bottom, false, -1.0),
            ];
            for (touching, sideways, away) in sides {
                if touching {
                    touch(&self.bodies, a, None, sideways, away);
                    if sideways == sideways_gravity && away == -sign {
                        self.bodies[a].support = Some(floor);
                    }
                }
            }
            for b in a + 1..self.bodies.len() {
                let (one, two) = (&self.bodies[a], &self.bodies[b]);
                let (across, down) = one.overlap(two);
                if !two.present || one.layer != two.layer || across <= 0.0 || down <= 0.0 {
                    continue;
                }
                let sideways = across < down;
                let ((one_x, one_y), (two_x, two_y)) = (one.middle(), two.middle());
                let one_first = if sideways { one_x < two_x } else { one_y < two_y };
                touch(&self.bodies, a, Some(b), sideways, if one_first { -1.0 } else { 1.0 });
                if sideways == sideways_gravity {
                    let shared = if sideways {
                        (one.y.max(two.y), (one.y + one.h).min(two.y + two.h))
                    } else {
                        (one.x.max(two.x), (one.x + one.w).min(two.x + two.w))
                    };
                    let (upper, lower) = if one_first == (sign > 0.0) { (a, b) } else { (b, a) };
                    self.stacked.push((upper, lower));
                    let above = &mut self.bodies[upper];
                    let (start, end) = above.support.unwrap_or(shared);
                    above.support = Some((start.min(shared.0), end.max(shared.1)));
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
            for index in 0..self.bodies.len() {
                if self.bodies[index].present {
                    self.keep_inside(index);
                }
            }
        }
    }

    fn keep_inside(&mut self, index: usize) {
        let Room { walls, open_top, .. } = self.room_for(&self.bodies[index]);
        let body = &mut self.bodies[index];
        let x = body.x.min(walls.right - body.w).max(walls.left);
        let lowest = walls.bottom - body.h;
        let y = if open_top { body.y.min(lowest) } else { body.y.max(walls.top).min(lowest) };
        let most = PUSH_APART * STEP * 2.0;
        let towards =
            |from: f32, to: f32| if (to - from).abs() > 40.0 { from + (to - from).clamp(-most, most) } else { to };
        body.x = towards(body.x, x);
        body.y = towards(body.y, y);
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
        let ((one_x, one_y), (two_x, two_y)) = (one.middle(), two.middle());
        let first = if sideways { one_x < two_x } else { one_y < two_y };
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
                let mut world = World::new(vec![SCREEN], Gravity::default());
                let size = (1000.0 / count as f32).sqrt() * 32.0;
                for _ in 0..count {
                    let (w, h) = (size * random(0.6, 1.4), size * random(0.4, 1.0));
                    world.add(Body::new(random(0.0, 1920.0 - w), random(0.0, 1040.0 - h), w, h));
                }
                run(&mut world, 14.0);
                check_pile(&world);
                assert!(world.resting(), "{:?}", world.bodies);
                piles += 1;
                hanging += world.bodies.iter().any(|body| body.tipping(false) != 0.0) as usize;
            }
        }
        assert!(hanging * 40 < piles, "{hanging} of {piles} piles have a window hanging in the air");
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
        let mut world = World::new(vec![SCREEN], Gravity::default());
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
            let mut world = World::new(vec![SCREEN], Gravity::default());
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
        let mut world = World::new(vec![SCREEN], Gravity::default());
        world.add(Body::new(600.0, 640.0, 500.0, 400.0));
        world.add(Body::new(1050.0, 200.0, 500.0, 300.0));
        run(&mut world, 8.0);
        check_pile(&world);
        assert!((world.bodies[1].y - 740.0).abs() < 2.0, "{:?}", world.bodies[1]);
    }

    #[test]
    fn a_held_window_follows_the_hand_and_keeps_its_speed_when_let_go() {
        let mut world = World::new(vec![SCREEN], Gravity::default());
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
        let mut world = World::new(vec![SCREEN], Gravity::default());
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
        let mut world = World::new(vec![SCREEN], Gravity::default());
        for index in 0..8 {
            world.add(Body::new(100.0 + index as f32 * 30.0, 50.0, 800.0, 600.0));
        }
        run(&mut world, 12.0);
        check_pile(&world);
        assert!(world.bodies.iter().all(|body| body.y > -300.0), "{:?}", world.bodies);
    }

    #[test]
    fn windows_stay_below_a_monitor_that_sits_on_top() {
        let above = Area { left: 0.0, top: -1080.0, right: 1920.0, bottom: 0.0 };
        let mut world = World::new(vec![SCREEN, above], Gravity::default());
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

    #[test]
    fn a_thrown_window_crosses_to_the_monitor_beside() {
        let beside = Area { left: 1920.0, top: 200.0, right: 3840.0, bottom: 1240.0 };
        let mut world = World::new(vec![SCREEN, beside], Gravity::default());
        world.add(Body::new(1000.0, 400.0, 500.0, 300.0));
        (world.bodies[0].vx, world.bodies[0].vy) = (2500.0, -900.0);
        run(&mut world, 8.0);
        let body = &world.bodies[0];
        assert!(world.resting());
        assert!(body.x >= 1920.0 && (body.y - 940.0).abs() < 1.5, "{body:?}");

        (world.bodies[0].vx, world.bodies[0].vy) = (-3000.0, 0.0);
        world.wake();
        run(&mut world, 8.0);
        assert!(world.bodies[0].x >= 1919.0, "went through the step: {:?}", world.bodies[0]);

        world.bodies[0].hold = Some((800.0, 500.0));
        world.wake();
        run(&mut world, 1.0);
        world.bodies[0].hold = None;
        run(&mut world, 6.0);
        assert!(world.bodies[0].x + world.bodies[0].w <= 1920.0 && (world.bodies[0].y - 740.0).abs() < 1.5);
    }

    #[test]
    fn every_gravity_ends_on_its_own_side() {
        for towards in [Side::Left, Side::Top, Side::Right, Side::Bottom] {
            let mut world = World::new(vec![SCREEN], Gravity::default());
            for index in 0..6 {
                world.add(Body::new(200.0 + index as f32 * 200.0, 300.0, 400.0, 280.0));
            }
            run(&mut world, 3.0);
            world.gravity.towards = towards;
            world.wake();
            run(&mut world, 14.0);
            check_pile(&world);
            assert!(world.resting(), "{towards:?} {:?}", world.bodies);
            let touches = world.bodies.iter().filter(|body| match towards {
                Side::Left => body.x < 1.0,
                Side::Top => body.y < 1.0,
                Side::Right => body.x + body.w > 1919.0,
                Side::Bottom => body.y + body.h > 1039.0,
            });
            assert!(touches.count() >= 2, "{towards:?} {:?}", world.bodies);
        }
    }

    #[test]
    fn nothing_escapes_however_wild_it_gets() {
        let mut world = World::new(vec![SCREEN], Gravity::default());
        for index in 0..9 {
            world.add(Body::new(200.0 + index as f32 * 90.0, 200.0, 380.0, 260.0));
        }
        for round in 0..12 {
            match round % 4 {
                0 => world.shake(),
                1 => world.blast(960.0, 900.0),
                2 => world.black_hole = Some((960.0, 300.0)),
                _ => world.gravity.strength = if round > 6 { 0.0 } else { 9000.0 },
            }
            run(&mut world, 1.5);
            world.black_hole = None;
        }
        world.gravity = Gravity::default();
        world.wake();
        run(&mut world, 14.0);
        check_pile(&world);
        assert!(world.resting());
        assert!(!world.hits.is_empty());
    }

    #[test]
    fn a_black_hole_gathers_the_windows() {
        let mut world = World::new(vec![SCREEN], Gravity::default());
        for index in 0..5 {
            world.add(Body::new(index as f32 * 380.0, 600.0, 300.0, 200.0));
        }
        run(&mut world, 3.0);
        world.black_hole = Some((960.0, 350.0));
        run(&mut world, 2.5);
        for body in &world.bodies {
            let (x, y) = body.middle();
            assert!((x - 960.0).hypot(y - 350.0) < 620.0, "{body:?}");
        }
    }
}
