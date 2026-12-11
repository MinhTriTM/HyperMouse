#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod hid_m6x;
mod infinity_scroll;
mod rusty_theme;
mod swarm_click;
mod tester;
mod ui;

use ui::HyperMouseApp;

fn main() -> eframe::Result<()> {
    // Đọc tham số --theme chuẩn Addon RustyFiles
    let args: Vec<String> = std::env::args().collect();
    let mut cli_theme = None;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--theme" && i + 1 < args.len() {
            cli_theme = Some(args[i + 1].clone());
            i += 2;
        } else {
            i += 1;
        }
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("HyperMouse — RustyFiles Add-on")
            .with_inner_size([920.0, 600.0])
            .with_min_inner_size([760.0, 500.0]),
        ..Default::default()
    };

    eframe::run_native(
        "HyperMouse",
        options,
        Box::new(move |cc| Ok(Box::new(HyperMouseApp::new(cc, cli_theme)))),
    )
}
