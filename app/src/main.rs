//! MCRustium — a liquid-glass launcher and dashboard for the Horizon Minecraft client.

mod app;
mod art;
mod launch;
mod model;
mod oauth;
mod pages;
mod pages_more;

use app::Mcrustium;
use rust_glass::prelude::*;

fn main() -> Result<(), String> {
    let options = Options {
        title: "MCRustium".into(),
        size: (1180.0, 780.0),
        min_size: Some((1000.0, 660.0)),
        icon: art::window_icon(),
        title_bar_follows_theme: true,
        ..Default::default()
    };
    run(options, Mcrustium::new())
}
