use super::desktop::{instance, wide};
use super::menu;
use crate::home;
use crate::physics::Side;
use crate::play::{self, Order};
use crate::settings::{self, Key};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const SWITCH: i32 = 1;
const WHILE_LOOSE: [(i32, u16, Order); 6] = [
    (2, VK_ESCAPE, Order::PutBack),
    (3, VK_SPACE, Order::Shake),
    (4, VK_LEFT, Order::Tilt(Side::Left)),
    (5, VK_UP, Order::Tilt(Side::Top)),
    (6, VK_RIGHT, Order::Tilt(Side::Right)),
    (7, VK_DOWN, Order::Tilt(Side::Bottom)),
];
const TRAY: u32 = WM_APP + 1;
const LOOSENED: u32 = WM_APP + 2;
const TELL: u32 = WM_APP + 3;

static ORDERS: OnceLock<Mutex<Sender<Order>>> = OnceLock::new();
static LOOSE: AtomicBool = AtomicBool::new(false);
static FINISHED: AtomicBool = AtomicBool::new(false);
static TASKBAR_RESTARTED: AtomicU32 = AtomicU32::new(0);
static NEWS: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));

pub struct Ui {
    window: isize,
}

impl Ui {
    pub fn loosened(&self, loose: bool) {
        unsafe { PostMessageW(self.window as HWND, LOOSENED, loose as usize, 0) };
    }

    pub fn tell(&self, title: &str, text: &str) {
        tell(self.window as HWND, title, text);
    }
}

pub fn order(order: Order) {
    if let Some(orders) = ORDERS.get() {
        _ = orders.lock().unwrap_or_else(|broken| broken.into_inner()).send(order);
    }
}

pub fn is_loose() -> bool {
    LOOSE.load(Relaxed)
}

pub fn say(text: &str) {
    unsafe { MessageBoxW(null_mut(), wide(text).as_ptr(), wide("Window Gravity").as_ptr(), MB_ICONINFORMATION) };
}

pub fn run() {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    unsafe { CreateMutexW(null(), 0, wide("Window Gravity is running").as_ptr()) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        say(&format!("Window Gravity is already running. Press {} to drop your windows.", settings::get().hotkey));
        return;
    }
    std::panic::set_hook(Box::new(|crash| {
        home::put_everything_back();
        say(&format!("Window Gravity crashed, sorry. Your windows are back in place.\n\n{crash}"));
        std::process::exit(1);
    }));
    home::put_everything_back();
    menu::renew_start_up();

    let (orders, waiting) = channel();
    _ = ORDERS.set(Mutex::new(orders));
    let (ready, made) = channel();
    std::thread::spawn(move || {
        let window = make_window();
        _ = ready.send(window as isize);
        let mut message = MSG::default();
        while unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } > 0 {
            unsafe { DispatchMessageW(&message) };
        }
    });
    let window = made.recv().unwrap_or(0);
    play::run(waiting, Ui { window });
    FINISHED.store(true, Relaxed);
    show_icon(window as HWND, NIM_DELETE, "", "");
}

fn make_window() -> HWND {
    let name = wide("WindowGravity");
    let class = WNDCLASSW {
        lpfnWndProc: Some(on_message),
        hInstance: instance(),
        lpszClassName: name.as_ptr(),
        ..Default::default()
    };
    let window = unsafe {
        TASKBAR_RESTARTED.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), Relaxed);
        RegisterClassW(&class);
        CreateWindowExW(0, name.as_ptr(), null(), 0, 0, 0, 0, 0, null_mut(), null_mut(), instance(), null())
    };
    let hotkey = settings::get().hotkey;
    if use_hotkey(window) {
        let text = format!("Press {hotkey} to drop your windows. Press it again, or Esc, to put them back.");
        show_icon(window, NIM_ADD, "Window Gravity is on", &text);
    } else {
        let text = format!("Another app already uses {hotkey}. Pick a different hotkey in this icon's menu.");
        show_icon(window, NIM_ADD, "Window Gravity is on", &text);
    }
    window
}

pub fn use_hotkey(window: HWND) -> bool {
    let Some(hotkey) = settings::parse_hotkey(&settings::get().hotkey) else { return false };
    let mut held = MOD_NOREPEAT;
    for (wanted, modifier) in
        [(hotkey.ctrl, MOD_CONTROL), (hotkey.alt, MOD_ALT), (hotkey.shift, MOD_SHIFT), (hotkey.win, MOD_WIN)]
    {
        held |= if wanted { modifier } else { 0 };
    }
    let key = match hotkey.key {
        Key::Letter(letter) => letter as u32,
        Key::Function(number) => VK_F1 as u32 + number - 1,
    };
    unsafe {
        UnregisterHotKey(window, SWITCH);
        RegisterHotKey(window, SWITCH, held, key) != 0
    }
}

fn use_loose_keys(window: HWND, loose: bool) {
    LOOSE.store(loose, Relaxed);
    let only_escape = settings::get().title_bar_only;
    for (index, (id, key, _)) in WHILE_LOOSE.into_iter().enumerate() {
        unsafe {
            UnregisterHotKey(window, id);
            if loose && (index == 0 || !only_escape) {
                RegisterHotKey(window, id, MOD_NOREPEAT, key as u32);
            }
        }
    }
}

pub fn settings_changed(window: HWND) {
    use_loose_keys(window, is_loose());
    order(Order::SettingsChanged);
}

unsafe extern "system" fn on_message(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_HOTKEY => {
            let loose = WHILE_LOOSE.into_iter().find(|(id, ..)| *id == wparam as i32);
            order(loose.map_or(Order::Switch, |(.., order)| order));
        }
        TRAY if matches!(lparam as u32, WM_LBUTTONUP | WM_RBUTTONUP) => menu::open(window),
        LOOSENED => use_loose_keys(window, wparam != 0),
        TELL => {
            let (title, text) = NEWS.lock().map(|news| news.clone()).unwrap_or_default();
            show_icon(window, NIM_MODIFY, &title, &text);
        }
        WM_DISPLAYCHANGE => order(Order::ScreensChanged),
        WM_ENDSESSION if wparam != 0 => {
            order(Order::Quit);
            for _ in 0..400 {
                if FINISHED.load(Relaxed) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        WM_CLOSE => order(Order::Quit),
        _ if message == TASKBAR_RESTARTED.load(Relaxed) => show_icon(window, NIM_ADD, "", ""),
        _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
    0
}

pub fn tell(window: HWND, title: &str, text: &str) {
    if let Ok(mut news) = NEWS.lock() {
        *news = (title.to_string(), text.to_string());
    }
    unsafe { PostMessageW(window, TELL, 0, 0) };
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
    fill(&mut icon.szTip, &format!("Window Gravity ({})", settings::get().hotkey));
    fill(&mut icon.szInfoTitle, title);
    fill(&mut icon.szInfo, text);
    unsafe { Shell_NotifyIconW(action, &icon) };
}

fn fill(space: &mut [u16], text: &str) {
    let last = space.len() - 1;
    for (slot, letter) in space[..last].iter_mut().zip(text.encode_utf16()) {
        *slot = letter;
    }
}
