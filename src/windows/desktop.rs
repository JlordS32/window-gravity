use crate::home::{Place, Rect};
use crate::settings;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::BOOL;

const ANSWER_WITHIN: u32 = 50;
const LATER: u32 = SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
const SHELL: [&str; 6] = [
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
    "XamlExplorerHostIslandWindow",
];

impl From<RECT> for Rect {
    fn from(rect: RECT) -> Self {
        Self { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom }
    }
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub fn instance() -> *mut core::ffi::c_void {
    unsafe { GetModuleHandleW(null()) }
}

pub fn process_of(window: isize) -> u32 {
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(window as HWND, &mut process) };
    process
}

pub fn owner_of(window: isize) -> u32 {
    let store_app = wide("Windows.UI.Core.CoreWindow");
    let inside = unsafe { FindWindowExW(window as HWND, null_mut(), store_app.as_ptr(), null()) };
    process_of(if inside.is_null() { window } else { inside as isize })
}

pub fn app_name(process: u32) -> Option<String> {
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process);
        if handle.is_null() {
            return None;
        }
        let found = QueryFullProcessImageNameW(handle, 0, path.as_mut_ptr(), &mut length);
        CloseHandle(handle);
        if found == 0 {
            return None;
        }
    }
    let path = String::from_utf16_lossy(&path[..length as usize]);
    path.rsplit('\\').next().map(str::to_lowercase)
}

pub fn is_wanted(process: u32) -> bool {
    let never = settings::get().never;
    process != std::process::id() && (never.is_empty() || app_name(process).is_none_or(|name| !never.contains(&name)))
}

pub fn class_of(window: isize) -> String {
    let mut name = [0u16; 64];
    let length = unsafe { GetClassNameW(window as HWND, name.as_mut_ptr(), name.len() as i32) };
    String::from_utf16_lossy(&name[..length.max(0) as usize])
}

pub fn is_there(window: isize) -> bool {
    let window = window as HWND;
    unsafe { IsWindow(window) != 0 && IsWindowVisible(window) != 0 && IsIconic(window) == 0 }
}

pub fn is_frozen(window: isize) -> bool {
    unsafe { IsHungAppWindow(window as HWND) != 0 }
}

pub fn has_answered(window: isize) -> bool {
    let mut answer = 0;
    unsafe { SendMessageTimeoutW(window as HWND, WM_NULL, 0, 0, SMTO_ABORTIFHUNG, ANSWER_WITHIN, &mut answer) != 0 }
}

fn style_of(window: isize) -> u32 {
    unsafe { GetWindowLongW(window as HWND, GWL_STYLE) as u32 }
}

fn extra_style_of(window: isize) -> u32 {
    unsafe { GetWindowLongW(window as HWND, GWL_EXSTYLE) as u32 }
}

pub fn can_resize(window: isize) -> bool {
    style_of(window) & WS_THICKFRAME != 0
}

fn is_maximized(window: isize) -> bool {
    unsafe { IsZoomed(window as HWND) != 0 }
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

pub fn screens() -> Vec<(Rect, Rect)> {
    unsafe extern "system" fn collect(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        unsafe {
            if GetMonitorInfoW(monitor, &mut info) != 0 {
                (*(list as *mut Vec<(Rect, Rect)>)).push((info.rcMonitor.into(), info.rcWork.into()));
            }
        }
        1
    }
    let mut screens: Vec<(Rect, Rect)> = Vec::new();
    unsafe { EnumDisplayMonitors(null_mut(), null(), Some(collect), &raw mut screens as LPARAM) };
    screens
}

fn screen_at(point: (i32, i32)) -> Option<usize> {
    screens().iter().position(|(whole, _)| whole.contains(point))
}

pub fn every_window() -> Vec<isize> {
    unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> BOOL {
        unsafe { (*(list as *mut Vec<isize>)).push(window as isize) };
        1
    }
    let mut windows: Vec<isize> = Vec::new();
    unsafe { EnumWindows(Some(collect), &raw mut windows as LPARAM) };
    windows
}

pub fn find_windows(wanted: &dyn Fn(u32) -> bool) -> Vec<Place> {
    let screens = screens();
    every_window()
        .into_iter()
        .filter(|&window| can_fall(window, &screens) && wanted(owner_of(window)))
        .filter_map(place_of)
        .collect()
}

fn can_fall(window: isize, screens: &[(Rect, Rect)]) -> bool {
    if !is_there(window)
        || extra_style_of(window) & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT) != 0
        || unsafe { GetWindowTextLengthW(window as HWND) } == 0
    {
        return false;
    }
    let mut cloaked = 0u32;
    unsafe { DwmGetWindowAttribute(window as HWND, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4) };
    if cloaked != 0 || SHELL.contains(&class_of(window).as_str()) || is_frozen(window) {
        return false;
    }
    let bare = style_of(window) & WS_CAPTION != WS_CAPTION;
    rect_of(window).is_some_and(|rect| {
        let full_screen = bare && screens.iter().any(|(whole, _)| *whole == rect);
        let in_sight = screens.iter().any(|(whole, _)| {
            rect.left < whole.right && rect.right > whole.left && rect.top < whole.bottom && rect.bottom > whole.top
        });
        rect.width() > 0 && rect.height() > 0 && in_sight && !full_screen
    })
}

