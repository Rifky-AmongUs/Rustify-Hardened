#![windows_subsystem = "windows"]

mod app;
mod config;
mod extensions;
mod logging;
mod memory;
mod platform;
mod tray;
mod webview;
mod window;

fn main() {
    std::process::exit(app::run());
}
