use super::desktop::{every_window, has_kind, rect_of, visible_rect_of, x};
use std::sync::{Mutex, MutexGuard};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;

const TITLE_HEIGHT: i32 = 36;
const TITLE_BUTTONS: i32 = 110;
const BUTTONS: [ButtonIndex; 3] = [ButtonIndex::M1, ButtonIndex::M2, ButtonIndex::M3];

#[derive(Clone, Copy, Debug)]
pub struct Grip {
    pub window: isize,
    pub pressed_at: (i32, i32),
    pub at: (i32, i32),
}

#[derive(Default)]
struct State {
    windows: Vec<isize>,
    only_title_bars: bool,
    held: Option<isize>,
    pressed_at: (i32, i32),
    at: (i32, i32),
    blasts: Vec<(i32, i32)>,
    black_hole: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn state() -> MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(|broken| broken.into_inner())
}

pub struct Hand;

impl Hand {
    pub fn over(windows: Vec<isize>) -> Self {
        *state() = Some(State { windows, ..Default::default() });
        let screen = x();
        let mask = EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION;
        for button in BUTTONS {
            let (sync, any) = (GrabMode::SYNC, ModMask::ANY);
            let (root, none) = (screen.root, x11rb::NONE);
            _ = screen.connection.grab_button(false, root, mask, sync, GrabMode::ASYNC, none, none, button, any);
        }
        _ = screen.connection.flush();
        Self
    }

    pub fn also(&self, window: isize) {
        if let Some(state) = state().as_mut() {
            state.windows.push(window);
        }
    }

    pub fn only_title_bars(&self, only: bool) {
        if let Some(state) = state().as_mut() {
            state.only_title_bars = only;
        }
    }

    pub fn grip(&self) -> Option<Grip> {
        let state = state();
        let state = state.as_ref()?;
        state.held.map(|window| Grip { window, pressed_at: state.pressed_at, at: state.at })
    }

    pub fn black_hole(&self) -> Option<(i32, i32)> {
        let state = state();
        let state = state.as_ref()?;
        state.black_hole.then_some(state.at)
    }

    pub fn take_blasts(&self) -> Vec<(i32, i32)> {
        state().as_mut().map(|state| std::mem::take(&mut state.blasts)).unwrap_or_default()
    }
}

impl Drop for Hand {
    fn drop(&mut self) {
        *state() = None;
        let screen = x();
        for button in BUTTONS {
            _ = screen.connection.ungrab_button(button, screen.root, ModMask::ANY);
        }
        _ = screen.connection.ungrab_pointer(x11rb::CURRENT_TIME);
        _ = screen.connection.flush();
    }
}

fn frame_of(window: isize) -> Window {
    let screen = x();
    let mut window = window as Window;
    while let Some(tree) = screen.connection.query_tree(window).ok().and_then(|cookie| cookie.reply().ok()) {
        if tree.parent == screen.root || tree.parent == x11rb::NONE {
            break;
        }
        window = tree.parent;
    }
    window
}

fn is_desktop(top: Window) -> bool {
    let desktop = x().atoms._NET_WM_WINDOW_TYPE_DESKTOP;
    let is_one = |&window: &isize| has_kind(window, desktop);
    is_one(&(top as isize))
        || every_window().iter().filter(|window| is_one(window)).any(|&window| frame_of(window) == top)
}

fn on_title_bar(window: isize, at: (i32, i32)) -> bool {
    let (Some(seen), Some(inside)) = (visible_rect_of(window), rect_of(window)) else { return false };
    let height = if inside.top > seen.top { inside.top - seen.top } else { TITLE_HEIGHT };
    at.1 - seen.top < height && seen.right - at.0 > TITLE_BUTTONS
}

pub fn pressed(event: &ButtonPressEvent) {
    let at = (event.root_x as i32, event.root_y as i32);
    let ours = is_ours(event, at);
    let mode = if ours { Allow::ASYNC_POINTER } else { Allow::REPLAY_POINTER };
    _ = x().connection.allow_events(mode, event.time);
    _ = x().connection.flush();
}

fn is_ours(event: &ButtonPressEvent, at: (i32, i32)) -> bool {
    let mut state = state();
    let Some(state) = state.as_mut() else { return false };
    let over = state.windows.iter().copied().find(|&window| frame_of(window) == event.child);
    let loose = over.filter(|&window| !state.only_title_bars || on_title_bar(window, at));
    state.at = at;
    match (event.detail, loose) {
        (1, Some(window)) => {
            state.held = Some(window);
            state.pressed_at = at;
            true
        }
        (2 | 3, None) if event.child != x11rb::NONE && !is_desktop(event.child) => false,
        (2, _) => {
            state.black_hole = true;
            true
        }
        (3, _) => {
            state.blasts.push(at);
            true
        }
        _ => false,
    }
}

pub fn moved(event: &MotionNotifyEvent) {
    if let Some(state) = state().as_mut() {
        state.at = (event.root_x as i32, event.root_y as i32);
    }
}

pub fn released(event: &ButtonReleaseEvent) {
    if let Some(state) = state().as_mut() {
        match event.detail {
            1 => state.held = None,
            2 => state.black_hole = false,
            _ => {}
        }
    }
}
