#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod backdrop;
mod book;
mod content;
mod ears;
mod icon;
mod play;
mod print;
mod room;
mod save;
mod sheets;
mod system;
mod text;
mod trial;
mod ui;
mod voices;
mod window;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    system::catch_crashes(args.is_empty());
    match args.first().map(String::as_str) {
        // Draw the screens to picture files without opening a window.
        Some("--pictures") => app::pictures(args.get(1).map(String::as_str).unwrap_or("out")),
        // Write what a minute of a night sounds like.
        Some("--listen") => app::listen(args.get(1).map(String::as_str).unwrap_or("night.wav"), 60),
        // A piece of a night as pictures and sound.
        Some("--film") => app::film(&args[1..]),
        // Say how different two folders of pictures are.
        Some("--compare") if args.len() == 3 => std::process::exit(app::compare(&args[1], &args[2])),
        // Play whole nights without a window and say how it went.
        Some("--check") => std::process::exit(app::check()),
        _ => {
            let at = args.iter().position(|a| a == "--try");
            window::run(at.map(|i| args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(5)))
        }
    }
}
