#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod fall;
#[cfg(windows)]
mod hand;
#[cfg_attr(not(windows), allow(dead_code))]
mod physics;

#[cfg(windows)]
fn main() {
    app::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Window Gravity only runs on Windows.");
}
