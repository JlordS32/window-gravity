use super::desktop::{X, connect, x};
use super::{hand, settings_folder};
use crate::home;
use crate::physics::Side;
use crate::play::{self, Order};
use crate::settings::{self, Hotkey, Key};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::channel;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::*;
use x11rb::wrapper::ConnectionExt as _;

const WHILE_LOOSE: [(u32, Order); 6] = [
    (0xFF1B, Order::PutBack),
    (0x0020, Order::Shake),
    (0xFF51, Order::Tilt(Side::Left)),
    (0xFF52, Order::Tilt(Side::Top)),
    (0xFF53, Order::Tilt(Side::Right)),
    (0xFF54, Order::Tilt(Side::Bottom)),
];
const FIRST_FUNCTION_KEY: u32 = 0xFFBE;

static KEYS: Mutex<Vec<(Keycode, Order)>> = Mutex::new(Vec::new());

pub struct Ui;

impl Ui {
    pub fn loosened(&self, loose: bool) {
        let only_escape = settings::get().title_bar_only;
        let screen = x();
        let mut keys = KEYS.lock().unwrap_or_else(|broken| broken.into_inner());
        for (key, _) in keys.drain(..) {
            _ = screen.connection.ungrab_key(key, screen.root, ModMask::ANY);
        }
        for (index, (symbol, order)) in WHILE_LOOSE.into_iter().enumerate() {
            if let Some(key) = keycode(symbol).filter(|_| loose && (index == 0 || !only_escape)) {
                _ = grab(key, ModMask::default());
                keys.push((key, order));
            }
        }
        if !loose {
            _ = use_hotkey();
        }
        _ = screen.connection.flush();
    }

    pub fn tell(&self, title: &str, text: &str) {
        tell(title, text);
    }
}

