use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::BOOL;
const FILL: f32 = 0.5;
const LARGEST: f32 = 0.55;
const TITLE_HEIGHT: i32 = 30;
const BACK_WITHIN: Duration = Duration::from_millis(1500);
const TRY_AGAIN_AFTER: Duration = Duration::from_millis(300);
const LATE_FOR: Duration = Duration::from_secs(10);
const SHELL: [&str; 6] = [
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
    "XamlExplorerHostIslandWindow",
];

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
}

impl From<RECT> for Rect {
    fn from(rect: RECT) -> Self {
        Self { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub window: isize,
    process: u32,
    pub maximized: bool,
    pub rect: Rect,
    normal: Rect,
}

impl Place {
    fn of(window: HWND) -> Option<Self> {
        let mut placement = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        if unsafe { GetWindowPlacement(window, &mut placement) } == 0 {
            return None;
        }
        Some(Self {
            window: window as isize,
            process: process_of(window),
            maximized: placement.showCmd == SW_SHOWMAXIMIZED as u32,
            rect: rect_of(window as isize)?,
            normal: placement.rcNormalPosition.into(),
        })
    }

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

    fn same_window(&self) -> bool {
        let window = self.window as HWND;
        unsafe { IsWindow(window) != 0 && process_of(window) == self.process }
    }

    fn home(&self) -> Rect {
        let Rect { left, top, right, .. } = self.rect;
        let title = RECT { left, top, right, bottom: top + TITLE_HEIGHT };
        if !unsafe { MonitorFromRect(&title, MONITOR_DEFAULTTONULL) }.is_null() {
            return self.rect;
        }
        let (_, _, work) = describe(unsafe { MonitorFromRect(&title, MONITOR_DEFAULTTONEAREST) });
        let left = left.min(work.right - self.rect.width()).max(work.left);
        let top = top.min(work.bottom - self.rect.height()).max(work.top);
        Rect { left, top, right: left + self.rect.width(), bottom: top + self.rect.height() }
    }

    fn put_back(&self) {
        let window = self.window as HWND;
        let (visible, minimized, maximized) =
            unsafe { (IsWindowVisible(window) != 0, IsIconic(window) != 0, IsZoomed(window) != 0) };
        if !visible {
            move_to(window, if self.maximized { self.normal } else { self.home() });
        } else if minimized {
            let flags = if self.maximized { WPF_RESTORETOMAXIMIZED } else { 0 };
            place(window, SW_SHOWMINNOACTIVE, flags, self.normal);
        } else if self.maximized {
            place(window, SW_SHOWMAXIMIZED, 0, self.normal);
        } else {
            if maximized {
                place(window, SW_SHOWNOACTIVATE, 0, self.normal);
            }
            move_to(window, self.home());
        }
    }

    fn is_back(&self) -> bool {
        if !self.same_window() || !is_there(self.window) {
            return true;
        }
        let maximized = unsafe { IsZoomed(self.window as HWND) } != 0;
        maximized == self.maximized && (maximized || rect_of(self.window) == Some(self.home()))
    }
}

fn place(window: HWND, show: i32, flags: u32, normal: Rect) -> bool {
    let placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        flags: WPF_ASYNCWINDOWPLACEMENT | flags,
        showCmd: show as u32,
        ptMinPosition: POINT { x: -1, y: -1 },
        ptMaxPosition: POINT { x: -1, y: -1 },
        rcNormalPosition: RECT { left: normal.left, top: normal.top, right: normal.right, bottom: normal.bottom },
    };
    unsafe { SetWindowPlacement(window, &placement) != 0 }
}

fn move_to(window: HWND, to: Rect) -> bool {
    let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    unsafe { SetWindowPos(window, null_mut(), to.left, to.top, to.width(), to.height(), flags) != 0 }
}

pub fn slide(window: isize, x: i32, y: i32) {
    let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    unsafe { SetWindowPos(window as HWND, null_mut(), x, y, 0, 0, flags) };
}

pub fn raise(window: isize) {
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    unsafe { SetWindowPos(window as HWND, HWND_TOP, 0, 0, 0, 0, flags) };
}

pub fn process_of(window: HWND) -> u32 {
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(window, &mut process) };
    process
}

pub fn rect_of(window: isize) -> Option<Rect> {
    let mut rect = RECT::default();
    (unsafe { GetWindowRect(window as HWND, &mut rect) } != 0).then(|| rect.into())
}

