use crate::effect::{BLAST_LASTS, Kind};
use crate::home::{self, Place, Rect};
use crate::physics::{Area, Body, Side, World};
use crate::settings;
use crate::sound::Mixer;
use crate::system::{self, Effect, Hand, Speaker};
use std::time::{Duration, Instant};

const FLIGHT: f32 = 0.25;
const SETTLE: Duration = Duration::from_millis(300);
const ARRIVE_WITHIN: Duration = Duration::from_millis(100);
const FROZEN_WAIT: Duration = Duration::from_secs(2);
const CHECK_RESTING_EVERY: Duration = Duration::from_millis(100);
const LOOK_EVERY: Duration = Duration::from_millis(500);

type Wanted = Box<dyn Fn(u32) -> bool>;

struct Piece {
    window: isize,
    from: (f32, f32),
    age: f32,
    sent: (i32, i32),
    sent_at: Instant,
}

pub struct Fall {
    wanted: Wanted,
    places: Vec<Place>,
    pieces: Vec<Piece>,
    world: World,
    hand: Option<Hand>,
    held: Option<(usize, (f32, f32))>,
    speaker: Option<Speaker>,
    mixer: Mixer,
    effect: Option<Effect>,
    blast: Option<(Instant, (i32, i32))>,
    black_hole: Option<Instant>,
    focused: isize,
    last: Instant,
    age: f32,
    checked_at: Instant,
    looked_at: Instant,
    newcomers: Vec<isize>,
}

