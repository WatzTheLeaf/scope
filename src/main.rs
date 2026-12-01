#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod import;
mod model;
mod ui;

fn main() -> eframe::Result {
    app::run()
}