pub fn visible_rect_of(window: isize) -> Option<Rect> {
    let whole = rect_of(window)?;
    let mut seen = RECT::default();
    let size = size_of::<RECT>() as u32;
    let attribute = DWMWA_EXTENDED_FRAME_BOUNDS as u32;
    let result = unsafe { DwmGetWindowAttribute(window as HWND, attribute, (&raw mut seen).cast(), size) };
    let seen = Rect::from(seen);
    let edges = [seen.left - whole.left, seen.top - whole.top, whole.right - seen.right, whole.bottom - seen.bottom];
    let sensible = result == 0 && edges.iter().all(|edge| (0..=40).contains(edge));
    Some(if sensible { seen } else { whole })
}

pub fn is_frozen(window: isize) -> bool {
    unsafe { IsHungAppWindow(window as HWND) != 0 }
}

pub fn is_there(window: isize) -> bool {
    unsafe { IsWindow(window as HWND) != 0 && IsWindowVisible(window as HWND) != 0 && IsIconic(window as HWND) == 0 }
}

pub fn monitor_of(window: isize) -> (isize, Rect, Rect) {
    describe(unsafe { MonitorFromWindow(window as HWND, MONITOR_DEFAULTTONEAREST) })
}

fn describe(monitor: HMONITOR) -> (isize, Rect, Rect) {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(monitor, &mut info) };
    (monitor as isize, info.rcMonitor.into(), info.rcWork.into())
}

pub fn has_monitor_above(screen: Rect) -> bool {
    let above = RECT { left: screen.left, top: screen.top - 100, right: screen.right, bottom: screen.top - 1 };
    !unsafe { MonitorFromRect(&above, MONITOR_DEFAULTTONULL) }.is_null()
}

fn can_fall(window: HWND) -> bool {
    let style = unsafe { GetWindowLongW(window, GWL_STYLE) } as u32;
    let extra = unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32;
    if !is_there(window as isize)
        || extra & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT) != 0
        || unsafe { GetWindowTextLengthW(window) } == 0
        || is_frozen(window as isize)
    {
        return false;
    }
    let mut cloaked = 0u32;
    unsafe { DwmGetWindowAttribute(window, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4) };
    let mut name = [0u16; 64];
    let length = unsafe { GetClassNameW(window, name.as_mut_ptr(), name.len() as i32) };
    let name = String::from_utf16_lossy(&name[..length as usize]);
    if cloaked != 0 || SHELL.contains(&name.as_str()) {
        return false;
    }
    let bare = style & WS_CAPTION != WS_CAPTION;
    rect_of(window as isize)
        .is_some_and(|rect| rect.width() > 0 && rect.height() > 0 && !(bare && rect == monitor_of(window as isize).1))
}

fn every_window() -> Vec<isize> {
    unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> BOOL {
        unsafe { (*(list as *mut Vec<isize>)).push(window as isize) };
        1
    }
    let mut windows: Vec<isize> = Vec::new();
    unsafe { EnumWindows(Some(collect), &raw mut windows as LPARAM) };
    windows
}

pub fn find_windows(wanted: impl Fn(u32) -> bool) -> Vec<Place> {
    every_window()
        .into_iter()
        .map(|window| window as HWND)
        .filter(|&window| wanted(process_of(window)) && can_fall(window))
        .filter_map(Place::of)
        .collect()
}

pub fn true_places(places: Vec<Place>) -> Vec<Place> {
    let late = still_on_the_way();
    let of = |place: Place| late.iter().find(|late| late.window == place.window).cloned().unwrap_or(place);
    places.into_iter().map(of).collect()
}

pub fn shrink(places: &[Place]) -> Vec<isize> {
    let mut wanted = Vec::new();
    for place in places {
        let (monitor, _, work) = monitor_of(place.window);
        let covered: f32 = places
            .iter()
            .filter(|other| monitor_of(other.window).0 == monitor)
            .map(|other| other.rect.width() as f32 * other.rect.height() as f32)
            .sum();
        wanted.push(smaller(place, work, covered));
    }
    let mut movable = Vec::new();
    for (place_before, &to) in places.iter().zip(&wanted) {
        let window = place_before.window as HWND;
        let freed = !place_before.maximized || place(window, SW_SHOWNOACTIVATE, 0, to);
        if freed && move_to(window, to) {
            movable.push((place_before.window, to));
        }
    }
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(300)
        && movable.iter().any(|&(window, to)| rect_of(window).is_some_and(|rect| rect != to))
    {
        std::thread::sleep(Duration::from_millis(10));
    }
    movable.into_iter().map(|(window, _)| window).collect()
}

