mod desktop;
mod hand;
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

fn folder(variable: &str, usual: &str) -> Option<PathBuf> {
    let given = std::env::var_os(variable).map(PathBuf::from).filter(|path| path.is_absolute());
    let base = given.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(usual)))?;
    Some(base.join("window-gravity"))
}

pub fn notes_folder() -> Option<PathBuf> {
    folder("XDG_STATE_HOME", ".local/state")
}

pub fn settings_folder() -> Option<PathBuf> {
    folder("XDG_CONFIG_HOME", ".config")
}

pub fn wait_for_frame(resting: bool) {
    std::thread::sleep(Duration::from_millis(if resting { 30 } else { 7 }));
}
