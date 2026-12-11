//! Giao diện HyperMouse v1.1 — Rust + GPUI 0.3.0
//! Port 1:1 trọn bộ 8 Pages từ thiết kế Stitch "HyperMouse — Mica Precision"
//! Nhúng trực tiếp ảnh PNG chuột Legion M6X SE chính chủ và đồng bộ theme RustyFiles.

use crate::hid_m6x::{M6xConfig, M6xDriver};
use crate::infinity_scroll::{InfinityScrollEngine, ScrollDirection};
use crate::profiles::{AppSettings, MouseProfile};
use crate::swarm_click::{ClickButton, SwarmClickEngine, TriggerMode};
use crate::tester::MouseTester;
use crate::theme::{MicaTheme, DPI_COLORS};
use crate::widgets::{
    btn_primary, btn_secondary, mica_card, page_heading, seg_pill, stat_chip, toggle_switch,
    visual_bar,
};
use gpui::prelude::*;
use gpui::{
    div, img, px, rgb, Context, FontWeight, Image, ImageFormat, IntoElement, MouseButton, Render,
    SharedString, Window, WindowControlArea,
};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

const MOUSE_SE_PNG: &[u8] = include_bytes!("../assets/mouse_M6X SE.png");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Overview,
    DpiSensor,
    ButtonsMacro,
    SwarmClick,
    InfinityScroll,
    AutoProfiles,
    MouseLab,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwarmPattern {
    Steady,
    Humanized,
    Burst,
    AutoHold,
}

pub struct HyperMouseView {
    theme: MicaTheme,
    cli_theme: Option<String>,
    mouse_img: Arc<Image>,
    page: Page,
    driver: M6xDriver,
    cfg: M6xConfig,
    settings: AppSettings,
    swarm: SwarmClickEngine,
    scroll: InfinityScrollEngine,
    tester: MouseTester,
    show_raw_hex: bool,
    split_xy_dpi: bool,
    angle_snapping: bool,
    ripple_control: bool,
    move_wakeup: bool,
    move_closelight: bool,
    led_mode: u8, // 0=Tắt, 1=Thở, 2=Sáng tĩnh
    selected_button: usize,
    selected_macro: usize,
    swarm_pattern: SwarmPattern,
    burst_count: u8,
    safety_max_clicks: u32,
    inertia_enabled: bool,
    inertia_friction: u8,
    horizontal_scroll_shift: bool,
    glass_opacity_pct: u8,
    last_pressed_btn: Option<usize>,
    last_battery_poll: Instant,
}

