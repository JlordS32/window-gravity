#![cfg_attr(windows, windows_subsystem = "windows")]

mod effect;
mod fall;
mod home;
mod physics;
mod play;
mod settings;
mod sound;
#[cfg_attr(windows, path = "windows/mod.rs")]
#[cfg_attr(not(windows), path = "linux/mod.rs")]
mod system;

fn main() {
    system::run();
}
