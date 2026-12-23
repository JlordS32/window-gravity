use super::desktop::{app_name, find_windows, owner_of, wide};
use super::ui::{is_loose, order, say, settings_changed, tell, use_hotkey};
use crate::play::Order;
use crate::settings::{self, HOTKEYS, Planet};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const START_UP: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const HELP: &str = "\
While your windows are loose:

Drag a window to throw it
Right-click to set off an explosion
Hold the middle button for a black hole
Space shakes everything
Arrow keys tilt the screen
Esc puts everything back

With \"Grab by the title bar only\" on, you can keep using your windows, and only Esc keeps working as a key.";

#[derive(Clone)]
enum Choice {
    Switch,
    Planet(Planet),
    Sounds,
    TitleBarOnly,
    Never(String),
    Hotkey(String),
    StartUp,
    Help,
    Quit,
}

struct Menu {
    handle: HMENU,
}

impl Menu {
    fn new() -> Self {
        Self { handle: unsafe { CreatePopupMenu() } }
    }

    fn add(&self, choices: &mut Vec<Choice>, choice: Choice, text: &str, ticked: bool) {
        choices.push(choice);
        let flags = MF_STRING | if ticked { MF_CHECKED } else { 0 };
        unsafe { AppendMenuW(self.handle, flags, choices.len(), wide(text).as_ptr()) };
    }

    fn line(&self) {
        unsafe { AppendMenuW(self.handle, MF_SEPARATOR, 0, null()) };
    }

    fn nest(&self, menu: Menu, text: &str) {
        unsafe { AppendMenuW(self.handle, MF_POPUP, menu.handle as usize, wide(text).as_ptr()) };
    }
}

pub fn open(window: HWND) {
    let settings = settings::get();
    let mut choices = Vec::new();
    let menu = Menu::new();
    let switch = if is_loose() { "Put everything back" } else { "Drop my windows" };
    menu.add(&mut choices, Choice::Switch, &format!("{switch}\t{}", settings.hotkey), false);
    menu.line();

    let planets = Menu::new();
    for planet in Planet::ALL {
        planets.add(&mut choices, Choice::Planet(planet), planet.name(), planet == settings.planet);
    }
    menu.nest(planets, "Gravity");

    let hotkeys = Menu::new();
    let custom = Some(settings.hotkey.as_str()).filter(|hotkey| !HOTKEYS.contains(hotkey));
    for hotkey in HOTKEYS.into_iter().chain(custom) {
        hotkeys.add(&mut choices, Choice::Hotkey(hotkey.to_string()), hotkey, hotkey == settings.hotkey);
    }
    menu.nest(hotkeys, "Hotkey");

    let apps = Menu::new();
    let mut names: Vec<String> = find_windows(&|process| process != std::process::id())
        .iter()
        .filter_map(|place| app_name(owner_of(place.window)))
        .collect();
    names.extend(settings.never.iter().cloned());
    names.sort();
    names.dedup();
    for name in names {
        let ticked = settings.never.contains(&name);
        apps.add(&mut choices, Choice::Never(name.clone()), &name, ticked);
    }
    menu.nest(apps, "Never drop");

    menu.add(&mut choices, Choice::Sounds, "Sounds", settings.sounds);
    menu.add(&mut choices, Choice::TitleBarOnly, "Grab by the title bar only", settings.title_bar_only);
    menu.add(&mut choices, Choice::StartUp, "Start with Windows", starts_with_windows());
    menu.line();
    menu.add(&mut choices, Choice::Help, "What can I do?", false);
    menu.add(&mut choices, Choice::Quit, "Quit", false);

    let mut at = POINT::default();
    let picked = unsafe {
        GetCursorPos(&mut at);
        SetForegroundWindow(window);
        let picked = TrackPopupMenu(menu.handle, TPM_RETURNCMD | TPM_NONOTIFY, at.x, at.y, 0, window, null());
        DestroyMenu(menu.handle);
        picked as usize
    };
    if let Some(choice) = picked.checked_sub(1).and_then(|index| choices.get(index)) {
        follow(window, choice.clone());
    }
}

fn follow(window: HWND, choice: Choice) {
    match choice {
        Choice::Switch => return order(Order::Switch),
        Choice::Quit => return order(Order::Quit),
        Choice::Help => {
            std::thread::spawn(|| say(HELP));
            return;
        }
        Choice::StartUp => return start_with_windows(!starts_with_windows()),
        Choice::Planet(planet) => settings::change(|settings| settings.planet = planet),
        Choice::Sounds => settings::change(|settings| settings.sounds = !settings.sounds),
        Choice::TitleBarOnly => settings::change(|settings| settings.title_bar_only = !settings.title_bar_only),
        Choice::Never(name) => settings::change(|settings| {
            if settings.never.contains(&name) {
                settings.never.retain(|never| *never != name);
            } else {
                settings.never.push(name);
            }
        }),
        Choice::Hotkey(hotkey) => change_hotkey(window, &hotkey),
    }
    settings_changed(window);
}

fn change_hotkey(window: HWND, hotkey: &str) {
    let before = settings::get().hotkey;
    settings::change(|settings| settings.hotkey = hotkey.to_string());
    if use_hotkey(window) {
        tell(window, "New hotkey", &format!("Press {hotkey} to drop your windows."));
    } else {
        settings::change(|settings| settings.hotkey = before);
        use_hotkey(window);
        tell(window, "That hotkey is taken", &format!("Another app already uses {hotkey}."));
    }
}

fn starts_with_windows() -> bool {
    let (key, name) = (wide(START_UP), wide("Window Gravity"));
    let nothing = null_mut();
    let flags = RRF_RT_REG_SZ;
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), flags, nothing, nothing.cast(), nothing.cast())
            == 0
    }
}

pub fn renew_start_up() {
    if starts_with_windows() {
        start_with_windows(true);
    }
}

fn start_with_windows(start: bool) {
    let (key, name) = (wide(START_UP), wide("Window Gravity"));
    let Ok(app) = std::env::current_exe() else { return };
    let app = wide(&format!("\"{}\"", app.display()));
    unsafe {
        if start {
            let size = (app.len() * 2) as u32;
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, app.as_ptr().cast(), size);
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
        }
    }
}