impl Fall {
    pub fn start(wanted: Wanted) -> Result<Self, &'static str> {
        let places = home::true_places(system::find_windows(&wanted));
        if places.is_empty() {
            return Err("There are no open windows that can fall.");
        }
        if !home::remember(&places) {
            return Err("Window Gravity can't write down where your windows are, so it left them alone.");
        }
        let sizes = home::loose_sizes(&places);
        let mut loose: Vec<(isize, Rect)> = Vec::new();
        for (place, &size) in places.iter().zip(&sizes) {
            if system::set_loose(place, size) {
                loose.push((place.window, size));
            }
        }
        let start = Instant::now();
        while start.elapsed() < SETTLE && loose.iter().any(|&(window, size)| system::rect_of(window) != Some(size)) {
            std::thread::sleep(Duration::from_millis(10));
        }
        let areas = system::screens().into_iter().map(|(_, work)| area(work)).collect();
        let mut fall = Self {
            wanted,
            places,
            pieces: Vec::new(),
            world: World::new(areas, settings::get().planet.gravity()),
            hand: Some(Hand::over(loose.iter().map(|&(window, _)| window).collect())),
            held: None,
            speaker: None,
            mixer: Mixer::default(),
            effect: Some(Effect::new()),
            blast: None,
            black_hole: None,
            focused: system::focused(),
            last: Instant::now(),
            age: 0.0,
            checked_at: Instant::now(),
            looked_at: Instant::now(),
            newcomers: Vec::new(),
        };
        fall.use_settings();
        for (window, _) in loose {
            if let Some(seen) = system::visible_rect_of(window) {
                fall.add(window, seen, seen);
            }
        }
        Ok(fall)
    }

    fn add(&mut self, window: isize, from: Rect, size: Rect) {
        self.world.add(body(size));
        let from = (from.left as f32, from.top as f32);
        self.pieces.push(Piece { window, from, age: 0.0, sent: (i32::MIN, i32::MIN), sent_at: Instant::now() });
    }

    pub fn use_settings(&mut self) {
        let settings = settings::get();
        let towards = self.world.gravity.towards;
        self.world.gravity = settings.planet.gravity();
        self.world.gravity.towards = towards;
        self.world.wake();
        if let Some(hand) = &self.hand {
            hand.only_title_bars(settings.title_bar_only);
        }
        if !settings.sounds {
            self.speaker = None;
        } else if self.speaker.is_none() {
            self.speaker = Some(Speaker::play(self.mixer.clone()));
        }
    }

    pub fn shake(&mut self) {
        self.world.shake();
    }

    pub fn tilt(&mut self, side: Side) {
        self.world.gravity.towards = side;
        self.world.wake();
    }

    pub fn resting(&self) -> bool {
        self.held.is_none() && self.age > FLIGHT && self.world.resting() && self.blast.is_none()
    }

    pub fn frame(&mut self) {
        let passed = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();
        self.age += passed;
        self.pieces.iter_mut().for_each(|piece| piece.age += passed);
        let checking = !self.resting() || self.checked_at.elapsed() > CHECK_RESTING_EVERY;
        if checking {
            self.checked_at = Instant::now();
            self.notice_changes();
        }
        self.notice_newcomers();
        if self.age > FLIGHT {
            self.follow_hand();
            self.world.advance(passed);
        }
        self.make_noise();
        if checking || !self.resting() {
            self.move_windows();
        }
        self.show_effects();
    }

    fn follow_hand(&mut self) {
        let Some(hand) = &self.hand else { return };
        let grip = hand.grip();
        self.world.black_hole = hand.black_hole().map(|(x, y)| (x as f32, y as f32));
        for (x, y) in hand.take_blasts() {
            self.world.blast(x as f32, y as f32);
            self.mixer.boom(self.side_of(x as f32));
            self.blast = Some((Instant::now(), (x, y)));
        }
        let gripped = grip.and_then(|grip| self.pieces.iter().position(|piece| piece.window == grip.window));
        if let Some((old, _)) = self.held
            && gripped != Some(old)
        {
            self.world.bodies[old].hold = None;
            self.world.wake();
            self.held = None;
        }
        let (Some(grip), Some(index)) = (grip, gripped) else { return };
        if self.held.is_none() {
            system::raise(grip.window);
        }
        let body = &mut self.world.bodies[index];
        let (_, offset) =
            *self.held.get_or_insert((index, (body.x - grip.pressed_at.0 as f32, body.y - grip.pressed_at.1 as f32)));
        body.hold = Some((grip.at.0 as f32 + offset.0, grip.at.1 as f32 + offset.1));
        self.world.wake();
    }

    fn notice_changes(&mut self) {
        let mut changed = false;
        for (piece, body) in self.pieces.iter().zip(&mut self.world.bodies) {
            let seen = system::visible_rect_of(piece.window).filter(|_| system::is_there(piece.window));
            let (width, height) = seen.map_or((body.w, body.h), |seen| (seen.width() as f32, seen.height() as f32));
            if body.present != seen.is_some() || (body.w, body.h) != (width, height) {
                body.present = seen.is_some();
                body.y += body.h - height;
                (body.w, body.h) = (width, height);
                changed = true;
            }
        }
        if changed {
            self.world.wake();
        }
    }

    fn notice_newcomers(&mut self) {
        if self.looked_at.elapsed() < LOOK_EVERY {
            return;
        }
        self.looked_at = Instant::now();
        let known = |window: isize| self.places.iter().any(|place| place.window == window);
        let new: Vec<Place> =
            system::find_windows(&self.wanted).into_iter().filter(|place| !known(place.window)).collect();
        let (settled, fresh): (Vec<Place>, Vec<Place>) =
            new.into_iter().partition(|place| self.newcomers.contains(&place.window));
        self.newcomers = fresh.iter().map(|place| place.window).collect();
        for place in settled {
            let mut all = vec![place.clone()];
            all.extend(self.places.iter().cloned());
            let size = home::loose_sizes(&all)[0];
            if home::remember(&all) && system::set_loose(&place, size) {
                self.add(place.window, place.rect, size);
                if let Some(hand) = &self.hand {
                    hand.also(place.window);
                }
            }
            self.places = all;
        }
    }

    fn make_noise(&mut self) {
        for hit in std::mem::take(&mut self.world.hits) {
            if self.speaker.is_some() {
                self.mixer.thud(hit.speed, hit.size, self.side_of(hit.x));
            }
        }
    }

    fn side_of(&self, x: f32) -> f32 {
        let left = self.world.areas.iter().map(|area| area.left).fold(f32::MAX, f32::min);
        let right = self.world.areas.iter().map(|area| area.right).fold(f32::MIN, f32::max);
        ((x - left) / (right - left).max(1.0)).clamp(0.0, 1.0)
    }

    fn show_effects(&mut self) {
        let Some(effect) = &mut self.effect else { return };
        let hole = self.world.black_hole.map(|(x, y)| (x as i32, y as i32));
        self.black_hole = hole.map(|_| self.black_hole.unwrap_or_else(Instant::now));
        if self.blast.is_some_and(|(at, _)| at.elapsed().as_secs_f32() > BLAST_LASTS) {
            self.blast = None;
        }
        match (self.blast, hole, self.black_hole) {
            (Some((at, place)), _, _) => effect.show(Kind::Blast, at.elapsed().as_secs_f32(), place),
            (_, Some(place), Some(at)) => effect.show(Kind::BlackHole, at.elapsed().as_secs_f32(), place),
            _ => effect.hide(),
        }
    }

    fn move_windows(&mut self) {
        for (piece, body) in self.pieces.iter_mut().zip(&self.world.bodies) {
            let to = part_way(piece.from, (body.x, body.y), piece.age / FLIGHT);
            if body.present {
                piece.send(to);
            }
        }
    }

    pub fn fly_home(&mut self) {
        self.hand = None;
        self.effect = None;
        let start = Instant::now();
        let bodies = &self.world.bodies;
        let from: Vec<(f32, f32)> = bodies.iter().map(|body| (body.x, body.y)).collect();
        while start.elapsed().as_secs_f32() < FLIGHT {
            for (index, piece) in self.pieces.iter_mut().enumerate() {
                let Some(place) = self.places.iter().find(|place| place.window == piece.window) else { continue };
                let (x, y) = place.home().middle();
                let home = (x as f32 - bodies[index].w / 2.0, y as f32 - bodies[index].h / 2.0);
                if bodies[index].present {
                    piece.send(part_way(from[index], home, start.elapsed().as_secs_f32() / FLIGHT));
                }
            }
            system::wait_for_frame(false);
        }
    }
}

