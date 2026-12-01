#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::Path;
use clap::Parser;
use crate::args::Args;
use crate::import::load;

mod app;
mod import;
mod model;
mod ui;
mod args;

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    match args.check {
        Some(path) => {
            load(Path::new(&path))?;
            Ok(())
        }
        None => {
            app::run()?;
            Ok(())
        }
    }
}