fn place_of(window: isize) -> Option<Place> {
    let mut placement = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    if unsafe { GetWindowPlacement(window as HWND, &mut placement) } == 0 {
        return None;
    }
    Some(Place {
        window,
        process: process_of(window),
        maximized: placement.showCmd == SW_SHOWMAXIMIZED as u32,
        rect: rect_of(window)?,
        normal: placement.rcNormalPosition.into(),
    })
}

fn arrange(window: isize, show: i32, flags: u32, normal: Rect) -> bool {
    let placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        flags: WPF_ASYNCWINDOWPLACEMENT | flags,
        showCmd: show as u32,
        ptMinPosition: POINT { x: -1, y: -1 },
        ptMaxPosition: POINT { x: -1, y: -1 },
        rcNormalPosition: RECT { left: normal.left, top: normal.top, right: normal.right, bottom: normal.bottom },
    };
    unsafe { SetWindowPlacement(window as HWND, &placement) != 0 }
}

fn move_to(window: isize, to: Rect) -> bool {
    let (width, height) = (to.width(), to.height());
    unsafe { SetWindowPos(window as HWND, null_mut(), to.left, to.top, width, height, SWP_NOZORDER | LATER) != 0 }
}

pub fn set_loose(place: &Place, size: Rect) -> bool {
    let freed = !place.maximized || arrange(place.window, SW_SHOWNOACTIVATE, 0, size);
    freed && move_to(place.window, size)
}

pub fn send_home(place: &Place) {
    let window = place.window;
    if unsafe { IsWindowVisible(window as HWND) } == 0 {
        move_to(window, if place.maximized { place.normal } else { place.home() });
    } else if unsafe { IsIconic(window as HWND) } != 0 {
        let flags = if place.maximized { WPF_RESTORETOMAXIMIZED } else { 0 };
        arrange(window, SW_SHOWMINNOACTIVE, flags, place.normal);
    } else if !place.maximized {
        if is_maximized(window) {
            arrange(window, SW_SHOWNOACTIVATE, 0, place.normal);
        }
        move_to(window, place.home());
    } else if screen_at(place.normal.middle()) == screen_at(place.rect.middle()) {
        arrange(window, SW_SHOWMAXIMIZED, 0, place.normal);
    } else {
        maximize_on_its_own_screen(place);
    }
}

fn maximize_on_its_own_screen(place: &Place) {
    let screens = screens();
    let Some(&(_, work)) = screen_at(place.rect.middle()).and_then(|index| screens.get(index)) else {
        arrange(place.window, SW_SHOWMAXIMIZED, 0, place.normal);
        return;
    };
    if is_maximized(place.window) {
        arrange(place.window, SW_SHOWNOACTIVATE, 0, place.normal);
    }
    move_to(place.window, place.normal.moved_into(work));
    unsafe { ShowWindowAsync(place.window as HWND, SW_MAXIMIZE) };
}

pub fn is_home(place: &Place) -> bool {
    let Some(rect) = rect_of(place.window) else { return true };
    if place.maximized {
        let wanted = screen_at(place.rect.middle());
        is_maximized(place.window) && (wanted.is_none() || screen_at(rect.middle()) == wanted)
    } else {
        !is_maximized(place.window) && rect.is_near(&place.home())
    }
}

pub fn slide(window: isize, x: i32, y: i32) {
    unsafe { SetWindowPos(window as HWND, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | LATER) };
}

pub fn raise(window: isize) {
    unsafe { SetWindowPos(window as HWND, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | LATER) };
}

pub fn stack(front_to_back: &[isize]) {
    let is_topmost = |window: isize| extra_style_of(window) & WS_EX_TOPMOST != 0;
    let mut above = HWND_TOP;
    for &window in front_to_back {
        let same_band = above == HWND_TOP || is_topmost(above as isize) == is_topmost(window);
        let after = if same_band { above } else { HWND_TOP };
        unsafe { SetWindowPos(window as HWND, after, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | LATER) };
        above = window as HWND;
    }
}

pub fn focused() -> isize {
    let window = unsafe { GetForegroundWindow() } as isize;
    if process_of(window) != std::process::id() {
        return window;
    }
    find_windows(&is_wanted).first().map_or(0, |place| place.window)
}

pub fn focus(window: isize) {
    if window != 0 {
        unsafe { SetForegroundWindow(window as HWND) };
    }
}