impl Piece {
    fn send(&mut self, to: (i32, i32)) {
        let (Some(seen), Some(whole)) = (system::visible_rect_of(self.window), system::rect_of(self.window)) else {
            return;
        };
        let at = (seen.left, seen.top);
        let patience = if system::is_frozen(self.window) { FROZEN_WAIT } else { ARRIVE_WITHIN };
        if at != to && (at == self.sent || self.sent_at.elapsed() > patience) {
            system::slide(self.window, to.0 - (seen.left - whole.left), to.1 - (seen.top - whole.top));
            self.sent = to;
            self.sent_at = Instant::now();
        }
    }
}

impl Drop for Fall {
    fn drop(&mut self) {
        self.hand = None;
        self.effect = None;
        home::put_back(&self.places);
        if !settings::get().title_bar_only && system::is_there(self.focused) {
            system::focus(self.focused);
        }
    }
}

fn part_way(from: (f32, f32), to: (f32, f32), time: f32) -> (i32, i32) {
    let time = time.clamp(0.0, 1.0);
    let done = time * (2.0 - time);
    ((from.0 + (to.0 - from.0) * done).round() as i32, (from.1 + (to.1 - from.1) * done).round() as i32)
}

fn area(rect: Rect) -> Area {
    Area { left: rect.left as f32, top: rect.top as f32, right: rect.right as f32, bottom: rect.bottom as f32 }
}

