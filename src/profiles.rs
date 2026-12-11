//! Quản lý Auto-Profile theo ứng dụng, Macro và cài đặt người dùng (lưu nguyên tử atomic write)

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MouseProfile {
    pub name: String,
    pub target_exes: Vec<String>,
    pub dpi_index: usize,
    pub polling_rate_idx: u8,
    pub enable_infinity_scroll: bool,
    pub enable_swarm_click: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MacroStep {
    pub key: String,
    pub is_down: bool,
    pub delay_ms: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedMacro {
    pub name: String,
    pub loop_mode: String, // "1 lần", "Lặp khi giữ", "Lặp bật/tắt"
    pub steps: Vec<MacroStep>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub sync_rustyfiles_theme: bool,
    pub osd_dpi_notify: bool,
    pub osd_low_battery_warn: bool,
    pub auto_power_save: bool,
    pub auto_profile_enabled: bool,
    pub exit_clears_ram: bool,
    pub active_profile_idx: usize,
    pub profiles: Vec<MouseProfile>,
    pub macros: Vec<SavedMacro>,
    pub button_bindings: [String; 6],
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            sync_rustyfiles_theme: true,
            osd_dpi_notify: true,
            osd_low_battery_warn: true,
            auto_power_save: false,
            auto_profile_enabled: true,
            exit_clears_ram: true,
            active_profile_idx: 0,
            profiles: vec![
                MouseProfile {
                    name: "Mặc định".into(),
                    target_exes: vec!["rustyfiles.exe".into()],
                    dpi_index: 2,
                    polling_rate_idx: 4,
                    enable_infinity_scroll: false,
                    enable_swarm_click: false,
                },
                MouseProfile {
                    name: "Gaming FPS".into(),
                    target_exes: vec!["VALORANT.exe".into(), "cs2.exe".into()],
                    dpi_index: 1,
                    polling_rate_idx: 4,
                    enable_infinity_scroll: false,
                    enable_swarm_click: true,
                },
                MouseProfile {
                    name: "Thiết kế (Figma / PS)".into(),
                    target_exes: vec!["Figma.exe".into(), "Photoshop.exe".into()],
                    dpi_index: 2,
                    polling_rate_idx: 3,
                    enable_infinity_scroll: true,
                    enable_swarm_click: false,
                },
                MouseProfile {
                    name: "Code & Đọc tài liệu".into(),
                    target_exes: vec!["Zed.exe".into(), "chrome.exe".into()],
                    dpi_index: 3,
                    polling_rate_idx: 3,
                    enable_infinity_scroll: true,
                    enable_swarm_click: false,
                },
            ],
            macros: vec![
                SavedMacro {
                    name: "Quick Copy & Paste".into(),
                    loop_mode: "1 lần".into(),
                    steps: vec![
                        MacroStep { key: "Ctrl".into(), is_down: true, delay_ms: 10 },
                        MacroStep { key: "C".into(), is_down: true, delay_ms: 15 },
                        MacroStep { key: "C".into(), is_down: false, delay_ms: 10 },
                        MacroStep { key: "Ctrl".into(), is_down: false, delay_ms: 20 },
                    ],
                },
                SavedMacro {
                    name: "Triple Burst Click".into(),
                    loop_mode: "Lặp khi giữ".into(),
                    steps: vec![
                        MacroStep { key: "LMB".into(), is_down: true, delay_ms: 25 },
                        MacroStep { key: "LMB".into(), is_down: false, delay_ms: 45 },
                    ],
                },
            ],
            button_bindings: [
                "Chuột trái (Mặc định)".into(),
                "Chuột phải (Mặc định)".into(),
                "Chuột giữa / Cuộn".into(),
                "Tiến tới (Forward)".into(),
                "Quay lại (Back)".into(),
                "Chuyển nấc DPI".into(),
            ],
        }
    }
}

impl AppSettings {
    fn config_path() -> Option<PathBuf> {
        std::env::var("APPDATA")
            .ok()
            .map(|a| PathBuf::from(a).join("hypermouse").join("config.json"))
    }

    pub fn load() -> Self {
        if let Some(path) = Self::config_path() {
            if let Ok(text) = std::fs::read_to_string(path) {
                if let Ok(parsed) = serde_json::from_str::<Self>(&text) {
                    return parsed;
                }
            }
        }
        Self::default()
    }

    /// Ghi file an toàn qua .tmp -> rename (atomic write)
    pub fn save(&self) -> Result<(), String> {
        let Some(path) = Self::config_path() else {
            return Err("Không tìm thấy APPDATA".into());
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp = path.with_extension("json.tmp");
        let data = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, data).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
        Ok(())
    }
}
