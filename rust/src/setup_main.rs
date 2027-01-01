#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// The installer shares several modules with the application and keeps a few
// helpers that are only reached through tests or optional dialogs.
#![allow(dead_code)]

mod autostart;
mod gcc;
mod log;
mod model;
mod models_generated;
mod runner;
mod setup_core;
mod setup_gcc;
mod setup_install;
mod setup_ui;
mod setup_win;
mod ui_theme;
mod winmsg;
mod wmi_gb;

fn main() {
    setup_ui::main_entry();
}
