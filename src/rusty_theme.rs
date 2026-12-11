//! Đồng bộ giao diện (theme, màu nhấn, backdrop Mica/Glass) từ RustyFiles settings.toml

use egui::{Color32, CornerRadius, Stroke, Visuals};
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct RustyPalette {
    pub is_dark: bool,
    pub accent: Color32,
    pub bg_window: Color32,
    pub bg_sidebar: Color32,
    pub bg_card: Color32,
    pub bg_card_hover: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub backdrop: String,
    pub source_label: String,
}

#[derive(Debug, Deserialize, Default)]
struct RustySettingsPartial {
    theme: Option<String>,
    accent_color: Option<String>,
    backdrop: Option<String>,
}

impl RustyPalette {
    /// Đọc cấu hình từ %APPDATA%\rustyfiles\settings.toml (hoặc RUSTYFILES_CONFIG_DIR)
    pub fn load(cli_theme: Option<&str>) -> Self {
        let mut theme_str = cli_theme.unwrap_or("dark").to_string();
        let mut accent_hex = String::new();
        let mut backdrop = "mica".to_string();
        let mut source_label = "Mặc định (Mica Dark)".to_string();

        if let Some(path) = rustyfiles_settings_path() {
            if let Ok(content) = std::fs::read_to_string(&path) {
                if let Ok(parsed) = toml::from_str::<RustySettingsPartial>(&content) {
                    if let Some(t) = parsed.theme {
                        theme_str = t;
                    }
                    if let Some(a) = parsed.accent_color {
                        accent_hex = a;
                    }
                    if let Some(b) = parsed.backdrop {
                        backdrop = b;
                    }
                    source_label = format!("Đồng bộ RustyFiles ({})", backdrop);
                }
            }
        }

        let is_dark = !matches!(theme_str.as_str(), "light");
        let accent = parse_hex_color(&accent_hex).unwrap_or(if is_dark {
            Color32::from_rgb(96, 165, 250) // Xanh Fluent hiện đại
        } else {
            Color32::from_rgb(37, 99, 235)
        });

        if is_dark {
            Self {
                is_dark: true,
                accent,
                bg_window: Color32::from_rgba_unmultiplied(18, 20, 26, 238),
                bg_sidebar: Color32::from_rgba_unmultiplied(24, 27, 35, 245),
                bg_card: Color32::from_rgba_unmultiplied(31, 35, 46, 235),
                bg_card_hover: Color32::from_rgba_unmultiplied(40, 46, 60, 245),
                border: Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                text_primary: Color32::from_rgb(241, 245, 249),
                text_muted: Color32::from_rgb(148, 163, 184),
                backdrop,
                source_label,
            }
        } else {
            Self {
                is_dark: false,
                accent,
                bg_window: Color32::from_rgba_unmultiplied(246, 248, 252, 245),
                bg_sidebar: Color32::from_rgba_unmultiplied(238, 242, 249, 250),
                bg_card: Color32::from_rgba_unmultiplied(255, 255, 255, 240),
                bg_card_hover: Color32::from_rgba_unmultiplied(241, 245, 249, 250),
                border: Color32::from_rgba_unmultiplied(15, 23, 42, 22),
                text_primary: Color32::from_rgb(15, 23, 42),
                text_muted: Color32::from_rgb(100, 116, 139),
                backdrop,
                source_label,
            }
        }
    }

    /// Áp dụng bảng màu vào egui Context
    pub fn apply_to_egui(&self, ctx: &egui::Context) {
        let mut visuals = if self.is_dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };

        visuals.panel_fill = self.bg_window;
        visuals.window_fill = self.bg_card;
        visuals.window_corner_radius = CornerRadius::same(14);
        visuals.window_stroke = Stroke::new(1.0_f32, self.border);
        visuals.selection.bg_fill = self.accent;
        visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);

        visuals.widgets.noninteractive.bg_fill = self.bg_card;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(10);

        visuals.widgets.inactive.bg_fill = self.bg_card;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, self.border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(10);

        visuals.widgets.hovered.bg_fill = self.bg_card_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.2_f32, self.accent);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(10);

        visuals.widgets.active.bg_fill = self.accent;
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
        visuals.widgets.active.corner_radius = CornerRadius::same(10);

        ctx.set_visuals(visuals);
    }
}

fn rustyfiles_settings_path() -> Option<PathBuf> {
    if let Ok(custom) = std::env::var("RUSTYFILES_CONFIG_DIR") {
        let p = PathBuf::from(custom).join("settings.toml");
        if p.exists() {
            return Some(p);
        }
    }
    std::env::var("APPDATA")
        .ok()
        .map(|a| PathBuf::from(a).join("rustyfiles").join("settings.toml"))
}

fn parse_hex_color(s: &str) -> Option<Color32> {
    let hex = s.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Color32::from_rgb(r, g, b))
}
