use crate::desktop::{self, Rect};
use crate::hand::Hand;
use crate::physics::{Area, Body, World};
use std::time::{Duration, Instant};

const FLIGHT: f32 = 0.25;
const ARRIVE_WITHIN: Duration = Duration::from_millis(100);
const FROZEN_WAIT: Duration = Duration::from_secs(2);

struct Piece {
    window: isize,
    from: (f32, f32),
    world: usize,
    body: usize,
    sent: (i32, i32),
    sent_at: Instant,
}

pub struct Fall {
    pieces: Vec<Piece>,
    worlds: Vec<World>,
    hand: Option<Hand>,
    held: Option<(usize, (f32, f32))>,
    focused: isize,
    last: Instant,
    age: f32,
}

impl Fall {
    pub fn start(wanted: impl Fn(u32) -> bool) -> Option<Self> {
        let focused = desktop::focused();
        let places = desktop::true_places(desktop::find_windows(wanted));
        if places.is_empty() || !desktop::remember(&places) {
            return None;
        }
        let mut monitors = Vec::new();
        let mut worlds: Vec<World> = Vec::new();
        let mut pieces = Vec::new();
        for window in desktop::shrink(&places) {
            let Some(seen) = desktop::visible_rect_of(window) else { continue };
            let (monitor, screen, work) = desktop::monitor_of(window);
            let world = monitors.iter().position(|&known| known == monitor).unwrap_or_else(|| {
                monitors.push(monitor);
                let mut world = World::new(area(work));
                world.open_top = !desktop::has_monitor_above(screen);
                worlds.push(world);
                worlds.len() - 1
            });
            worlds[world].add(kicked(body(seen), pieces.len()));
            let body = worlds[world].bodies.len() - 1;
            let from = (seen.left as f32, seen.top as f32);
            pieces.push(Piece { window, from, world, body, sent: (i32::MIN, i32::MIN), sent_at: Instant::now() });
        }
        let hand = Some(Hand::over(pieces.iter().map(|piece| piece.window).collect()));
        Some(Self { pieces, worlds, hand, held: None, focused, last: Instant::now(), age: 0.0 })
    }

    pub fn resting(&self) -> bool {
        self.held.is_none() && self.worlds.iter().all(World::resting)
    }

    pub fn frame(&mut self) {
        let passed = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        self.age += passed.min(0.05);
        self.notice_changes();
        if self.age > FLIGHT {
            self.follow_hand();
            for world in &mut self.worlds {
                world.advance(passed);
            }
        }
        self.move_windows();
    }

    fn follow_hand(&mut self) {
        let grip = self.hand.as_ref().and_then(Hand::grip);
        let gripped = grip.and_then(|grip| self.pieces.iter().position(|piece| piece.window == grip.window));
        if let Some((old, _)) = self.held
            && gripped != Some(old)
        {
            self.body(old).hold = None;
            self.held = None;
        }
        let (Some(grip), Some(index)) = (grip, gripped) else { return };
        if self.held.is_none() {
            desktop::raise(grip.window);
            let body = self.body(index);
            let offset = (body.x - grip.pressed_at.0 as f32, body.y - grip.pressed_at.1 as f32);
            self.held = Some((index, offset));
        }
        if let Some((_, offset)) = self.held {
            self.body(index).hold = Some((grip.at.0 as f32 + offset.0, grip.at.1 as f32 + offset.1));
            self.worlds[self.pieces[index].world].wake();
        }
    }

    fn notice_changes(&mut self) {
        for index in 0..self.pieces.len() {
            let window = self.pieces[index].window;
            let seen = desktop::visible_rect_of(window).filter(|_| desktop::is_there(window));
            let body = self.body(index);
            let (width, height) = seen.map_or((body.w, body.h), |seen| (seen.width() as f32, seen.height() as f32));
            if body.present != seen.is_some() || (body.w, body.h) != (width, height) {
                body.present = seen.is_some();
                body.y += body.h - height;
                (body.w, body.h) = (width, height);
                self.worlds[self.pieces[index].world].wake();
            }
        }
    }

    fn move_windows(&mut self) {
        let flown = (self.age / FLIGHT).min(1.0);
        let flown = flown * (2.0 - flown);
        for piece in &mut self.pieces {
            let body = &self.worlds[piece.world].bodies[piece.body];
            let to = (
                (piece.from.0 + (body.x - piece.from.0) * flown).round() as i32,
                (piece.from.1 + (body.y - piece.from.1) * flown).round() as i32,
            );
            let (Some(seen), Some(whole)) = (desktop::visible_rect_of(piece.window), desktop::rect_of(piece.window))
            else {
                continue;
            };
            let at = (seen.left, seen.top);
            let patience = if desktop::is_frozen(piece.window) { FROZEN_WAIT } else { ARRIVE_WITHIN };
            let arrived = at == piece.sent || piece.sent_at.elapsed() > patience;
            if body.present && at != to && arrived {
                desktop::slide(piece.window, to.0 - (seen.left - whole.left), to.1 - (seen.top - whole.top));
                piece.sent = to;
                piece.sent_at = Instant::now();
            }
        }
    }

    fn body(&mut self, index: usize) -> &mut Body {
        let piece = &self.pieces[index];
        &mut self.worlds[piece.world].bodies[piece.body]
    }
}

impl Drop for Fall {
    fn drop(&mut self) {
        self.hand = None;
        desktop::put_everything_back();
        desktop::focus(self.focused);
    }
}

