use crate::desktop::instance;
use std::ptr::null_mut;
use std::sync::mpsc::channel;
use std::sync::{Mutex, MutexGuard};
use std::thread::JoinHandle;
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Default)]
struct State {
    windows: Vec<isize>,
    held: Option<isize>,
    pressed_at: (i32, i32),
    at: (i32, i32),
}

static STATE: Mutex<State> = Mutex::new(State { windows: Vec::new(), held: None, pressed_at: (0, 0), at: (0, 0) });

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|broken| broken.into_inner())
}

#[derive(Clone, Copy)]
pub struct Grip {
    pub window: isize,
    pub pressed_at: (i32, i32),
    pub at: (i32, i32),
}

pub struct Hand {
    thread: Option<JoinHandle<()>>,
    id: u32,
}

impl Hand {
    pub fn over(windows: Vec<isize>) -> Self {
        *state() = State { windows, ..Default::default() };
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

    pub fn grip(&self) -> Option<Grip> {
        let state = state();
        state.held.map(|window| Grip { window, pressed_at: state.pressed_at, at: state.at })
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

unsafe extern "system" fn on_mouse(code: i32, kind: WPARAM, details: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let point = unsafe { (*(details as *const MSLLHOOKSTRUCT)).pt };
        let mut state = state();
        state.at = (point.x, point.y);
        match kind as u32 {
            WM_LBUTTONDOWN => {
                let window = unsafe { GetAncestor(WindowFromPoint(point), GA_ROOT) } as isize;
                if state.windows.contains(&window) {
                    state.held = Some(window);
                    state.pressed_at = state.at;
                    return 1;
                }
            }
            WM_LBUTTONUP if state.held.take().is_some() => return 1,
            _ => {}
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, kind, details) }
}
