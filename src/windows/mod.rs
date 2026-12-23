mod desktop;
mod hand;
mod menu;
mod overlay;
mod speaker;
mod ui;

pub use desktop::*;
pub use hand::Hand;
pub use overlay::Effect;
pub use speaker::Speaker;
pub use ui::{Ui, run};

use std::path::PathBuf;
use std::time::Duration;
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, PM_REMOVE, PeekMessageW};

pub fn notes_folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Window Gravity"))
}

pub fn settings_folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("Window Gravity"))
}

pub fn wait_for_frame(resting: bool) {
    let mut message = MSG::default();
    while unsafe { PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_REMOVE) } != 0 {
        unsafe { DispatchMessageW(&message) };
    }
    if resting || unsafe { DwmFlush() } != 0 {
        std::thread::sleep(Duration::from_millis(if resting { 25 } else { 8 }));
    }
}
