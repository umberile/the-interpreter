#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod content;
mod icon;
mod play;
mod save;
mod ui;

fn main() {
    app::catch_crashes();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        // Draw the screens to picture files without opening a window.
        Some("--pictures") => app::pictures(args.get(1).map(String::as_str).unwrap_or("out")),
        // Say how different two folders of pictures are.
        Some("--compare") if args.len() == 3 => std::process::exit(app::compare(&args[1], &args[2])),
        // Play whole nights without a window and say how it went.
        Some("--check") => std::process::exit(app::check()),
        _ => {
            let at = args.iter().position(|a| a == "--try");
            app::run(at.map(|i| args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(5)))
        }
    }
}
