use crate::system;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

const FILL: f32 = 0.5;
const LARGEST: f32 = 0.55;
const BACK_WITHIN: Duration = Duration::from_millis(1500);
const TRY_AGAIN_AFTER: Duration = Duration::from_millis(300);
const LATE_FOR: Duration = Duration::from_secs(10);
const ORDER_TRIES: usize = 30;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }

    pub fn middle(&self) -> (i32, i32) {
        ((self.left + self.right) / 2, (self.top + self.bottom) / 2)
    }

    pub fn contains(&self, (x, y): (i32, i32)) -> bool {
        (self.left..self.right).contains(&x) && (self.top..self.bottom).contains(&y)
    }

    pub fn is_near(&self, other: &Rect) -> bool {
        let close = |one: i32, two: i32| (one - two).abs() <= 2;
        close(self.left, other.left)
            && close(self.top, other.top)
            && close(self.right, other.right)
            && close(self.bottom, other.bottom)
    }

    #[cfg(target_os = "linux")]
    pub fn moved_by(&self, x: i32, y: i32) -> Rect {
        Rect { left: self.left + x, top: self.top + y, right: self.right + x, bottom: self.bottom + y }
    }

    pub fn moved_into(&self, area: Rect) -> Rect {
        let left = self.left.min(area.right - self.width()).max(area.left);
        let top = self.top.min(area.bottom - self.height()).max(area.top);
        Rect { left, top, right: left + self.width(), bottom: top + self.height() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub window: isize,
    pub process: u32,
    pub maximized: bool,
    pub rect: Rect,
    pub normal: Rect,
}

impl Place {
    fn line(&self) -> String {
        let (r, n) = (self.rect, self.normal);
        let numbers = [r.left, r.top, r.right, r.bottom, n.left, n.top, n.right, n.bottom];
        let numbers = numbers.map(|number| number.to_string()).join(" ");
        format!("{} {} {} {numbers}\n", self.window, self.process, self.maximized as i32)
    }

    fn parse(line: &str) -> Option<Self> {
        let numbers: Vec<i64> = line.split(' ').map(|number| number.parse().ok()).collect::<Option<_>>()?;
        let [window, process, maximized, rects @ ..] = &numbers[..] else { return None };
        let rect = |numbers: &[i64]| Rect {
            left: numbers[0] as i32,
            top: numbers[1] as i32,
            right: numbers[2] as i32,
            bottom: numbers[3] as i32,
        };
        (rects.len() == 8).then(|| Self {
            window: *window as isize,
            process: *process as u32,
            maximized: *maximized == 1,
            rect: rect(&rects[..4]),
            normal: rect(&rects[4..]),
        })
    }

    pub fn home(&self) -> Rect {
        let screens = system::screens();
        let (x, _) = self.rect.middle();
        let title = [(x, self.rect.top + 10), (self.rect.left + 20, self.rect.top + 10)];
        if self.maximized || screens.iter().any(|(whole, _)| title.iter().any(|&point| whole.contains(point))) {
            return self.rect;
        }
        let far = |work: &Rect| {
            let moved = self.rect.moved_into(*work);
            (moved.left - self.rect.left).abs() + (moved.top - self.rect.top).abs()
        };
        let nearest = screens.iter().map(|&(_, work)| work).min_by_key(far);
        nearest.map_or(self.rect, |work| self.rect.moved_into(work))
    }

    fn is_back(&self) -> bool {
        !system::is_there(self.window) || (system::has_answered(self.window) && system::is_home(self))
    }
}

pub fn loose_sizes(places: &[Place]) -> Vec<Rect> {
    let screens = system::screens();
    let screen_of = |place: &Place| {
        let middle = place.rect.middle();
        screens.iter().position(|(whole, _)| whole.contains(middle)).unwrap_or(0)
    };
    let size = |place: &Place| place.rect.width() as f32 * place.rect.height() as f32;
    let size_of = |place: &Place| {
        let screen = screen_of(place);
        let Some(&(_, work)) = screens.get(screen) else { return place.rect };
        let covered = places.iter().filter(|other| screen_of(other) == screen).map(size).sum();
        smaller(place, work, covered)
    };
    places.iter().map(size_of).collect()
}

fn smaller(place: &Place, work: Rect, covered: f32) -> Rect {
    let (mut width, mut height) = (place.rect.width() as f32, place.rect.height() as f32);
    if system::can_resize(place.window) {
        let screen = (work.width() as f32, work.height() as f32);
        let scale = (FILL * screen.0 * screen.1 / covered)
            .sqrt()
            .min(LARGEST * screen.0 / width)
            .min(LARGEST * screen.1 / height)
            .min(1.0);
        (width, height) = (width * scale, height * scale);
    } else if place.maximized {
        (width, height) = (place.normal.width() as f32, place.normal.height() as f32);
    }
    let left = place.rect.left + (place.rect.width() - width as i32) / 2;
    let top = place.rect.top + (place.rect.height() - height as i32) / 2;
    Rect { left, top, right: left + width as i32, bottom: top + height as i32 }
}

fn notes() -> Option<PathBuf> {
    let folder = system::notes_folder()?;
    std::fs::create_dir_all(&folder).ok()?;
    Some(folder.join("before.txt"))
}

pub fn remember(places: &[Place]) -> bool {
    let text: String = places.iter().map(Place::line).collect();
    notes().is_some_and(|notes| {
        let draft = notes.with_extension("new");
        std::fs::write(&draft, text).is_ok() && std::fs::rename(draft, notes).is_ok()
    })
}

fn remembered() -> Vec<Place> {
    let text = notes().and_then(|notes| std::fs::read_to_string(notes).ok()).unwrap_or_default();
    text.lines().filter_map(Place::parse).filter(|place| system::process_of(place.window) == place.process).collect()
}

fn forget() {
    if let Some(notes) = notes() {
        _ = std::fs::remove_file(notes);
    }
}

pub fn forget_old_places() {
    if !just_put_back() {
        forget();
    }
}

pub fn put_everything_back() {
    let places = remembered();
    if !places.is_empty() {
        put_back(&places);
    }
}

pub fn put_back(places: &[Place]) {
    let start = Instant::now();
    let mut away = places.to_vec();
    away.retain(|place| system::process_of(place.window) == place.process);
    while !away.is_empty() && start.elapsed() < BACK_WITHIN {
        away.iter().for_each(system::send_home);
        let tried = Instant::now();
        while !away.is_empty() && tried.elapsed() < TRY_AGAIN_AFTER {
            std::thread::sleep(Duration::from_millis(10));
            away.retain(|place| !place.is_back());
        }
    }
    stack(places);
    if away.is_empty() {
        forget();
    } else {
        remember(&away);
    }
    *put_back_at() = Some(Instant::now());
}

fn stack(places: &[Place]) {
    let wanted: Vec<isize> =
        places.iter().map(|place| place.window).filter(|&window| system::is_there(window)).collect();
    let mut calm = 0;
    for _ in 0..ORDER_TRIES {
        let now: Vec<isize> = system::every_window().into_iter().filter(|window| wanted.contains(window)).collect();
        calm = if now == wanted { calm + 1 } else { 0 };
        if calm == 3 {
            return;
        }
        if calm == 0 {
            system::stack(&wanted);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn put_back_at() -> MutexGuard<'static, Option<Instant>> {
    static AT: Mutex<Option<Instant>> = Mutex::new(None);
    AT.lock().unwrap_or_else(|broken| broken.into_inner())
}

fn just_put_back() -> bool {
    put_back_at().is_some_and(|at| at.elapsed() < LATE_FOR)
}

pub fn true_places(places: Vec<Place>) -> Vec<Place> {
    let late = if just_put_back() { remembered() } else { Vec::new() };
    let of = |place: Place| late.iter().find(|late| late.window == place.window).cloned().unwrap_or(place);
    places.into_iter().map(of).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_survives_being_written_down() {
        let rect = Rect { left: -8, top: -8, right: 1928, bottom: 1048 };
        let normal = Rect { left: 40, top: 30, right: 740, bottom: 450 };
        let place = Place { window: 131152, process: 32, maximized: true, rect, normal };
        assert_eq!(Place::parse(place.line().trim_end()), Some(place));
        assert_eq!(Place::parse("nonsense"), None);
    }

    #[test]
    #[cfg_attr(target_os = "linux", ignore = "needs a screen")]
    fn a_place_on_a_monitor_that_is_gone_moves_onto_the_screen() {
        let rect = Rect { left: 90_000, top: 100, right: 90_600, bottom: 500 };
        let place = Place { window: 0, process: 0, maximized: false, rect, normal: rect };
        let home = place.home();
        assert_eq!((home.width(), home.height()), (600, 400));
        assert!(system::screens().iter().any(|(_, work)| home.moved_into(*work) == home));
    }
}