fn body(rect: Rect) -> Body {
    Body::new(rect.left as f32, rect.top as f32, rect.width() as f32, rect.height() as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Command};
    use std::sync::Mutex;

    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    struct Apps(Vec<Child>);

    impl Apps {
        fn open(kinds: &[&[&str]]) -> Self {
            let this = std::env::current_exe().unwrap();
            let demo = this
                .ancestors()
                .map(|folder| folder.join("examples").join(format!("demo-windows{}", std::env::consts::EXE_SUFFIX)))
                .find(|demo| demo.is_file())
                .expect("run cargo build --examples first");
            let open = |(index, kind): (usize, &&[&str])| {
                let mut app = Command::new(&demo);
                let app = app.arg(index.to_string()).args(*kind).spawn().unwrap();
                let start = Instant::now();
                while system::find_windows(&|process| process == app.id()).is_empty() {
                    assert!(start.elapsed() < Duration::from_secs(20), "a test window never opened");
                    std::thread::sleep(Duration::from_millis(50));
                }
                app
            };
            let apps = Self(kinds.iter().enumerate().map(open).collect());
            std::thread::sleep(Duration::from_millis(500));
            apps
        }

        fn ids(&self) -> Vec<u32> {
            self.0.iter().map(Child::id).collect()
        }
    }

    impl Drop for Apps {
        fn drop(&mut self) {
            for app in &mut self.0 {
                _ = app.kill();
            }
        }
    }

    fn play(fall: &mut Fall, seconds: f32) {
        let start = Instant::now();
        while start.elapsed().as_secs_f32() < seconds {
            fall.frame();
            std::thread::sleep(Duration::from_millis(8));
        }
    }

    #[test]
    #[cfg_attr(target_os = "linux", ignore = "needs a screen")]
    fn separate_apps_go_back_even_when_one_is_slow_and_the_hotkey_is_mashed() {
        let _alone = ONE_AT_A_TIME.lock();
        let apps = Apps::open(&[&["slow"], &[], &["maximized"], &[], &["slow", "maximized"], &[]]);
        let ids = apps.ids();
        let ours = move |process| ids.contains(&process);
        let before = system::find_windows(&ours);
        assert_eq!(before.len(), 6);
        assert_eq!(before.iter().filter(|place| place.maximized).count(), 2);
        for seconds in [1.5, 0.0, 0.05, 0.3, 0.1] {
            let mut fall = Fall::start(Box::new(ours.clone())).unwrap();
            play(&mut fall, seconds);
            if seconds > 1.0 && std::env::var_os("WINEPREFIX").is_none() {
                let loose = system::find_windows(&ours);
                assert!(loose.iter().all(|place| !place.maximized), "a maximized window never fell: {loose:?}");
            }
            drop(fall);
        }
        std::thread::sleep(Duration::from_millis(500));
        let after = system::find_windows(&ours);
        let order = |places: &[Place]| places.iter().map(|place| place.window).collect::<Vec<_>>();
        assert_eq!(order(&after), order(&before));
        assert_eq!(after, before);
    }

    #[test]
    #[cfg_attr(target_os = "linux", ignore = "needs a screen")]
    fn a_busy_app_never_loses_its_place() {
        let _alone = ONE_AT_A_TIME.lock();
        let apps = Apps::open(&[&["busy"], &[]]);
        let ids = apps.ids();
        let ours = move |process| ids.contains(&process);
        let before = system::find_windows(&ours);
        for _ in 0..3 {
            let mut fall = Fall::start(Box::new(ours.clone())).unwrap();
            play(&mut fall, 0.1);
            drop(fall);
        }
        std::thread::sleep(Duration::from_secs(4));
        assert_eq!(system::find_windows(&ours), before);
    }

    #[test]
    #[cfg_attr(target_os = "linux", ignore = "needs a screen")]
    fn a_window_that_opens_later_falls_in_and_goes_back() {
        let _alone = ONE_AT_A_TIME.lock();
        let first = Apps::open(&[&[], &[]]);
        let ids = std::sync::Arc::new(Mutex::new(first.ids()));
        let known = ids.clone();
        let ours = move |process| known.lock().unwrap().contains(&process);
        let mut fall = Fall::start(Box::new(ours.clone())).unwrap();
        play(&mut fall, 0.5);
        let second = Apps::open(&[&[]]);
        ids.lock().unwrap().extend(second.ids());
        let before = system::find_windows(&|process| second.ids().contains(&process));
        play(&mut fall, 2.5);
        assert_eq!(fall.pieces.len(), 3);
        assert_ne!(system::find_windows(&|process| second.ids().contains(&process)), before);
        fall.fly_home();
        drop(fall);
        assert_eq!(system::find_windows(&|process| second.ids().contains(&process)), before);
    }

    #[test]
    #[cfg_attr(target_os = "linux", ignore = "needs a screen")]
    fn windows_go_back_even_if_the_saved_file_is_gone() {
        let _alone = ONE_AT_A_TIME.lock();
        let apps = Apps::open(&[&[], &[]]);
        let ids = apps.ids();
        let ours = move |process| ids.contains(&process);
        let before = system::find_windows(&ours);
        let mut fall = Fall::start(Box::new(ours.clone())).unwrap();
        play(&mut fall, 1.0);
        std::fs::remove_file(system::notes_folder().unwrap().join("before.txt")).unwrap();
        drop(fall);
        assert_eq!(system::find_windows(&ours), before);
    }

    #[test]
    #[cfg_attr(target_os = "linux", ignore = "needs a screen")]
    fn windows_go_back_after_the_app_is_killed() {
        let _alone = ONE_AT_A_TIME.lock();
        let apps = Apps::open(&[&[], &["maximized"], &[]]);
        let ids = apps.ids();
        let ours = move |process| ids.contains(&process);
        let before = system::find_windows(&ours);
        let mut fall = Fall::start(Box::new(ours.clone())).unwrap();
        play(&mut fall, 1.0);
        std::mem::forget(fall);
        assert_ne!(system::find_windows(&ours), before);
        home::put_everything_back();
        assert_eq!(system::find_windows(&ours), before);
    }

    #[test]
    #[cfg_attr(target_os = "linux", ignore = "needs a screen")]
    fn real_windows_fall_into_a_pile_and_go_back_where_they_were() {
        let _alone = ONE_AT_A_TIME.lock();
        let apps = Apps::open(&[&[], &["maximized"], &[], &[], &[], &[]]);
        let ids = apps.ids();
        let ours = move |process| ids.contains(&process);
        let before = system::find_windows(&ours);
        let mut fall = Fall::start(Box::new(ours.clone())).unwrap();
        let start = Instant::now();
        while !fall.resting() && start.elapsed() < Duration::from_secs(15) {
            fall.frame();
            std::thread::sleep(Duration::from_millis(8));
        }
        assert!(fall.resting());
        play(&mut fall, 0.3);
        let (_, work) = system::screens()[0];
        let seen: Vec<Rect> = before.iter().map(|place| system::visible_rect_of(place.window).unwrap()).collect();
        assert!(seen.iter().any(|rect| (rect.bottom - work.bottom).abs() <= 1), "nothing is on the floor: {seen:?}");
        for (rect, body) in seen.iter().zip(&fall.world.bodies) {
            assert!(rect.bottom <= work.bottom + 1, "{rect:?} is under {work:?}");
            assert!((rect.left as f32 - body.x).abs() < 2.0 && (rect.top as f32 - body.y).abs() < 2.0);
        }
        drop(fall);
        assert_eq!(system::find_windows(&ours), before);
    }
}
