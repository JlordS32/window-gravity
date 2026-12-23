use crate::desktop::{self, instance, say, wide};
use crate::fall::Fall;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::Duration;
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey, UnregisterHotKey, VK_ESCAPE,
};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const SWITCH: usize = 1;
const PUT_BACK: usize = 2;
const QUIT: usize = 3;
const HOW: &str = "Press Win+Shift+G to drop your windows. Press it again, or Esc, to put them back.";
const TRAY: u32 = WM_APP + 1;

static PUT_BACK_ASKED: AtomicBool = AtomicBool::new(false);
static SWITCH_ASKED: AtomicBool = AtomicBool::new(false);
static LOOSE: AtomicBool = AtomicBool::new(false);
static TASKBAR_RESTARTED: AtomicU32 = AtomicU32::new(0);

pub fn run() {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    unsafe { CreateMutexW(null(), 0, wide("Window Gravity is running").as_ptr()) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        say("Window Gravity is already running. Press Win+Shift+G to drop your windows.");
        return;
    }
    std::panic::set_hook(Box::new(|crash| {
        desktop::put_everything_back();
        say(&format!("Window Gravity crashed, sorry. Your windows are back in place.\n\n{crash}"));
        std::process::exit(1);
    }));
    desktop::put_everything_back();

    let window = make_window();
    let keys = MOD_WIN | MOD_SHIFT | MOD_NOREPEAT;
    if unsafe { RegisterHotKey(window, SWITCH as i32, keys, 'G' as u32) } == 0 {
        say("Another app already uses Win+Shift+G. You can still drop your windows from the icon next to the clock.");
    }
    show_icon(window, NIM_ADD, "Window Gravity is on", HOW);
    let mut fall: Option<Fall> = None;
    while handle_messages(fall.is_some()) {
        let put_back = PUT_BACK_ASKED.swap(false, Relaxed);
        if SWITCH_ASKED.swap(false, Relaxed) || (put_back && fall.is_some()) {
            fall = if fall.is_some() {
                None
            } else {
                let started = Fall::start(|process| process != std::process::id());
                if started.is_none() {
                    show_icon(window, NIM_MODIFY, "Nothing to drop", "There are no open windows that can fall.");
                }
                started
            };
            LOOSE.store(fall.is_some(), Relaxed);
            if fall.is_some() {
                unsafe { RegisterHotKey(window, PUT_BACK as i32, MOD_NOREPEAT, VK_ESCAPE as u32) };
            } else {
                forget_waiting_hotkeys(window);
                unsafe { UnregisterHotKey(window, PUT_BACK as i32) };
            }
        }
        if let Some(fall) = &mut fall {
            fall.frame();
            if fall.resting() || unsafe { DwmFlush() } != 0 {
                std::thread::sleep(Duration::from_millis(8));
            }
        }
    }
    drop(fall);
    desktop::forget();
    show_icon(window, NIM_DELETE, "", "");
}

fn handle_messages(busy: bool) -> bool {
    let mut message = MSG::default();
    if !busy {
        unsafe { WaitMessage() };
    }
    while unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) } != 0 {
        if message.message == WM_QUIT {
            return false;
        }
        unsafe { DispatchMessageW(&message) };
    }
    true
}

fn forget_waiting_hotkeys(window: HWND) {
    let mut message = MSG::default();
    while unsafe { PeekMessageW(&mut message, window, WM_HOTKEY, WM_HOTKEY, PM_REMOVE) } != 0 {}
}

fn make_window() -> HWND {
    let name = wide("WindowGravity");
    let class = WNDCLASSW {
        lpfnWndProc: Some(on_message),
        hInstance: instance(),
        lpszClassName: name.as_ptr(),
        ..Default::default()
    };
    unsafe {
        TASKBAR_RESTARTED.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), Relaxed);
        RegisterClassW(&class);
        CreateWindowExW(0, name.as_ptr(), null(), 0, 0, 0, 0, 0, null_mut(), null_mut(), instance(), null())
    }
}

unsafe extern "system" fn on_message(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_HOTKEY if wparam == PUT_BACK => PUT_BACK_ASKED.store(true, Relaxed),
        WM_HOTKEY => SWITCH_ASKED.store(true, Relaxed),
        TRAY if matches!(lparam as u32, WM_LBUTTONUP | WM_RBUTTONUP) => open_menu(window),
        WM_DISPLAYCHANGE => PUT_BACK_ASKED.store(true, Relaxed),
        WM_ENDSESSION if wparam != 0 => desktop::put_everything_back(),
        WM_CLOSE => unsafe { PostQuitMessage(0) },
        _ if message == TASKBAR_RESTARTED.load(Relaxed) => show_icon(window, NIM_ADD, "", ""),
        _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
    0
}

fn show_icon(window: HWND, action: u32, title: &str, text: &str) {
    let mut icon = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: 1,
        uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE | NIF_INFO,
        uCallbackMessage: TRAY,
        hIcon: unsafe { LoadIconW(instance(), 1 as _) },
        ..Default::default()
    };
    fill(&mut icon.szTip, "Window Gravity (Win+Shift+G)");
    fill(&mut icon.szInfoTitle, title);
    fill(&mut icon.szInfo, text);
    unsafe { Shell_NotifyIconW(action, &icon) };
}

fn fill(space: &mut [u16], text: &str) {
    for (slot, letter) in space.iter_mut().zip(wide(text)) {
        *slot = letter;
    }
}

fn open_menu(window: HWND) {
    let switch = if LOOSE.load(Relaxed) { "Put everything back" } else { "Drop my windows" };
    let mut at = POINT::default();
    unsafe {
        let menu = CreatePopupMenu();
        AppendMenuW(menu, MF_STRING, SWITCH, wide(&format!("{switch}\tWin+Shift+G")).as_ptr());
        AppendMenuW(menu, MF_STRING, QUIT, wide("Quit").as_ptr());
        GetCursorPos(&mut at);
        SetForegroundWindow(window);
        match TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY, at.x, at.y, 0, window, null()) as usize {
            SWITCH => SWITCH_ASKED.store(true, Relaxed),
            QUIT => PostQuitMessage(0),
            _ => {}
        }
        DestroyMenu(menu);
    }
}