impl HyperMouseView {
    pub fn new(cli_theme: Option<String>, cx: &mut Context<Self>) -> Self {
        let settings = AppSettings::load();
        let theme = MicaTheme::load(cli_theme.as_deref(), settings.sync_rustyfiles_theme);
        let mouse_img = Arc::new(Image::from_bytes(ImageFormat::Png, MOUSE_SE_PNG.to_vec()));

        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(200))
                .await;
            let ok = this.update(cx, |view, cx| {
                view.tester.tick();
                if view.driver.status.connected
                    && view.last_battery_poll.elapsed() > Duration::from_secs(20)
                {
                    let _ = view.driver.poll_device_info();
                    view.last_battery_poll = Instant::now();
                }
                cx.notify();
            });
            if ok.is_err() {
                break;
            }
        })
        .detach();

        Self {
            theme,
            cli_theme,
            mouse_img,
            page: Page::Overview,
            driver: M6xDriver::new(),
            cfg: M6xConfig::default(),
            settings,
            swarm: SwarmClickEngine::start(),
            scroll: InfinityScrollEngine::start(),
            tester: MouseTester::default(),
            show_raw_hex: true,
            split_xy_dpi: false,
            angle_snapping: false,
            ripple_control: false,
            move_wakeup: true,
            move_closelight: false,
            led_mode: 1,
            selected_button: 0,
            selected_macro: 0,
            swarm_pattern: SwarmPattern::Humanized,
            burst_count: 3,
            safety_max_clicks: 0,
            inertia_enabled: true,
            inertia_friction: 4,
            horizontal_scroll_shift: true,
            glass_opacity_pct: 92,
            last_pressed_btn: None,
            last_battery_poll: Instant::now(),
        }
    }

    fn refresh_theme(&mut self) {
        self.theme = MicaTheme::load(
            self.cli_theme.as_deref(),
            self.settings.sync_rustyfiles_theme,
        );
    }

    fn save_settings(&mut self) {
        let _ = self.settings.save();
    }

    fn current_hz(&self) -> u16 {
        match self.cfg.polling_rate_idx {
            1 => 125,
            2 => 250,
            3 => 500,
            _ => 1000,
        }
    }

    // ==================== GLOBAL SHELL (STITCH 1:1) ====================

    fn render_titlebar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let profile_name = self
            .settings
            .profiles
            .get(self.settings.active_profile_idx)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "Mặc định".into());
        let bat_text = match self.driver.status.battery_percent {
            Some(b) => format!("{}%{}", b, if self.driver.status.is_charging { " ⚡" } else { "" }),
            None => "--%".into(),
        };

        div()
            .h(px(40.0))
            .w_full()
            .px(px(12.0))
            .flex()
            .items_center()
            .justify_between()
            .bg(self.theme.surface_low)
            .border_b_1()
            .border_color(self.theme.outline_variant)
            // Vùng kéo cửa sổ (trái + giữa)
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .window_control_area(WindowControlArea::Drag)
                    .child(
                        div()
                            .w(px(22.0))
                            .h(px(22.0))
                            .rounded(px(6.0))
                            .bg(self.theme.primary_container)
                            .border_1()
                            .border_color(self.theme.secondary)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(self.theme.on_primary_container)
                            .child("M"),
                    )
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(self.theme.on_surface)
                            .child("HyperMouse"),
                    )
                    .child(
                        div()
                            .px(px(7.0))
                            .py(px(2.0))
                            .rounded(px(9999.0))
                            .bg(self.theme.primary_container)
                            .text_size(px(10.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(self.theme.on_primary_container)
                            .child("v1.1 • RustyFiles Add-on"),
                    ),
            )
            // Cụm bên phải: Profile + Pin + 3 nút cửa sổ
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .id("quick_profile_cycle")
                            .px(px(9.0))
                            .py(px(3.5))
                            .rounded(px(6.0))
                            .bg(self.theme.surface_container)
                            .border_1()
                            .border_color(self.theme.outline_variant)
                            .text_size(px(11.0))
                            .text_color(self.theme.on_surface)
                            .cursor_pointer()
                            .hover(|s| s.border_color(self.theme.secondary))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.settings.profiles.is_empty() {
                                    this.settings.active_profile_idx =
                                        (this.settings.active_profile_idx + 1)
                                            % this.settings.profiles.len();
                                    let p =
                                        this.settings.profiles[this.settings.active_profile_idx].clone();
                                    this.cfg.active_dpi_index = p.dpi_index.min(5);
                                    this.cfg.polling_rate_idx = p.polling_rate_idx;
                                    this.save_settings();
                                    cx.notify();
                                }
                            }))
                            .child(format!("Profile: {} ▾", profile_name)),
                    )
                    .child(
                        div()
                            .px(px(8.0))
                            .py(px(3.5))
                            .rounded(px(6.0))
                            .bg(self.theme.surface_container)
                            .border_1()
                            .border_color(self.theme.outline_variant)
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(self.theme.secondary)
                            .child(format!("Pin {}", bat_text)),
                    )
                    .child(
                        div()
                            .id("win_min")
                            .w(px(28.0))
                            .h(px(26.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(self.theme.on_surface_variant)
                            .cursor_pointer()
                            .hover(|s| s.bg(self.theme.surface_high).text_color(self.theme.on_surface))
                            .on_click(|_, window, _| window.minimize_window())
                            .child("—"),
                    )
                    .child(
                        div()
                            .id("win_max")
                            .w(px(28.0))
                            .h(px(26.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(self.theme.on_surface_variant)
                            .cursor_pointer()
                            .hover(|s| s.bg(self.theme.surface_high).text_color(self.theme.on_surface))
                            .on_click(|_, window, _| window.zoom_window())
                            .child("□"),
                    )
                    .child(
                        div()
                            .id("win_close")
                            .w(px(28.0))
                            .h(px(26.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(self.theme.on_surface_variant)
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(0xDC2626)).text_color(rgb(0xFFFFFF)))
                            .on_click(|_, _, cx| cx.quit())
                            .child("✕"),
                    ),
            )
    }

    fn nav_btn(
        &self,
        id: &'static str,
        target: Page,
        label: &str,
        badge: Option<&str>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let selected = self.page == target;
        div()
            .id(id)
            .w_full()
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(6.0))
            .flex()
            .items_center()
            .justify_between()
            .cursor_pointer()
            .border_l_4()
            .when(selected, |d| {
                d.bg(self.theme.primary_container)
                    .border_color(self.theme.secondary)
            })
            .when(!selected, |d| {
                d.border_color(gpui::transparent_black())
                    .hover(|s| s.bg(self.theme.surface_container))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.page = target;
                cx.notify();
            }))
            .child(
                div()
                    .text_size(px(12.5))
                    .font_weight(if selected {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(if selected {
                        self.theme.on_primary_container
                    } else {
                        self.theme.on_surface_variant
                    })
                    .child(label.to_string()),
            )
            .when_some(badge, |d, b| {
                d.child(
                    div()
                        .px(px(5.0))
                        .py(px(1.0))
                        .rounded(px(4.0))
                        .bg(self.theme.surface_high)
                        .text_size(px(9.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(self.theme.on_surface_variant)
                        .child(b.to_string()),
                )
            })
    }

    fn render_sidebar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let connected = self.driver.status.connected;
        let model_name = self
            .driver
            .status
            .model
            .map(|m| m.display_name())
            .unwrap_or("Lenovo Legion M6X SE");
        let dpi_cur = self.cfg.dpi_levels[self.cfg.active_dpi_index];
        let hz_cur = self.current_hz();
        let bat = self.driver.status.battery_percent;
        let bat_frac = bat.map(|b| b as f32 / 100.0).unwrap_or(0.0);

        div()
            .w(px(236.0))
            .h_full()
            .p(px(10.0))
            .flex()
            .flex_col()
            .justify_between()
            .bg(self.theme.surface_low)
            .border_r_1()
            .border_color(self.theme.outline_variant)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    // Mini Device Card chuẩn Stitch
                    .child(
                        div()
                            .p(px(10.0))
                            .rounded(px(8.0))
                            .bg(self.theme.surface_container)
                            .border_1()
                            .border_color(self.theme.outline_variant)
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .w(px(7.0))
                                                    .h(px(7.0))
                                                    .rounded(px(9999.0))
                                                    .bg(if connected {
                                                        self.theme.status_success
                                                    } else {
                                                        self.theme.status_warning
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(self.theme.on_surface)
                                                    .child(if connected {
                                                        "2.4G Wireless"
                                                    } else {
                                                        "Chưa kết nối"
                                                    }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(self.theme.secondary)
                                            .child(
                                                bat.map(|b| format!("{}%", b))
                                                    .unwrap_or_else(|| "--%".into()),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(self.theme.on_surface_variant)
                                    .child(model_name),
                            )
                            // Thanh pin mini
                            .child(
                                div()
                                    .w_full()
                                    .h(px(4.0))
                                    .rounded(px(9999.0))
                                    .bg(self.theme.surface_highest)
                                    .child(
                                        div()
                                            .w(px((192.0 * bat_frac).max(4.0)))
                                            .h(px(4.0))
                                            .rounded(px(9999.0))
                                            .bg(self.theme.secondary),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(self.theme.outline)
                                    .child(format!("{} DPI  •  {} Hz", dpi_cur, hz_cur)),
                            ),
                    )
                    // 3 nhóm điều hướng chuẩn Stitch
                    .child(
                        div()
                            .px(px(6.0))
                            .pt(px(2.0))
                            .text_size(px(10.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(self.theme.outline)
                            .child("THIẾT BỊ"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(self.nav_btn("n1", Page::Overview, "Tổng quan & Telemetry", None, cx))
                            .child(self.nav_btn("n2", Page::DpiSensor, "DPI & Cảm biến", None, cx))
                            .child(self.nav_btn("n3", Page::ButtonsMacro, "Gán nút & Macro", None, cx)),
                    )
                    .child(
                        div()
                            .px(px(6.0))
                            .pt(px(2.0))
                            .text_size(px(10.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(self.theme.outline)
                            .child("TĂNG TỐC"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(self.nav_btn("n4", Page::SwarmClick, "Auto Swarm Click", Some("F6"), cx))
                            .child(self.nav_btn("n5", Page::InfinityScroll, "Infinity Scroll", Some("F7"), cx))
                            .child(self.nav_btn("n6", Page::AutoProfiles, "Auto-Profile", None, cx)),
                    )
                    .child(
                        div()
                            .px(px(6.0))
                            .pt(px(2.0))
                            .text_size(px(10.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(self.theme.outline)
                            .child("CÔNG CỤ"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(self.nav_btn("n7", Page::MouseLab, "Mouse Lab (Kiểm thử)", None, cx))
                            .child(self.nav_btn("n8", Page::Settings, "Cài đặt & RustyFiles", None, cx)),
                    ),
            )
            // Sidebar Footer chuẩn Stitch
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .pt(px(8.0))
                    .border_t_1()
                    .border_color(self.theme.outline_variant)
                    .child(
                        div()
                            .px(px(8.0))
                            .py(px(5.0))
                            .rounded(px(6.0))
                            .bg(self.theme.surface_container)
                            .border_1()
                            .border_color(self.theme.outline_variant)
                            .text_size(px(11.0))
                            .text_color(self.theme.status_warning)
                            .child("⚠ ESC / F8 • Dừng khẩn cấp"),
                    )
                    .child(
                        div()
                            .px(px(4.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(self.theme.on_surface_variant)
                                    .child(self.theme.sync_label.clone()),
                            )
                            .child(
                                div()
                                    .w(px(6.0))
                                    .h(px(6.0))
                                    .rounded(px(9999.0))
                                    .bg(self.theme.secondary),
                            ),
                    ),
            )
    }

    // ==================== PAGE 1: TỔNG QUAN & TELEMETRY ====================

    fn render_page_overview(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let model = self
            .driver
            .status
            .model
            .map(|m| m.display_name())
            .unwrap_or("Lenovo Legion M6X SE (Chưa kết nối)");
        let pid_hex = if self.driver.status.pid != 0 {
            format!("VID:17EF • PID:{:04X} • MI_02", self.driver.status.pid)
        } else {
            "VID:17EF • Đang chờ M6X".into()
        };
        let bat = self.driver.status.battery_percent;
        let bat_str = bat.map(|b| format!("{}%", b)).unwrap_or_else(|| "--%".into());
        let est_hours = bat
            .map(|b| format!("Ước tính còn lại: ~{} giờ ở {} Hz • Độ trễ 1.0 ms", (b as u32 * 48) / 100, self.current_hz()))
            .unwrap_or_else(|| "Di chuyển chuột rồi bấm 'Đọc Pin ngay' để cập nhật".into());

        let dpi_color = rgb(DPI_COLORS[self.cfg.active_dpi_index.min(5)]);
        let dpi_cur = self.cfg.dpi_levels[self.cfg.active_dpi_index.min(5)];

        let swarm_cfg = self.swarm.config.lock().unwrap().clone();
        let swarm_active = self.swarm.active.load(Ordering::Relaxed);
        let swarm_total = self.swarm.total_clicks.load(Ordering::Relaxed);

        let scroll_cfg = self.scroll.config.lock().unwrap().clone();
        let scroll_active = self.scroll.active.load(Ordering::Relaxed);

        let cur_profile = self
            .settings
            .profiles
            .get(self.settings.active_profile_idx)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "Mặc định".into());

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(page_heading("Tổng quan & Telemetry", pid_hex, &self.theme))
            // 1. Hero Device Showcase chuẩn Stitch (Ảnh chuột thật + Vòng Pin + 4 nút 2x2 + Raw HID)
            .child(
                mica_card(&self.theme)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(14.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(14.0))
                                    // Khung ảnh chuột PNG thật + chấm LED DPI phát sáng
                                    .child(
                                        div()
                                            .relative()
                                            .w(px(76.0))
                                            .h(px(92.0))
                                            .p(px(6.0))
                                            .rounded(px(8.0))
                                            .bg(self.theme.surface_lowest)
                                            .border_1()
                                            .border_color(self.theme.outline_variant)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(img(self.mouse_img.clone()).h(px(78.0)))
                                            .child(
                                                div()
                                                    .absolute()
                                                    .bottom(px(6.0))
                                                    .right(px(6.0))
                                                    .w(px(10.0))
                                                    .h(px(10.0))
                                                    .rounded(px(9999.0))
                                                    .bg(dpi_color)
                                                    .border_1()
                                                    .border_color(self.theme.surface_lowest),
                                            ),
                                    )
                                    // Vòng tròn Pin
                                    .child(
                                        div()
                                            .w(px(78.0))
                                            .h(px(78.0))
                                            .rounded(px(9999.0))
                                            .bg(self.theme.surface_lowest)
                                            .border_4()
                                            .border_color(self.theme.secondary)
                                            .flex()
                                            .flex_col()
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                div()
                                                    .text_size(px(17.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(self.theme.secondary)
                                                    .child(bat_str),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(10.0))
                                                    .text_color(self.theme.status_success)
                                                    .child(if self.driver.status.is_charging {
                                                        "Đang sạc"
                                                    } else {
                                                        "Pin M6X"
                                                    }),
                                            ),
                                    )
                                    // Thông tin thiết bị
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(3.0))
                                            .child(
                                                div()
                                                    .text_size(px(15.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(self.theme.on_surface)
                                                    .child(model),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .text_color(self.theme.secondary)
                                                    .child(est_hours),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(self.theme.on_surface_variant)
                                                    .child(format!(
                                                        "{} • Profile: {}",
                                                        self.driver.status.last_message, cur_profile
                                                    )),
                                            ),
                                    ),
                            )
                            // Lưới 2x2 4 nút hành động chuẩn Stitch
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(6.0))
                                            .child(btn_primary("ov_bat", "Đọc Pin ngay", &self.theme).w(px(106.0)).on_click(
                                                cx.listener(|this, _, _, cx| {
                                                    let _ = this.driver.poll_device_info();
                                                    cx.notify();
                                                }),
                                            ))
                                            .child(btn_secondary("ov_scan", "Quét lại HID", &self.theme).w(px(102.0)).on_click(
                                                cx.listener(|this, _, _, cx| {
                                                    this.driver.reconnect();
                                                    cx.notify();
                                                }),
                                            )),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(6.0))
                                            .child(btn_secondary("ov_rst", "Khôi phục", &self.theme).w(px(106.0)).on_click(
                                                cx.listener(|this, _, _, cx| {
                                                    this.cfg = M6xConfig::default();
                                                    cx.notify();
                                                }),
                                            ))
                                            .child(
                                                btn_secondary(
                                                    "ov_raw",
                                                    if self.show_raw_hex { "Ẩn Raw HID" } else { "Raw HID" },
                                                    &self.theme,
                                                )
                                                .w(px(102.0))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.show_raw_hex = !this.show_raw_hex;
                                                    cx.notify();
                                                })),
                                            ),
                                    ),
                            ),
                    )
                    // Thanh Raw HID Console kèm CRC OK chuẩn Stitch
                    .when(self.show_raw_hex, |d| {
                        let hex_line = if self.driver.status.raw_info_hex.is_empty() {
                            "HID 0x10: (Chưa có gói tin — bấm 'Đọc Pin ngay')".to_string()
                        } else {
                            format!("HID 0x10: {}", self.driver.status.raw_info_hex)
                        };
                        d.child(
                            div()
                                .px(px(10.0))
                                .py(px(6.0))
                                .rounded(px(6.0))
                                .bg(self.theme.surface_lowest)
                                .border_1()
                                .border_color(self.theme.outline_variant)
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(self.theme.secondary)
                                        .child(hex_line),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(self.theme.status_success)
                                        .child(if self.driver.status.connected { "CRC OK" } else { "OFFLINE" }),
                                ),
                        )
                    }),
            )
            // 2. Quick Toggle Grid 2x2 đủ 4 thẻ chuẩn Stitch
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    // Hàng 1: Swarm Click + Infinity Scroll
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .child(
                                mica_card(&self.theme)
                                    .flex_1()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child("Auto Swarm Click (F6)"))
                                            .child(toggle_switch("qt_sw", swarm_cfg.armed, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                                let mut c = this.swarm.config.lock().unwrap();
                                                c.armed = !c.armed;
                                                cx.notify();
                                            }))),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_size(px(12.5))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(if swarm_active { self.theme.status_success } else { self.theme.secondary })
                                                    .child(format!("{:.0} CPS • ±{}ms", swarm_cfg.cps, swarm_cfg.jitter_ms)),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(self.theme.on_surface_variant)
                                                    .child(format!("Tổng: {} click", swarm_total)),
                                            ),
                                    ),
                            )
                            .child(
                                mica_card(&self.theme)
                                    .flex_1()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child("Infinity Scroll (F7)"))
                                            .child(toggle_switch("qt_sc", scroll_cfg.armed, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                                let mut c = this.scroll.config.lock().unwrap();
                                                c.armed = !c.armed;
                                                cx.notify();
                                            }))),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_size(px(12.5))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(if scroll_active { self.theme.status_success } else { self.theme.on_surface })
                                                    .child(format!("Tốc độ {:.0} • Mức {}", scroll_cfg.speed, scroll_cfg.smoothness)),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(self.theme.on_surface_variant)
                                                    .child(if scroll_cfg.direction == ScrollDirection::Down {
                                                        "Auto-Spin • Xuống ↓"
                                                    } else {
                                                        "Auto-Spin • Lên ↑"
                                                    }),
                                            ),
                                    ),
                            ),
                    )
                    // Hàng 2: Auto-Profile + Tiết kiệm pin thông minh
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .child(
                                mica_card(&self.theme)
                                    .flex_1()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child("Auto-Profile theo ứng dụng"))
                                            .child(toggle_switch("qt_ap", self.settings.auto_profile_enabled, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                                this.settings.auto_profile_enabled = !this.settings.auto_profile_enabled;
                                                this.save_settings();
                                                cx.notify();
                                            }))),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(div().text_size(px(11.5)).text_color(self.theme.secondary).child(format!("Đang dùng: {}", cur_profile)))
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(self.theme.on_surface_variant)
                                                    .child(format!("{} quy tắc sẵn sàng", self.settings.profiles.len())),
                                            ),
                                    ),
                            )
                            .child(
                                mica_card(&self.theme)
                                    .flex_1()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child("Tiết kiệm pin thông minh"))
                                            .child(toggle_switch("qt_eco", self.settings.auto_power_save, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                                this.settings.auto_power_save = !this.settings.auto_power_save;
                                                this.save_settings();
                                                cx.notify();
                                            }))),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(div().text_size(px(11.5)).text_color(self.theme.on_surface).child("Ngưỡng < 20% → 250 Hz"))
                                            .child(div().text_size(px(11.5)).text_color(self.theme.on_surface_variant).child("Tắt LED khi di chuyển")),
                                    ),
                            ),
                    ),
            )
            // 3. Hàng 6 Stat Chips Telemetry chuẩn Stitch
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(stat_chip("DPI chọn", format!("{} DPI", dpi_cur), Some(self.theme.secondary), &self.theme))
                    .child(stat_chip("Polling", format!("{} Hz", self.current_hz()), None, &self.theme))
                    .child(stat_chip("Debounce", format!("{} ms", self.cfg.debounce_ms), None, &self.theme))
                    .child(stat_chip("LOD", if self.cfg.lod_high { "2 mm".into() } else { "1 mm".into() }, None, &self.theme))
                    .child(stat_chip("Sleep", format!("{} phút", self.cfg.sleep_minutes), None, &self.theme))
                    .child(stat_chip("Click test", format!("{}", self.tester.total_test_clicks + swarm_total), None, &self.theme)),
            )
    }

    // ==================== PAGE 2: DPI, CẢM BIẾN & NĂNG LƯỢNG ====================

    fn render_page_dpi(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let max_dpi = self.driver.status.model.map(|m| m.max_dpi()).unwrap_or(8000);
        let active_idx = self.cfg.active_dpi_index.min(5);
        let active_dpi = self.cfg.dpi_levels[active_idx];
        let dpi_frac = (active_dpi as f32 - 100.0) / (max_dpi as f32 - 100.0).max(1.0);

        // Lưới 6 ô DPI Stage Tiles chuẩn Stitch (dải màu LED thật ở trên + số DPI lớn ở dưới)
        let mut tiles = div().flex().gap(px(6.0));
        for i in 0..6 {
            let is_sel = active_idx == i;
            let bar_col = rgb(DPI_COLORS[i]);
            tiles = tiles.child(
                div()
                    .id(("dpi_tile", i))
                    .flex_1()
                    .rounded(px(8.0))
                    .overflow_hidden()
                    .bg(self.theme.surface_lowest)
                    .cursor_pointer()
                    .when(is_sel, |d| d.border_2().border_color(self.theme.secondary))
                    .when(!is_sel, |d| d.border_1().border_color(self.theme.outline_variant))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.cfg.active_dpi_index = i;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w_full()
                            .py(px(3.0))
                            .bg(bar_col)
                            .flex()
                            .justify_center()
                            .text_size(px(10.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0x0D1014))
                            .child(format!("Nấc {}", i + 1)),
                    )
                    .child(
                        div()
                            .py(px(8.0))
                            .flex()
                            .justify_center()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if is_sel {
                                self.theme.secondary
                            } else {
                                self.theme.on_surface
                            })
                            .child(format!("{}", self.cfg.dpi_levels[i])),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(page_heading(
                "DPI, Cảm biến & Năng lượng",
                format!("PAW3395 • Max {} DPI", max_dpi),
                &self.theme,
            ))
            // Card 1: 6 nấc DPI độc lập X/Y (HID 0x04)
            .child(
                mica_card(&self.theme)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).child("6 nấc DPI độc lập X/Y"))
                                    .child(div().text_size(px(11.0)).text_color(self.theme.outline).child("HID 0x04"))
                                    .child(
                                        div()
                                            .px(px(8.0))
                                            .py(px(3.0))
                                            .rounded(px(6.0))
                                            .bg(self.theme.surface_lowest)
                                            .border_1()
                                            .border_color(self.theme.outline_variant)
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(div().text_size(px(11.0)).text_color(self.theme.on_surface_variant).child("Khóa X = Y"))
                                            .child(toggle_switch("lock_xy", !self.split_xy_dpi, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                                this.split_xy_dpi = !this.split_xy_dpi;
                                                cx.notify();
                                            }))),
                                    ),
                            )
                            .child(btn_primary("save_dpi", "Ghi DPI & Màu xuống chuột", &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                let _ = this.driver.apply_dpi(&this.cfg.dpi_levels, this.cfg.active_dpi_index);
                                cx.notify();
                            }))),
                    )
                    .child(tiles)
                    // Thanh chỉnh DPI trực quan cho nấc đang chọn
                    .child(
                        div()
                            .px(px(10.0))
                            .py(px(8.0))
                            .rounded(px(8.0))
                            .bg(self.theme.surface_lowest)
                            .border_1()
                            .border_color(self.theme.outline_variant)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .w(px(12.0))
                                            .h(px(12.0))
                                            .rounded(px(9999.0))
                                            .bg(rgb(DPI_COLORS[active_idx])),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(self.theme.on_surface_variant)
                                            .child(format!("Nấc {} ({})", active_idx + 1, if self.split_xy_dpi { "X/Y rời" } else { "X = Y" })),
                                    ),
                            )
                            .child(visual_bar(dpi_frac, 340.0, &self.theme))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(btn_secondary("dpi_m", "-100", &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        let i = this.cfg.active_dpi_index.min(5);
                                        this.cfg.dpi_levels[i] = this.cfg.dpi_levels[i].saturating_sub(100).max(100);
                                        cx.notify();
                                    })))
                                    .child(
                                        div()
                                            .w(px(74.0))
                                            .flex()
                                            .justify_center()
                                            .text_size(px(13.5))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(self.theme.secondary)
                                            .child(format!("{} DPI", active_dpi)),
                                    )
                                    .child(btn_secondary("dpi_p", "+100", &self.theme).on_click(cx.listener(move |this, _, _, cx| {
                                        let i = this.cfg.active_dpi_index.min(5);
                                        this.cfg.dpi_levels[i] = (this.cfg.dpi_levels[i] + 100).min(max_dpi);
                                        cx.notify();
                                    }))),
                            ),
                    ),
            )
            // Hàng dưới 2 cột song song: Cảm biến (HID 0x02) + Năng lượng & Đèn (HID 0x07 & 0x05)
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    // Cột trái: Cảm biến chuyên sâu
                    .child(
                        mica_card(&self.theme)
                            .flex_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child("Cảm biến chuyên sâu"))
                                    .child(div().text_size(px(10.5)).text_color(self.theme.outline).child("HID 0x02")),
                            )
                            .child(
                                div()
                                    .p(px(4.0))
                                    .rounded(px(8.0))
                                    .bg(self.theme.surface_lowest)
                                    .border_1()
                                    .border_color(self.theme.outline_variant)
                                    .flex()
                                    .gap(px(4.0))
                                    .child(seg_pill("hz1", "125 Hz", self.cfg.polling_rate_idx == 1, &self.theme).flex_1().on_click(cx.listener(|this, _, _, cx| {
                                        this.cfg.polling_rate_idx = 1;
                                        let _ = this.driver.apply_polling_rate(1);
                                        cx.notify();
                                    })))
                                    .child(seg_pill("hz2", "250 Hz", self.cfg.polling_rate_idx == 2, &self.theme).flex_1().on_click(cx.listener(|this, _, _, cx| {
                                        this.cfg.polling_rate_idx = 2;
                                        let _ = this.driver.apply_polling_rate(2);
                                        cx.notify();
                                    })))
                                    .child(seg_pill("hz3", "500 Hz", self.cfg.polling_rate_idx == 3, &self.theme).flex_1().on_click(cx.listener(|this, _, _, cx| {
                                        this.cfg.polling_rate_idx = 3;
                                        let _ = this.driver.apply_polling_rate(3);
                                        cx.notify();
                                    })))
                                    .child(seg_pill("hz4", "1000 Hz", self.cfg.polling_rate_idx == 4, &self.theme).flex_1().on_click(cx.listener(|this, _, _, cx| {
                                        this.cfg.polling_rate_idx = 4;
                                        let _ = this.driver.apply_polling_rate(4);
                                        cx.notify();
                                    }))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(div().text_size(px(12.0)).text_color(self.theme.on_surface_variant).child("LOD:"))
                                            .child(seg_pill("lod1", "1 mm", !self.cfg.lod_high, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                                this.cfg.lod_high = false;
                                                cx.notify();
                                            })))
                                            .child(seg_pill("lod2", "2 mm", self.cfg.lod_high, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                                this.cfg.lod_high = true;
                                                cx.notify();
                                            }))),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(div().text_size(px(12.0)).text_color(self.theme.on_surface_variant).child(format!("Debounce: {} ms", self.cfg.debounce_ms)))
                                            .child(btn_secondary("db_m", "-", &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                                this.cfg.debounce_ms = this.cfg.debounce_ms.saturating_sub(1).max(2);
                                                cx.notify();
                                            })))
                                            .child(btn_secondary("db_p", "+", &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                                this.cfg.debounce_ms = (this.cfg.debounce_ms + 1).min(20);
                                                cx.notify();
                                            }))),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_size(px(12.0)).child("Angle Snapping (Vẽ thẳng CAD)"))
                                    .child(toggle_switch("t_ang", self.angle_snapping, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        this.angle_snapping = !this.angle_snapping;
                                        cx.notify();
                                    }))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_size(px(12.0)).child("Ripple Control (Lọc rung DPI cao)"))
                                    .child(toggle_switch("t_rip", self.ripple_control, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        this.ripple_control = !this.ripple_control;
                                        cx.notify();
                                    }))),
                            ),
                    )
                    // Cột phải: Năng lượng & Đèn
                    .child(
                        mica_card(&self.theme)
                            .flex_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child("Năng lượng & Đèn LED"))
                                    .child(div().text_size(px(10.5)).text_color(self.theme.outline).child("HID 0x07 • 0x05")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_size(px(12.0)).child(format!("Sleep Timer: {} phút", self.cfg.sleep_minutes)))
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(6.0))
                                            .child(btn_secondary("slp_m", "-1", &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                                this.cfg.sleep_minutes = this.cfg.sleep_minutes.saturating_sub(1);
                                                cx.notify();
                                            })))
                                            .child(btn_secondary("slp_p", "+1", &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                                this.cfg.sleep_minutes = (this.cfg.sleep_minutes + 1).min(30);
                                                cx.notify();
                                            }))),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_size(px(12.0)).child("Đánh thức khi di chuyển"))
                                    .child(toggle_switch("t_wk", self.move_wakeup, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        this.move_wakeup = !this.move_wakeup;
                                        cx.notify();
                                    }))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_size(px(12.0)).child("Tắt LED khi di chuyển"))
                                    .child(toggle_switch("t_mcl", self.move_closelight, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        this.move_closelight = !this.move_closelight;
                                        cx.notify();
                                    }))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(4.0))
                                            .child(seg_pill("led0", "Tắt", self.led_mode == 0, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                                this.led_mode = 0;
                                                cx.notify();
                                            })))
                                            .child(seg_pill("led1", "Thở", self.led_mode == 1, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                                this.led_mode = 1;
                                                cx.notify();
                                            })))
                                            .child(seg_pill("led2", "Tĩnh", self.led_mode == 2, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                                this.led_mode = 2;
                                                cx.notify();
                                            }))),
                                    )
                                    .child(btn_primary("save_sens", "Lưu xuống chuột", &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        let _ = this.driver.apply_sensor_params(this.cfg.lod_high, this.cfg.debounce_ms);
                                        let _ = this.driver.apply_sleep_time(this.cfg.sleep_minutes);
                                        cx.notify();
                                    }))),
                            ),
                    ),
            )
    }

    // ==================== PAGE 3: GÁN NÚT & MACRO STUDIO ====================

    fn render_page_buttons(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let btn_names = [
            "1. Chuột trái (LMB)",
            "2. Chuột phải (RMB)",
            "3. Con lăn (MMB)",
            "4. Hông trước (X2)",
            "5. Hông sau (X1)",
            "6. Nút DPI",
        ];
        let presets = [
            "Chuột trái (Mặc định)",
            "Chuột phải (Mặc định)",
            "Chuyển nấc DPI",
            "Sniper DPI (Giữ)",
            "Bật Auto Swarm Click",
            "Bật Infinity Scroll",
            "Copy (Ctrl+C)",
            "Paste (Ctrl+V)",
            "Mở RustyFiles",
            "Vô hiệu hóa",
        ];

        let mut left_btns = div().flex().flex_col().gap(px(5.0));
        for (i, label) in btn_names.iter().enumerate() {
            let sel = self.selected_button == i;
            left_btns = left_btns.child(
                div()
                    .id(("mb", i))
                    .px(px(10.0))
                    .py(px(7.0))
                    .rounded(px(8.0))
                    .bg(if sel { self.theme.primary_container } else { self.theme.surface_lowest })
                    .border_1()
                    .border_color(if sel { self.theme.secondary } else { self.theme.outline_variant })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected_button = i;
                        cx.notify();
                    }))
                    .child(div().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).child(*label))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(self.theme.on_surface_variant)
                            .child(self.settings.button_bindings[i].clone()),
                    ),
            );
        }

        let mut action_pills = div().flex().flex_wrap().gap(px(6.0));
        for (idx, p) in presets.iter().enumerate() {
            let is_cur = self.settings.button_bindings[self.selected_button] == *p;
            let val = (*p).to_string();
            action_pills = action_pills.child(seg_pill(("pr", idx), p, is_cur, &self.theme).on_click(cx.listener(move |this, _, _, cx| {
                this.settings.button_bindings[this.selected_button] = val.clone();
                this.save_settings();
                cx.notify();
            })));
        }

        let cur_macro = self.settings.macros.get(self.selected_macro).cloned();

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(page_heading("Gán nút & Macro Studio", "HID 0x09 (Keymap) • HID 0x08 (Macro)".into(), &self.theme))
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    // Cột trái: Ảnh chuột + 6 nút
                    .child(
                        mica_card(&self.theme)
                            .w(px(270.0))
                            .child(
                                div()
                                    .h(px(110.0))
                                    .w_full()
                                    .rounded(px(8.0))
                                    .bg(self.theme.surface_lowest)
                                    .border_1()
                                    .border_color(self.theme.outline_variant)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(img(self.mouse_img.clone()).h(px(96.0))),
                            )
                            .child(left_btns),
                    )
                    // Cột phải: Gán chức năng + Macro Timeline
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(10.0))
                            .child(
                                mica_card(&self.theme)
                                    .child(div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child(format!("Gán hành động cho: {}", btn_names[self.selected_button])))
                                    .child(action_pills),
                            )
                            .child(
                                mica_card(&self.theme)
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child("Macro Studio (Timeline)"))
                                            .child(div().text_size(px(11.0)).text_color(self.theme.secondary).child(format!("{} macro đã lưu", self.settings.macros.len()))),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(6.0))
                                            .children(self.settings.macros.iter().enumerate().map(|(i, m)| {
                                                seg_pill(("m_tab", i), &m.name, self.selected_macro == i, &self.theme).on_click(cx.listener(move |this, _, _, cx| {
                                                    this.selected_macro = i;
                                                    cx.notify();
                                                }))
                                            })),
                                    )
                                    .when_some(cur_macro, |d, m| {
                                        d.child(
                                            div()
                                                .p(px(10.0))
                                                .rounded(px(8.0))
                                                .bg(self.theme.surface_lowest)
                                                .flex()
                                                .flex_wrap()
                                                .gap(px(6.0))
                                                .children(m.steps.iter().map(|s| {
                                                    div()
                                                        .px(px(8.0))
                                                        .py(px(4.0))
                                                        .rounded(px(6.0))
                                                        .bg(self.theme.surface_container)
                                                        .border_1()
                                                        .border_color(self.theme.outline_variant)
                                                        .text_size(px(11.0))
                                                        .child(format!("{} {} • {}ms", s.key, if s.is_down { "↓" } else { "↑" }, s.delay_ms))
                                                })),
                                        )
                                    }),
                            ),
                    ),
            )
    }

    // ==================== PAGE 4: AUTO SWARM CLICK PRO ====================

    fn render_page_swarm(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let cfg = self.swarm.config.lock().unwrap().clone();
        let active = self.swarm.active.load(Ordering::Relaxed);
        let total = self.swarm.total_clicks.load(Ordering::Relaxed);

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(page_heading("Auto Swarm Click Pro", "Phím nóng: F6 • Dừng khẩn: ESC / F8".into(), &self.theme))
            .child(
                mica_card(&self.theme)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.0))
                                    .child(div().text_size(px(14.5)).font_weight(FontWeight::SEMIBOLD).child("Bật lắng nghe phím nóng F6"))
                                    .child(toggle_switch("sw_arm", cfg.armed, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        let mut c = this.swarm.config.lock().unwrap();
                                        c.armed = !c.armed;
                                        cx.notify();
                                    }))),
                            )
                            .child(
                                div()
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded(px(9999.0))
                                    .bg(if active { self.theme.primary_container } else { self.theme.surface_lowest })
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if active { self.theme.status_success } else { self.theme.on_surface_variant })
                                    .child(if active { "● ĐANG BẮN CLICK" } else { "○ Đang chờ" }),
                            ),
                    )
                    // 4 Pattern Pills
                    .child(
                        div()
                            .p(px(4.0))
                            .rounded(px(8.0))
                            .bg(self.theme.surface_lowest)
                            .border_1()
                            .border_color(self.theme.outline_variant)
                            .flex()
                            .gap(px(4.0))
                            .child(seg_pill("p1", "Đều (Steady)", self.swarm_pattern == SwarmPattern::Steady, &self.theme).flex_1().on_click(cx.listener(|this, _, _, cx| {
                                this.swarm_pattern = SwarmPattern::Steady;
                                this.swarm.config.lock().unwrap().jitter_ms = 0;
                                cx.notify();
                            })))
                            .child(seg_pill("p2", "Tự nhiên (Humanized)", self.swarm_pattern == SwarmPattern::Humanized, &self.theme).flex_1().on_click(cx.listener(|this, _, _, cx| {
                                this.swarm_pattern = SwarmPattern::Humanized;
                                this.swarm.config.lock().unwrap().jitter_ms = 6;
                                cx.notify();
                            })))
                            .child(seg_pill("p3", "Loạt ngắn (Burst)", self.swarm_pattern == SwarmPattern::Burst, &self.theme).flex_1().on_click(cx.listener(|this, _, _, cx| {
                                this.swarm_pattern = SwarmPattern::Burst;
                                cx.notify();
                            })))
                            .child(seg_pill("p4", "Giữ chặt (Hold)", self.swarm_pattern == SwarmPattern::AutoHold, &self.theme).flex_1().on_click(cx.listener(|this, _, _, cx| {
                                this.swarm_pattern = SwarmPattern::AutoHold;
                                cx.notify();
                            }))),
                    )
                    // Thanh kéo CPS & Jitter trực quan
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .p(px(10.0))
                                    .rounded(px(8.0))
                                    .bg(self.theme.surface_lowest)
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().w(px(140.0)).text_size(px(12.5)).child(format!("Tốc độ: {:.0} CPS", cfg.cps)))
                                    .child(visual_bar(cfg.cps / 100.0, 360.0, &self.theme))
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(6.0))
                                            .child(btn_secondary("cm", "-5", &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                                let mut c = this.swarm.config.lock().unwrap();
                                                c.cps = (c.cps - 5.0).max(1.0);
                                                cx.notify();
                                            })))
                                            .child(btn_secondary("cp", "+5", &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                                let mut c = this.swarm.config.lock().unwrap();
                                                c.cps = (c.cps + 5.0).min(100.0);
                                                cx.notify();
                                            }))),
                                    ),
                            )
                            .child(
                                div()
                                    .p(px(10.0))
                                    .rounded(px(8.0))
                                    .bg(self.theme.surface_lowest)
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().w(px(140.0)).text_size(px(12.5)).child(format!("Jitter: ±{} ms", cfg.jitter_ms)))
                                    .child(visual_bar(cfg.jitter_ms as f32 / 30.0, 360.0, &self.theme))
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(6.0))
                                            .child(btn_secondary("jm", "-2", &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                                let mut c = this.swarm.config.lock().unwrap();
                                                c.jitter_ms = c.jitter_ms.saturating_sub(2);
                                                cx.notify();
                                            })))
                                            .child(btn_secondary("jp", "+2", &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                                let mut c = this.swarm.config.lock().unwrap();
                                                c.jitter_ms = (c.jitter_ms + 2).min(30);
                                                cx.notify();
                                            }))),
                                    ),
                            ),
                    )
                    // Chọn nút chuột & Toggle/Hold
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .p(px(3.0))
                                    .rounded(px(8.0))
                                    .bg(self.theme.surface_lowest)
                                    .flex()
                                    .gap(px(4.0))
                                    .child(seg_pill("bl", "Chuột trái", cfg.button == ClickButton::Left, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        this.swarm.config.lock().unwrap().button = ClickButton::Left;
                                        cx.notify();
                                    })))
                                    .child(seg_pill("br", "Chuột phải", cfg.button == ClickButton::Right, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        this.swarm.config.lock().unwrap().button = ClickButton::Right;
                                        cx.notify();
                                    })))
                                    .child(seg_pill("bm", "Chuột giữa", cfg.button == ClickButton::Middle, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        this.swarm.config.lock().unwrap().button = ClickButton::Middle;
                                        cx.notify();
                                    }))),
                            )
                            .child(
                                div()
                                    .p(px(3.0))
                                    .rounded(px(8.0))
                                    .bg(self.theme.surface_lowest)
                                    .flex()
                                    .gap(px(4.0))
                                    .child(seg_pill("mt", "Toggle (Bấm F6)", cfg.mode == TriggerMode::Toggle, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        this.swarm.config.lock().unwrap().mode = TriggerMode::Toggle;
                                        cx.notify();
                                    })))
                                    .child(seg_pill("mh", "Hold (Giữ F6)", cfg.mode == TriggerMode::Hold, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        this.swarm.config.lock().unwrap().mode = TriggerMode::Hold;
                                        cx.notify();
                                    }))),
                            ),
                    ),
            )
            // Safety Guard Card + Đồng hồ tổng click
            .child(
                mica_card(&self.theme).child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .child(div().text_size(px(12.0)).text_color(self.theme.on_surface_variant).child("Tổng click đã bắn (Safety Guard: ESC/F8 dừng tức thì)"))
                                .child(div().text_size(px(24.0)).font_weight(FontWeight::BOLD).text_color(self.theme.secondary).child(format!("{}", total))),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(div().text_size(px(12.0)).text_color(self.theme.on_surface_variant).child(format!("Giới hạn: {}", if self.safety_max_clicks == 0 { "Không giới hạn".into() } else { format!("{} click", self.safety_max_clicks) })))
                                .child(btn_secondary("sw_clr", "Đặt lại", &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                    this.swarm.total_clicks.store(0, Ordering::Relaxed);
                                    cx.notify();
                                }))),
                        ),
                ),
            )
    }

    // ==================== PAGE 5: INFINITY SCROLL PRO ====================

    fn render_page_scroll(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let cfg = self.scroll.config.lock().unwrap().clone();
        let active = self.scroll.active.load(Ordering::Relaxed);

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(page_heading("Infinity Scroll Pro", "Free-Spin 60–120Hz • Phím nóng F7".into(), &self.theme))
            .child(
                mica_card(&self.theme)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.0))
                                    .child(div().text_size(px(14.5)).font_weight(FontWeight::SEMIBOLD).child("Auto-Spin (Cuộn vô cực bằng F7)"))
                                    .child(toggle_switch("sc_arm", cfg.armed, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        let mut c = this.scroll.config.lock().unwrap();
                                        c.armed = !c.armed;
                                        cx.notify();
                                    }))),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if active { self.theme.status_success } else { self.theme.on_surface_variant })
                                    .child(if active { "● ĐANG CUỘN" } else { "○ Đang chờ" }),
                            ),
                    )
                    .child(
                        div()
                            .p(px(10.0))
                            .rounded(px(8.0))
                            .bg(self.theme.surface_lowest)
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().w(px(140.0)).text_size(px(12.5)).child(format!("Tốc độ: {:.0}/100", cfg.speed)))
                            .child(visual_bar(cfg.speed / 100.0, 360.0, &self.theme))
                            .child(
                                div()
                                    .flex()
                                    .gap(px(6.0))
                                    .child(btn_secondary("spm", "-5", &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        let mut c = this.scroll.config.lock().unwrap();
                                        c.speed = (c.speed - 5.0).max(1.0);
                                        cx.notify();
                                    })))
                                    .child(btn_secondary("spp", "+5", &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        let mut c = this.scroll.config.lock().unwrap();
                                        c.speed = (c.speed + 5.0).min(100.0);
                                        cx.notify();
                                    }))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .p(px(3.0))
                                    .rounded(px(8.0))
                                    .bg(self.theme.surface_lowest)
                                    .flex()
                                    .gap(px(4.0))
                                    .child(seg_pill("sd", "Cuộn xuống ↓", cfg.direction == ScrollDirection::Down, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        this.scroll.config.lock().unwrap().direction = ScrollDirection::Down;
                                        cx.notify();
                                    })))
                                    .child(seg_pill("su", "Cuộn lên ↑", cfg.direction == ScrollDirection::Up, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        this.scroll.config.lock().unwrap().direction = ScrollDirection::Up;
                                        cx.notify();
                                    }))),
                            )
                            .child(
                                div()
                                    .p(px(3.0))
                                    .rounded(px(8.0))
                                    .bg(self.theme.surface_lowest)
                                    .flex()
                                    .gap(px(4.0))
                                    .child(seg_pill("st", "Toggle (F7)", !cfg.hold_mode, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        this.scroll.config.lock().unwrap().hold_mode = false;
                                        cx.notify();
                                    })))
                                    .child(seg_pill("sh", "Hold (Giữ F7)", cfg.hold_mode, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        this.scroll.config.lock().unwrap().hold_mode = true;
                                        cx.notify();
                                    }))),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .child(
                        mica_card(&self.theme)
                            .flex_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child("Inertia Momentum (Quán tính)"))
                                    .child(toggle_switch("in_t", self.inertia_enabled, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        this.inertia_enabled = !this.inertia_enabled;
                                        cx.notify();
                                    }))),
                            )
                            .child(div().text_size(px(12.0)).text_color(self.theme.on_surface_variant).child(format!("Độ trơn bánh xe ảo: mức {}/10", self.inertia_friction))),
                    )
                    .child(
                        mica_card(&self.theme)
                            .flex_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child("Cuộn ngang thông minh"))
                                    .child(toggle_switch("hs_t", self.horizontal_scroll_shift, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        this.horizontal_scroll_shift = !this.horizontal_scroll_shift;
                                        cx.notify();
                                    }))),
                            )
                            .child(div().text_size(px(12.0)).text_color(self.theme.on_surface_variant).child("Giữ Shift + Cuộn cho Excel, Figma, Timeline")),
                    ),
            )
    }

    // ==================== PAGE 6: AUTO-PROFILE ====================

    fn render_page_profiles(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(page_heading("Auto-Profile theo ứng dụng", format!("{} profiles", self.settings.profiles.len()), &self.theme))
            .child(
                mica_card(&self.theme)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).child("Tự động chuyển khi đổi cửa sổ"))
                                    .child(toggle_switch("ap_on", self.settings.auto_profile_enabled, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        this.settings.auto_profile_enabled = !this.settings.auto_profile_enabled;
                                        this.save_settings();
                                        cx.notify();
                                    }))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(8.0))
                                    .child(btn_primary("ap_add", "+ Tạo Profile", &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                        let n = this.settings.profiles.len() + 1;
                                        this.settings.profiles.push(MouseProfile {
                                            name: format!("Profile tùy chỉnh {}", n),
                                            target_exes: vec!["game.exe".into()],
                                            dpi_index: this.cfg.active_dpi_index,
                                            polling_rate_idx: this.cfg.polling_rate_idx,
                                            enable_infinity_scroll: false,
                                            enable_swarm_click: false,
                                        });
                                        this.save_settings();
                                        cx.notify();
                                    })))
                                    .child(btn_secondary("ap_save", "Lưu JSON", &self.theme).on_click(cx.listener(|this, _, _, _| {
                                        this.save_settings();
                                    }))),
                            ),
                    )
                    .children(self.settings.profiles.iter().enumerate().map(|(i, p)| {
                        let active = self.settings.active_profile_idx == i;
                        let dpi_v = self.cfg.dpi_levels[p.dpi_index.min(5)];
                        div()
                            .id(("pf", i))
                            .p(px(12.0))
                            .rounded(px(8.0))
                            .bg(if active { self.theme.primary_container } else { self.theme.surface_lowest })
                            .border_1()
                            .border_color(if active { self.theme.secondary } else { self.theme.outline_variant })
                            .flex()
                            .items_center()
                            .justify_between()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.settings.active_profile_idx = i;
                                let pr = this.settings.profiles[i].clone();
                                this.cfg.active_dpi_index = pr.dpi_index.min(5);
                                this.cfg.polling_rate_idx = pr.polling_rate_idx;
                                this.save_settings();
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child(p.name.clone()))
                                    .child(div().text_size(px(11.5)).text_color(self.theme.on_surface_variant).child(format!("Quy tắc: {}", p.target_exes.join(", ")))),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(self.theme.secondary)
                                    .child(format!("{} DPI • Nấc {}", dpi_v, p.dpi_index + 1)),
                            )
                    })),
            )
    }

    // ==================== PAGE 7: MOUSE LAB (KIỂM THỬ) ====================

    fn render_page_lab(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let max_hz = self.tester.hz_history.iter().copied().max().unwrap_or(1000).max(250) as f32;
        let mut hz_bars = div()
            .h(px(82.0))
            .w_full()
            .p(px(6.0))
            .rounded(px(8.0))
            .bg(self.theme.surface_lowest)
            .flex()
            .items_end()
            .gap(px(2.0));
        for &hz in self.tester.hz_history.iter() {
            let h = ((hz as f32 / max_hz).clamp(0.05, 1.0) * 66.0).max(3.0);
            hz_bars = hz_bars.child(div().flex_1().h(px(h)).rounded_t(px(2.0)).bg(self.theme.secondary));
        }

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(page_heading("Mouse Lab (Phòng thí nghiệm)", "Đo Hz • Double-Click <80ms • 6-Button Test".into(), &self.theme))
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(stat_chip("Polling Rate", format!("{} Hz", self.tester.current_hz), Some(self.theme.secondary), &self.theme))
                    .child(stat_chip("Đỉnh (Peak)", format!("{} Hz", self.tester.peak_hz), None, &self.theme))
                    .child(stat_chip("CPS", format!("{:.1}", self.tester.current_cps), None, &self.theme))
                    .child(stat_chip(
                        "Gap gần nhất",
                        self.tester.last_click_gap_ms.map(|g| format!("{} ms", g)).unwrap_or_else(|| "--".into()),
                        None,
                        &self.theme,
                    ))
                    .child(stat_chip(
                        "Lỗi Double-Click",
                        format!("{}", self.tester.double_click_warnings),
                        if self.tester.double_click_warnings > 0 { Some(self.theme.error) } else { Some(self.theme.status_success) },
                        &self.theme,
                    )),
            )
            .child(
                mica_card(&self.theme)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child("Biểu đồ sóng Polling Rate (60 mẫu)"))
                            .child(btn_secondary("lab_rst", "Làm mới", &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                this.tester.reset();
                                this.last_pressed_btn = None;
                                cx.notify();
                            }))),
                    )
                    .child(hz_bars)
                    .child(
                        div()
                            .id("lab_pad")
                            .h(px(160.0))
                            .w_full()
                            .rounded(px(10.0))
                            .bg(self.theme.surface_lowest)
                            .border_1()
                            .border_color(self.theme.secondary)
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .on_mouse_move(cx.listener(|this, _, _, cx| {
                                this.tester.record_move();
                                cx.notify();
                            }))
                            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                                this.tester.record_click();
                                this.last_pressed_btn = Some(0);
                                cx.notify();
                            }))
                            .on_mouse_down(MouseButton::Right, cx.listener(|this, _, _, cx| {
                                this.tester.record_click();
                                this.last_pressed_btn = Some(1);
                                cx.notify();
                            }))
                            .on_mouse_down(MouseButton::Middle, cx.listener(|this, _, _, cx| {
                                this.tester.record_click();
                                this.last_pressed_btn = Some(2);
                                cx.notify();
                            }))
                            .child(div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).child("Rê chuột vòng tròn để đo Hz • Bấm nút Trái / Phải / Giữa để test Switch"))
                            .child(
                                div()
                                    .flex()
                                    .gap(px(8.0))
                                    .mt(px(4.0))
                                    .child(seg_pill("tb0", "LMB", self.last_pressed_btn == Some(0), &self.theme))
                                    .child(seg_pill("tb1", "RMB", self.last_pressed_btn == Some(1), &self.theme))
                                    .child(seg_pill("tb2", "MMB", self.last_pressed_btn == Some(2), &self.theme)),
                            ),
                    ),
            )
    }

    // ==================== PAGE 8: CÀI ĐẶT & RUSTYFILES ====================

    fn render_page_settings(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(page_heading("Cài đặt & Tích hợp RustyFiles", self.theme.sync_label.clone(), &self.theme))
            .child(
                mica_card(&self.theme)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child("Đồng bộ giao diện %APPDATA%\\rustyfiles\\settings.toml"))
                                    .child(div().text_size(px(11.5)).text_color(self.theme.on_surface_variant).child("Tự động nhận Dark/Light, Mica và Accent Color từ RustyFiles")),
                            )
                            .child(toggle_switch("s_sync", self.settings.sync_rustyfiles_theme, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                this.settings.sync_rustyfiles_theme = !this.settings.sync_rustyfiles_theme;
                                this.refresh_theme();
                                this.save_settings();
                                cx.notify();
                            }))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_size(px(13.0)).child(format!("Độ trong mờ kính (Glass Opacity): {}%", self.glass_opacity_pct)))
                            .child(visual_bar(self.glass_opacity_pct as f32 / 100.0, 260.0, &self.theme)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child("Bấm X thoát sạch 100% RAM (Không chạy ngầm)"))
                                    .child(div().text_size(px(11.5)).text_color(self.theme.on_surface_variant).child("Gỡ sạch mọi Win32 Hook và giải phóng toàn bộ bộ nhớ ngay khi đóng")),
                            )
                            .child(toggle_switch("s_ram", self.settings.exit_clears_ram, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                this.settings.exit_clears_ram = !this.settings.exit_clears_ram;
                                this.save_settings();
                                cx.notify();
                            }))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child("Cảnh báo Pin yếu (< 15%) & OSD đổi DPI"))
                            .child(toggle_switch("s_osd", self.settings.osd_low_battery_warn, &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                this.settings.osd_low_battery_warn = !this.settings.osd_low_battery_warn;
                                this.save_settings();
                                cx.notify();
                            }))),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .pt(px(8.0))
                            .border_t_1()
                            .border_color(self.theme.outline_variant)
                            .child(btn_primary("s_rel", "Đồng bộ lại Theme ngay", &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                this.refresh_theme();
                                cx.notify();
                            })))
                            .child(btn_secondary("s_rst", "Khôi phục mặc định", &self.theme).on_click(cx.listener(|this, _, _, cx| {
                                this.settings = AppSettings::default();
                                this.cfg = M6xConfig::default();
                                this.save_settings();
                                this.refresh_theme();
                                cx.notify();
                            }))),
                    ),
            )
    }
}

impl Render for HyperMouseView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.page {
            Page::Overview => self.render_page_overview(cx).into_any_element(),
            Page::DpiSensor => self.render_page_dpi(cx).into_any_element(),
            Page::ButtonsMacro => self.render_page_buttons(cx).into_any_element(),
            Page::SwarmClick => self.render_page_swarm(cx).into_any_element(),
            Page::InfinityScroll => self.render_page_scroll(cx).into_any_element(),
            Page::AutoProfiles => self.render_page_profiles(cx).into_any_element(),
            Page::MouseLab => self.render_page_lab(cx).into_any_element(),
            Page::Settings => self.render_page_settings(cx).into_any_element(),
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(self.theme.surface)
            .text_color(self.theme.on_surface)
            .font_family(SharedString::from("Segoe UI"))
            .child(self.render_titlebar(cx))
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .flex_row()
                    .child(self.render_sidebar(cx))
                    .child(
                        div()
                            .id("main_scroll_area")
                            .flex_1()
                            .h_full()
                            .overflow_y_scroll()
                            .p(px(16.0))
                            .child(content),
                    ),
            )
    }
}
