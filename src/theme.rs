//! Hệ màu HyperMouse — Mica Precision (1:1 theo hypermouse_design_system.md)
//! Tự động đọc %APPDATA%\rustyfiles\settings.toml để đồng bộ Dark/Light & Accent với RustyFiles.

use gpui::{rgb, rgba, Hsla};
use serde::Deserialize;
use std::path::PathBuf;

pub const DPI_COLORS: [u32; 6] = [
    0xEF4444, // Đỏ
    0x3B82F6, // Xanh dương
    0x22C55E, // Xanh lá
    0xEAB308, // Vàng
    0xA855F7, // Tím
    0xE2E8F0, // Trắng bạc
];

#[derive(Debug, Clone)]
pub struct MicaTheme {
    pub is_dark: bool,
    pub primary: Hsla,
    pub on_primary: Hsla,
    pub primary_container: Hsla,
    pub on_primary_container: Hsla,
    pub secondary: Hsla,
    pub tertiary: Hsla,
    pub error: Hsla,
    pub error_container: Hsla,
    pub on_error_container: Hsla,
    pub status_success: Hsla,
    pub status_warning: Hsla,
    pub status_danger: Hsla,
    pub background: Hsla,
    pub surface: Hsla,
    pub surface_dim: Hsla,
    pub surface_lowest: Hsla,
    pub surface_low: Hsla,
    pub surface_container: Hsla,
    pub surface_high: Hsla,
    pub surface_highest: Hsla,
    pub on_surface: Hsla,
    pub on_surface_variant: Hsla,
    pub outline: Hsla,
    pub outline_variant: Hsla,
    pub sync_label: String,
}

#[derive(Debug, Deserialize, Default)]
struct RustySettingsPartial {
    theme: Option<String>,
    accent_color: Option<String>,
    backdrop: Option<String>,
}

impl MicaTheme {
    pub fn load(cli_theme: Option<&str>, sync_rustyfiles: bool) -> Self {
        let mut theme_str = cli_theme.unwrap_or("dark").to_string();
        let mut accent_hex = String::new();
        let mut backdrop = "mica".to_string();
        let mut sync_label = "Mica Precision • Dark".to_string();

        if sync_rustyfiles {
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
                        sync_label = format!("RustyFiles • {}", backdrop);
                    }
                }
            }
        }

        let is_dark = !matches!(theme_str.as_str(), "light");
        let custom_accent = parse_hex_u32(&accent_hex).map(|c| rgb(c).into());

        if is_dark {
            Self {
                is_dark: true,
                primary: custom_accent.unwrap_or_else(|| rgb(0x14B88A).into()),
                on_primary: rgb(0x042F25).into(),
                primary_container: rgb(0x18332E).into(),
                on_primary_container: rgb(0x34F5C5).into(),
                secondary: rgb(0x2EE5B5).into(),
                tertiary: rgb(0xF59E0B).into(),
                error: rgb(0xF87171).into(),
                error_container: rgba(0x7F1D1D66).into(),
                on_error_container: rgb(0xFEE2E2).into(),
                status_success: rgb(0x22C55E).into(),
                status_warning: rgb(0xEAB308).into(),
                status_danger: rgb(0xDC2626).into(),
                background: rgb(0x121519).into(),
                surface: rgb(0x15191E).into(),
                surface_dim: rgb(0x0E1115).into(),
                surface_lowest: rgb(0x0D1014).into(),
                surface_low: rgb(0x181C22).into(),
                surface_container: rgb(0x1E232B).into(),
                surface_high: rgb(0x252B34).into(),
                surface_highest: rgb(0x2E3540).into(),
                on_surface: rgb(0xF1F5F9).into(),
                on_surface_variant: rgb(0x94A3B8).into(),
                outline: rgb(0x64748B).into(),
                outline_variant: rgb(0x2C3440).into(),
                sync_label,
            }
        } else {
            Self {
                is_dark: false,
                primary: custom_accent.unwrap_or_else(|| rgb(0x006194).into()),
                on_primary: rgb(0xFFFFFF).into(),
                primary_container: rgb(0xC1E0FF).into(),
                on_primary_container: rgb(0x004A73).into(),
                secondary: rgb(0x43617C).into(),
                tertiary: rgb(0x894D00).into(),
                error: rgb(0xBA1A1A).into(),
                error_container: rgb(0xFFDAD6).into(),
                on_error_container: rgb(0x93000A).into(),
                status_success: rgb(0x16A34A).into(),
                status_warning: rgb(0xCA8A04).into(),
                status_danger: rgb(0xDC2626).into(),
                background: rgb(0xF7F9FF).into(),
                surface: rgb(0xF7F9FF).into(),
                surface_dim: rgb(0xD7DAE0).into(),
                surface_lowest: rgb(0xFFFFFF).into(),
                surface_low: rgb(0xF1F4FA).into(),
                surface_container: rgb(0xEBEEF4).into(),
                surface_high: rgb(0xE5E8EE).into(),
                surface_highest: rgb(0xDFE3E8).into(),
                on_surface: rgb(0x181C20).into(),
                on_surface_variant: rgb(0x3F4850).into(),
                outline: rgb(0x707881).into(),
                outline_variant: rgb(0xBFC7D2).into(),
                sync_label,
            }
        }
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

fn parse_hex_u32(s: &str) -> Option<u32> {
    let hex = s.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    u32::from_str_radix(hex, 16).ok()
}