fn smaller(place: &Place, work: Rect, covered: f32) -> Rect {
    let style = unsafe { GetWindowLongW(place.window as HWND, GWL_STYLE) } as u32;
    let Rect { left, top, .. } = place.rect;
    let (mut width, mut height) = (place.rect.width() as f32, place.rect.height() as f32);
    if style & WS_THICKFRAME != 0 {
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
    let left = left + (place.rect.width() - width as i32) / 2;
    let top = top + (place.rect.height() - height as i32) / 2;
    Rect { left, top, right: left + width as i32, bottom: top + height as i32 }
}

fn notes() -> Option<PathBuf> {
    let folder = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Window Gravity");
    std::fs::create_dir_all(&folder).ok()?;
    Some(folder.join("before.txt"))
}

pub fn remember(places: &[Place]) -> bool {
    let text: String = places.iter().map(Place::line).collect();
    notes().is_some_and(|notes| std::fs::write(notes, text).is_ok())
}

fn remembered() -> Vec<Place> {
    let text = notes().and_then(|notes| std::fs::read_to_string(notes).ok()).unwrap_or_default();
    text.lines().filter_map(Place::parse).filter(Place::same_window).collect()
}

pub fn forget() {
    if let Some(notes) = notes() {
        _ = std::fs::remove_file(notes);
    }
}

pub fn put_everything_back() {
    let places = remembered();
    let start = Instant::now();
    let mut away = places.clone();
    while !away.is_empty() && start.elapsed() < BACK_WITHIN {
        away.iter().for_each(Place::put_back);
        let tried = Instant::now();
        while !away.is_empty() && tried.elapsed() < TRY_AGAIN_AFTER {
            std::thread::sleep(Duration::from_millis(10));
            away.retain(|place| !place.is_back());
        }
    }
    stack(&places);
    if away.is_empty() {
        forget();
    } else {
        remember(&away);
    }
    *put_back_at() = Some(Instant::now());
}

fn is_topmost(window: isize) -> bool {
    unsafe { GetWindowLongW(window as HWND, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0 }
}

fn stack(places: &[Place]) {
    let wanted: Vec<isize> =
        places.iter().map(|place| place.window).filter(|&window| is_there(window) && !is_frozen(window)).collect();
    let mut calm = 0;
    for _ in 0..30 {
        let now: Vec<isize> = every_window().into_iter().filter(|window| wanted.contains(window)).collect();
        calm = if now == wanted { calm + 1 } else { 0 };
        if calm == 3 {
            return;
        }
        if calm == 0 {
            let mut above = HWND_TOP;
            for &window in &wanted {
                let same_band = above == HWND_TOP || is_topmost(above as isize) == is_topmost(window);
                let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
                unsafe { SetWindowPos(window as HWND, if same_band { above } else { HWND_TOP }, 0, 0, 0, 0, flags) };
                above = window as HWND;
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn put_back_at() -> MutexGuard<'static, Option<Instant>> {
    static AT: Mutex<Option<Instant>> = Mutex::new(None);
    AT.lock().unwrap_or_else(|broken| broken.into_inner())
}

fn still_on_the_way() -> Vec<Place> {
    let recent = put_back_at().is_some_and(|at| at.elapsed() < LATE_FOR);
    if recent { remembered() } else { Vec::new() }
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub fn say(text: &str) {
    unsafe { MessageBoxW(null_mut(), wide(text).as_ptr(), wide("Window Gravity").as_ptr(), MB_ICONINFORMATION) };
}

pub fn focus(window: isize) {
    unsafe { SetForegroundWindow(window as HWND) };
}

pub fn focused() -> isize {
    unsafe { GetForegroundWindow() as isize }
}

pub fn instance() -> *mut core::ffi::c_void {
    unsafe { windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(null()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_on_a_monitor_that_is_gone_moves_onto_the_screen() {
        let rect = Rect { left: 90_000, top: 100, right: 90_600, bottom: 500 };
        let place = Place { window: 0, process: 0, maximized: false, rect, normal: rect };
        let (_, _, work) = describe(unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) });
        let home = place.home();
        assert_eq!((home.width(), home.height()), (600, 400));
        assert!(home.right <= work.right && home.left >= work.left && home.bottom <= work.bottom);
    }

    #[test]
    fn a_place_survives_being_written_down() {
        let rect = Rect { left: -8, top: -8, right: 1928, bottom: 1048 };
        let normal = Rect { left: 40, top: 30, right: 740, bottom: 450 };
        let place = Place { window: 131152, process: 32, maximized: true, rect, normal };
        assert_eq!(Place::parse(place.line().trim_end()), Some(place));
        assert_eq!(Place::parse("nonsense"), None);
    }
}
