#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod hid_m6x;
mod infinity_scroll;
mod profiles;
mod swarm_click;
mod tester;
mod theme;
mod widgets;

use app::HyperMouseView;
use gpui::{
    px, size, App, AppContext, Application, Bounds, TitlebarOptions, WindowBackgroundAppearance,
    WindowBounds, WindowOptions,
};

fn main() {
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

    Application::with_platform(gpui_platform::current_platform(false)).run(move |cx: &mut App| {
        cx.activate(true);
        let bounds = Bounds::centered(None, size(px(1080.0), px(680.0)), cx);
        let theme_arg = cli_theme.clone();
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("HyperMouse — RustyFiles Add-on".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                window_background: WindowBackgroundAppearance::Blurred,
                ..Default::default()
            },
            move |_window, cx| cx.new(|cx| HyperMouseView::new(theme_arg, cx)),
        )
        .detach();
    });
}