fn kicked(mut body: Body, index: usize) -> Body {
    let spread = |step: usize| ((index * step + 3) % 10) as f32 / 9.0;
    body.vx = (spread(7) - 0.5) * 900.0;
    body.vy = -250.0 - spread(3) * 550.0;
    body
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
    use crate::desktop::Place;
    use std::process::{Child, Command};
    use std::ptr::{null, null_mut};
    use std::sync::Mutex;
    use std::sync::mpsc::channel;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    struct Apps(Vec<Child>);

    impl Apps {
        fn open(kinds: &[&[&str]]) -> Self {
            let this = std::env::current_exe().unwrap();
            let demo = this
                .ancestors()
                .map(|folder| folder.join("examples").join("demo-windows.exe"))
                .find(|demo| demo.is_file())
                .expect("run cargo build --examples first");
            let open = |(index, kind): (usize, &&[&str])| {
                let mut app = Command::new(&demo);
                let app = app.arg(index.to_string()).args(*kind).spawn().unwrap();
                let start = Instant::now();
                while desktop::find_windows(|process| process == app.id()).is_empty() {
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
    fn separate_apps_go_back_even_when_one_is_slow_and_the_hotkey_is_mashed() {
        let _alone = ONE_AT_A_TIME.lock();
        let apps = Apps::open(&[&["slow"], &[], &["maximized"], &[], &["slow", "maximized"], &[]]);
        let ids = apps.ids();
        let ours = |process| ids.contains(&process);
        let before = desktop::find_windows(ours);
        assert_eq!(before.len(), 6);
        assert_eq!(before.iter().filter(|place| place.maximized).count(), 2);
        for seconds in [1.5, 0.0, 0.05, 0.3, 0.1] {
            let mut fall = Fall::start(ours).unwrap();
            play(&mut fall, seconds);
            if seconds > 1.0 && std::env::var_os("WINEPREFIX").is_none() {
                let loose = desktop::find_windows(ours);
                assert!(loose.iter().all(|place| !place.maximized), "a maximized window never fell: {loose:?}");
            }
            drop(fall);
        }
        std::thread::sleep(Duration::from_millis(500));
        let after = desktop::find_windows(ours);
        let order = |places: &[Place]| places.iter().map(|place| place.window).collect::<Vec<_>>();
        assert_eq!(order(&after), order(&before));
        assert_eq!(after, before);
    }

    #[test]
    fn windows_go_back_after_the_app_is_killed() {
        let _alone = ONE_AT_A_TIME.lock();
        let apps = Apps::open(&[&[], &["maximized"], &[]]);
        let ids = apps.ids();
        let ours = |process| ids.contains(&process);
        let before = desktop::find_windows(ours);
        let mut fall = Fall::start(ours).unwrap();
        play(&mut fall, 1.0);
        std::mem::forget(fall);
        assert_ne!(desktop::find_windows(ours), before);
        desktop::put_everything_back();
        assert_eq!(desktop::find_windows(ours), before);
    }

    fn open_windows(count: i32) -> Vec<isize> {
        let (tell, told) = channel();
        std::thread::spawn(move || unsafe {
            let windows: Vec<isize> = (0..count)
                .map(|index| {
                    let window = CreateWindowExW(
                        0,
                        desktop::wide("Static").as_ptr(),
                        desktop::wide(&format!("Window Gravity test {index}")).as_ptr(),
                        WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                        40 + index * 50,
                        30 + index * 30,
                        700,
                        420,
                        null_mut(),
                        null_mut(),
                        desktop::instance(),
                        null(),
                    );
                    if index == 0 {
                        ShowWindow(window, SW_MAXIMIZE);
                    }
                    window as isize
                })
                .collect();
            _ = tell.send(windows);
            let mut message = MSG::default();
            while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                DispatchMessageW(&message);
            }
        });
        let windows = told.recv().unwrap();
        std::thread::sleep(Duration::from_millis(800));
        windows
    }

    #[test]
    fn real_windows_fall_into_a_pile_and_go_back_where_they_were() {
        let _alone = ONE_AT_A_TIME.lock();
        let own = |process| process == std::process::id();
        let windows = open_windows(6);
        let before = desktop::find_windows(own);
        assert_eq!(before.len(), windows.len());
        assert!(before.iter().any(|place| place.maximized));

        let mut fall = Fall::start(own).unwrap();
        let start = Instant::now();
        while !fall.resting() && start.elapsed() < Duration::from_secs(15) {
            fall.frame();
            std::thread::sleep(Duration::from_millis(8));
        }
        std::thread::sleep(Duration::from_millis(200));
        fall.frame();
        assert!(fall.resting());
        let seen: Vec<Rect> = windows.iter().map(|&window| desktop::visible_rect_of(window).unwrap()).collect();
        let (_, _, work) = desktop::monitor_of(windows[0]);
        assert!(seen.iter().any(|rect| (rect.bottom - work.bottom).abs() <= 1), "nothing is on the floor: {seen:?}");
        for (index, one) in seen.iter().enumerate() {
            assert!(one.bottom <= work.bottom + 1);
            for two in &seen[index + 1..] {
                let across = one.right.min(two.right) - one.left.max(two.left);
                let down = one.bottom.min(two.bottom) - one.top.max(two.top);
                assert!(across.min(down) <= 3, "{one:?} is inside {two:?}");
            }
        }

        drop(fall);
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(desktop::find_windows(own), before);
        for window in windows {
            unsafe { PostMessageW(window as HWND, WM_CLOSE, 0, 0) };
        }
    }
}
