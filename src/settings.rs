use crate::physics::Gravity;
use crate::system;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

pub const HOTKEYS: [&str; 4] = ["Win+Shift+G", "Win+Shift+F9", "Ctrl+Shift+F9", "Ctrl+Alt+G"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Planet {
    Earth,
    Moon,
    Jupiter,
    Rubber,
    Space,
}

impl Planet {
    pub const ALL: [Planet; 5] = [Planet::Earth, Planet::Moon, Planet::Jupiter, Planet::Rubber, Planet::Space];

    pub fn name(self) -> &'static str {
        match self {
            Planet::Earth => "Earth",
            Planet::Moon => "Moon",
            Planet::Jupiter => "Jupiter",
            Planet::Rubber => "Rubber",
            Planet::Space => "Space",
        }
    }

    pub fn gravity(self) -> Gravity {
        let (strength, bounce) = match self {
            Planet::Earth => (3200.0, 0.35),
            Planet::Moon => (550.0, 0.5),
            Planet::Jupiter => (9000.0, 0.12),
            Planet::Rubber => (3200.0, 0.82),
            Planet::Space => (0.0, 0.9),
        };
        Gravity { strength, bounce, ..Gravity::default() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub planet: Planet,
    pub sounds: bool,
    pub title_bar_only: bool,
    pub hotkey: String,
    pub never: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            planet: Planet::Earth,
            sounds: true,
            title_bar_only: false,
            hotkey: HOTKEYS[0].to_string(),
            never: Vec::new(),
        }
    }
}

impl Settings {
    fn write(&self) -> String {
        let answer = |yes: bool| if yes { "yes" } else { "no" };
        let mut text = format!(
            "gravity = {}\nsounds = {}\ntitle bar only = {}\nhotkey = {}\n",
            self.planet.name(),
            answer(self.sounds),
            answer(self.title_bar_only),
            self.hotkey
        );
        for app in &self.never {
            text += &format!("never drops = {app}\n");
        }
        text
    }

    fn read(text: &str) -> Self {
        let mut settings = Self::default();
        for (name, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let value = value.trim();
            match name.trim() {
                "gravity" => {
                    let planet = Planet::ALL.into_iter().find(|planet| planet.name().eq_ignore_ascii_case(value));
                    settings.planet = planet.unwrap_or(settings.planet);
                }
                "sounds" => settings.sounds = !value.eq_ignore_ascii_case("no"),
                "title bar only" => settings.title_bar_only = value.eq_ignore_ascii_case("yes"),
                "hotkey" if parse_hotkey(value).is_some() => settings.hotkey = value.to_string(),
                "never drops" if !value.is_empty() => settings.never.push(value.to_lowercase()),
                _ => {}
            }
        }
        settings
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    pub key: Key,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Letter(char),
    Function(u32),
}

impl Default for Key {
    fn default() -> Self {
        Key::Letter('G')
    }
}

pub fn parse_hotkey(text: &str) -> Option<Hotkey> {
    let mut hotkey = Hotkey::default();
    let parts: Vec<String> = text.split('+').map(|part| part.trim().to_ascii_uppercase()).collect();
    let (key, held) = parts.split_last()?;
    for part in held {
        match part.as_str() {
            "CTRL" => hotkey.ctrl = true,
            "ALT" => hotkey.alt = true,
            "SHIFT" => hotkey.shift = true,
            "WIN" | "SUPER" => hotkey.win = true,
            _ => return None,
        }
    }
    let mut letters = key.chars();
    hotkey.key = match (letters.next()?, letters.next()) {
        (letter, None) if letter.is_ascii_alphanumeric() => Key::Letter(letter),
        ('F', Some(_)) => Key::Function(key[1..].parse().ok().filter(|number| (1..=12).contains(number))?),
        _ => return None,
    };
    let safe = hotkey.ctrl || hotkey.alt || hotkey.win;
    safe.then_some(hotkey)
}

static CURRENT: Mutex<Option<Settings>> = Mutex::new(None);

fn file() -> Option<PathBuf> {
    Some(system::settings_folder()?.join("settings.txt"))
}

fn current() -> MutexGuard<'static, Option<Settings>> {
    CURRENT.lock().unwrap_or_else(|broken| broken.into_inner())
}

pub fn get() -> Settings {
    current()
        .get_or_insert_with(|| {
            let text = file().and_then(|file| std::fs::read_to_string(file).ok()).unwrap_or_default();
            Settings::read(&text)
        })
        .clone()
}

pub fn change(how: impl FnOnce(&mut Settings)) {
    let mut settings = get();
    how(&mut settings);
    if let Some(file) = file() {
        _ = file.parent().map(std::fs::create_dir_all);
        _ = std::fs::write(file, settings.write());
    }
    *current() = Some(settings);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_being_written_down() {
        let settings = Settings {
            planet: Planet::Moon,
            sounds: false,
            title_bar_only: true,
            hotkey: "Ctrl+Shift+F9".to_string(),
            never: vec!["spotify.exe".to_string(), "code.exe".to_string()],
        };
        assert_eq!(Settings::read(&settings.write()), settings);
    }

    #[test]
    fn capitals_make_no_difference() {
        let text = "gravity = MOON\nsounds = No\ntitle bar only = Yes\nnever drops = XTerm\n";
        let settings = Settings::read(text);
        assert_eq!((settings.planet, settings.sounds, settings.title_bar_only), (Planet::Moon, false, true));
        assert_eq!(settings.never, ["xterm"]);
    }

    #[test]
    fn nonsense_in_the_file_falls_back_to_the_usual() {
        let text = "gravity = Pluto\nhotkey = G\nsounds\nwhat = ever\n= =\n";
        assert_eq!(Settings::read(text), Settings::default());
    }

    #[test]
    fn hotkeys_need_a_modifier_and_a_real_key() {
        let hotkey = parse_hotkey("win + shift + g").unwrap();
        assert!(hotkey.win && hotkey.shift && !hotkey.ctrl && !hotkey.alt);
        assert_eq!(hotkey.key, Key::Letter('G'));
        assert_eq!(parse_hotkey("Ctrl+F12").unwrap().key, Key::Function(12));
        for bad in ["", "G", "Shift+G", "Ctrl+", "Ctrl+F13", "Ctrl+Fx", "Hyper+G", "Ctrl+Space", "Ctrl+é", "Ctrl+Fé"]
        {
            assert_eq!(parse_hotkey(bad), None, "{bad}");
        }
        assert!(HOTKEYS.iter().all(|hotkey| parse_hotkey(hotkey).is_some()));
    }
}