fn tell(title: &str, text: &str) {
    println!("{title}. {text}");
    let mut note = Command::new("notify-send");
    _ = note.args(["-a", "Window Gravity", title, text]).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

fn keycode(symbol: u32) -> Option<Keycode> {
    let connection = &x().connection;
    let (first, last) = (connection.setup().min_keycode, connection.setup().max_keycode);
    let map = connection.get_keyboard_mapping(first, last - first + 1).ok()?.reply().ok()?;
    let row = map.keysyms.chunks(map.keysyms_per_keycode as usize).position(|row| row.contains(&symbol))?;
    Some(first + row as u8)
}

fn grab(key: Keycode, held: ModMask) -> bool {
    let screen = x();
    [ModMask::default(), ModMask::LOCK, ModMask::M2, ModMask::LOCK | ModMask::M2].into_iter().all(|locks| {
        let (mode, held) = (GrabMode::ASYNC, held | locks);
        let asked = screen.connection.grab_key(false, screen.root, held, key, mode, mode);
        asked.is_ok_and(|asked| asked.check().is_ok())
    })
}

fn parts_of(hotkey: Hotkey) -> (u32, ModMask) {
    let symbol = match hotkey.key {
        Key::Letter(letter) => letter.to_ascii_lowercase() as u32,
        Key::Function(number) => FIRST_FUNCTION_KEY + number - 1,
    };
    let mut held = ModMask::default();
    for (wanted, modifier) in [
        (hotkey.ctrl, ModMask::CONTROL),
        (hotkey.alt, ModMask::M1),
        (hotkey.shift, ModMask::SHIFT),
        (hotkey.win, ModMask::M4),
    ] {
        if wanted {
            held |= modifier;
        }
    }
    (symbol, held)
}

fn use_hotkey() -> Option<Keycode> {
    let (symbol, held) = parts_of(settings::parse_hotkey(&settings::get().hotkey)?);
    let key = keycode(symbol)?;
    grab(key, held).then_some(key)
}

fn is_the_only_one() -> Option<bool> {
    let X { connection, root, atoms } = x();
    let window = connection.generate_id().ok()?;
    let looks = CreateWindowAux::new();
    let kind = WindowClass::INPUT_ONLY;
    connection.create_window(0, window, *root, -1, -1, 1, 1, 0, kind, 0, &looks).ok()?;
    let running = atoms._WINDOW_GRAVITY_IS_RUNNING;
    connection.grab_server().ok()?;
    let free = connection.get_selection_owner(running).ok()?.reply().map(|reply| reply.owner == x11rb::NONE);
    if free.as_ref().is_ok_and(|&free| free) {
        connection.set_selection_owner(window, running, x11rb::CURRENT_TIME).ok()?;
    }
    connection.ungrab_server().ok()?;
    connection.sync().ok()?;
    free.ok()
}

fn is_repeat(press: &KeyPressEvent, released: Option<(Keycode, Timestamp)>) -> bool {
    released.is_some_and(|(key, at)| key == press.detail && press.time.wrapping_sub(at) < 5)
}

pub fn run() {
    let settings = settings::get();
    let file = settings_folder().map(|folder| folder.join("settings.txt"));
    if std::env::args().len() > 1 {
        println!("Window Gravity {}\n", env!("CARGO_PKG_VERSION"));
        println!("Run it without options, then press {} to drop your windows.", settings.hotkey);
        println!("Drag to throw, right-click to blow up, hold the middle button for a black hole.");
        println!("Space shakes, arrow keys tilt the screen, Esc puts everything back. Ctrl+C here quits.");
        if let Some(file) = &file {
            println!("Settings are in {}", file.display());
        }
        return;
    }
    if connect().is_none() {
        eprintln!("Window Gravity needs an X11 session. Wayland doesn't let apps move each other's windows.");
        std::process::exit(1);
    }
    if is_the_only_one() == Some(false) {
        tell("Window Gravity is already running", &format!("Press {} to drop your windows.", settings.hotkey));
        return;
    }
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        eprintln!("This is a Wayland session, so only apps that run through XWayland can fall.");
    }
    if file.is_some_and(|file| !file.exists()) {
        settings::change(|_| {});
    }
    std::panic::set_hook(Box::new(|crash| {
        eprintln!("Window Gravity crashed, sorry. Your windows are back in place.\n{crash}");
        home::put_everything_back();
        std::process::exit(1);
    }));
    home::put_everything_back();

    let Some(hotkey) = use_hotkey() else {
        eprintln!("Another app already uses {}. Pick a different hotkey in settings.txt.", settings.hotkey);
        std::process::exit(1);
    };
    let (orders, waiting) = channel();
    let quit = orders.clone();
    _ = ctrlc::set_handler(move || _ = quit.send(Order::Quit));
    let screen = x();
    let watch = ChangeWindowAttributesAux::new().event_mask(EventMask::STRUCTURE_NOTIFY);
    _ = screen.connection.change_window_attributes(screen.root, &watch);
    _ = screen.connection.sync();
    std::thread::spawn(move || {
        let mut released = None;
        while let Ok(event) = screen.connection.wait_for_event() {
            let order = match event {
                Event::KeyRelease(release) => {
                    released = Some((release.detail, release.time));
                    None
                }
                Event::KeyPress(press) if is_repeat(&press, released) => None,
                Event::KeyPress(press) if press.detail == hotkey => Some(Order::Switch),
                Event::KeyPress(press) => {
                    let keys = KEYS.lock().unwrap_or_else(|broken| broken.into_inner());
                    keys.iter().find(|(key, _)| *key == press.detail).map(|&(_, order)| order)
                }
                Event::ConfigureNotify(change) if change.window == screen.root => Some(Order::ScreensChanged),
                Event::ButtonPress(press) => {
                    hand::pressed(&press);
                    None
                }
                Event::ButtonRelease(release) => {
                    hand::released(&release);
                    None
                }
                Event::MotionNotify(motion) => {
                    hand::moved(&motion);
                    None
                }
                _ => None,
            };
            if let Some(order) = order
                && orders.send(order).is_err()
            {
                break;
            }
        }
        _ = orders.send(Order::Quit);
    });
    tell("Window Gravity is on", &format!("Press {} to drop your windows.", settings.hotkey));
    play::run(waiting, Ui);
}
