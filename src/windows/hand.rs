use super::desktop::{class_of, instance, visible_rect_of};
use std::ptr::null_mut;
use std::sync::mpsc::channel;
use std::sync::{Mutex, MutexGuard};
use std::thread::JoinHandle;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const TITLE_HEIGHT: i32 = 34;
const TITLE_BUTTONS: i32 = 145;

#[derive(Clone, Copy, Debug)]
pub struct Grip {
    pub window: isize,
    pub pressed_at: (i32, i32),
    pub at: (i32, i32),
}

struct State {
    windows: Vec<isize>,
    only_title_bars: bool,
    held: Option<isize>,
    pressed_at: (i32, i32),
    at: (i32, i32),
    blasts: Vec<(i32, i32)>,
    right_down: bool,
    black_hole: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    windows: Vec::new(),
    only_title_bars: false,
    held: None,
    pressed_at: (0, 0),
    at: (0, 0),
    blasts: Vec::new(),
    right_down: false,
    black_hole: false,
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|broken| broken.into_inner())
}

pub struct Hand {
    thread: Option<JoinHandle<()>>,
    id: u32,
}

impl Hand {
    pub fn over(windows: Vec<isize>) -> Self {
        {
            let mut state = state();
            state.windows = windows;
            state.held = None;
            state.black_hole = false;
            state.right_down = false;
            state.blasts.clear();
        }
        let (tell, told) = channel();
        let thread = std::thread::spawn(move || unsafe {
            let mut message = MSG::default();
            PeekMessageW(&mut message, null_mut(), 0, 0, PM_NOREMOVE);
            let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), instance(), 0);
            _ = tell.send(GetCurrentThreadId());
            while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {}
            UnhookWindowsHookEx(hook);
        });
        Self { thread: Some(thread), id: told.recv().unwrap_or(0) }
    }

    pub fn also(&self, window: isize) {
        state().windows.push(window);
    }

    pub fn only_title_bars(&self, only: bool) {
        state().only_title_bars = only;
    }

    pub fn grip(&self) -> Option<Grip> {
        let state = state();
        state.held.map(|window| Grip { window, pressed_at: state.pressed_at, at: state.at })
    }

    pub fn black_hole(&self) -> Option<(i32, i32)> {
        let state = state();
        state.black_hole.then_some(state.at)
    }

    pub fn take_blasts(&self) -> Vec<(i32, i32)> {
        std::mem::take(&mut state().blasts)
    }
}

impl Drop for Hand {
    fn drop(&mut self) {
        unsafe { PostThreadMessageW(self.id, WM_QUIT, 0, 0) };
        if let Some(thread) = self.thread.take() {
            _ = thread.join();
        }
    }
}

fn on_title_bar(window: isize, point: POINT) -> bool {
    let Some(seen) = visible_rect_of(window) else { return false };
    let dpi = unsafe { GetDpiForWindow(window as HWND) }.max(96) as i32;
    point.y - seen.top < TITLE_HEIGHT * dpi / 96 && seen.right - point.x > TITLE_BUTTONS * dpi / 96
}

unsafe extern "system" fn on_mouse(code: i32, kind: WPARAM, details: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let point = unsafe { (*(details as *const MSLLHOOKSTRUCT)).pt };
        if is_ours(kind as u32, point) {
            return 1;
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, kind, details) }
}

fn is_ours(kind: u32, point: POINT) -> bool {
    let mut state = state();
    state.at = (point.x, point.y);
    let at = state.at;
    match kind {
        WM_LBUTTONUP => return state.held.take().is_some(),
        WM_RBUTTONUP => return std::mem::take(&mut state.right_down),
        WM_MBUTTONUP => return std::mem::take(&mut state.black_hole),
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {}
        _ => return false,
    }
    let window = unsafe { GetAncestor(WindowFromPoint(point), GA_ROOT) } as isize;
    let loose = state.windows.contains(&window) && (!state.only_title_bars || on_title_bar(window, point));
    if kind == WM_LBUTTONDOWN {
        if loose {
            state.held = Some(window);
            state.pressed_at = at;
        }
        return loose;
    }
    if !loose && !matches!(class_of(window).as_str(), "Progman" | "WorkerW" | "#32769") {
        return false;
    }
    if kind == WM_RBUTTONDOWN {
        state.blasts.push(at);
        state.right_down = true;
    } else {
        state.black_hole = true;
    }
    true
}
