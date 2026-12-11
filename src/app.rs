//! Giao diện HyperMouse v1.0 — Rust + GPUI 0.3.0
//! Dựng chuẩn 1:1 theo Design System "HyperMouse — Mica Precision" (8 Pages + Global Shell)

use crate::hid_m6x::{M6xConfig, M6xDriver};
use crate::infinity_scroll::{InfinityScrollEngine, ScrollDirection};
use crate::profiles::{AppSettings, MouseProfile};
use crate::swarm_click::{ClickButton, SwarmClickEngine, TriggerMode};
use crate::tester::MouseTester;
use crate::theme::{MicaTheme, DPI_COLORS};
use gpui::prelude::*;
use gpui::{
    div, px, rgb, Context, Div, FontWeight, Hsla, IntoElement, MouseButton, Render,
    SharedString, Window,
};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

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
    inertia_enabled: bool,
    inertia_friction: u8,
    horizontal_scroll_shift: bool,
    last_battery_poll: Instant,
    status_toast: Option<String>,
}

impl HyperMouseView {
    pub fn new(cli_theme: Option<String>, cx: &mut Context<Self>) -> Self {
        let settings = AppSettings::load();
        let theme = MicaTheme::load(cli_theme.as_deref(), settings.sync_rustyfiles_theme);

        // Vòng lặp cập nhật định kỳ nhẹ (đọc trạng thái live & đồng bộ theme RustyFiles)
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(250))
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
            page: Page::Overview,
            driver: M6xDriver::new(),
            cfg: M6xConfig::default(),
            settings,
            swarm: SwarmClickEngine::start(),
            scroll: InfinityScrollEngine::start(),
            tester: MouseTester::default(),
            show_raw_hex: false,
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
            inertia_enabled: true,
            inertia_friction: 4,
            horizontal_scroll_shift: true,
            last_battery_poll: Instant::now(),
            status_toast: None,
        }
    }

    fn refresh_theme(&mut self) {
        self.theme = MicaTheme::load(
            self.cli_theme.as_deref(),
            self.settings.sync_rustyfiles_theme,
        );
    }

    fn save_settings(&mut self) {
        if let Err(e) = self.settings.save() {
            self.status_toast = Some(format!("Lỗi lưu cấu hình: {}", e));
        }
    }

    // ==================== HELPER UI COMPONENTS ====================

    fn card(&self) -> Div {
        div()
            .flex()
            .flex_col()
            .p(px(16.0))
            .gap(px(12.0))
            .rounded(px(10.0))
            .bg(self.theme.surface_container)
            .border_1()
            .border_color(self.theme.outline_variant)
    }

    fn stat_chip(&self, label: &str, value: String, accent: Option<Hsla>) -> impl IntoElement {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .p(px(12.0))
            .rounded(px(8.0))
            .bg(self.theme.surface_low)
            .border_1()
            .border_color(self.theme.outline_variant)
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(self.theme.on_surface_variant)
                    .child(label.to_string()),
            )
            .child(
                div()
                    .text_size(px(16.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(accent.unwrap_or(self.theme.on_surface))
                    .child(value),
            )
    }

    fn toggle_pill(&self, id: &'static str, on: bool) -> gpui::Stateful<Div> {
        let track_bg = if on {
            self.theme.primary
        } else {
            self.theme.surface_highest
        };
        div()
            .id(id)
            .w(px(40.0))
            .h(px(22.0))
            .px(px(3.0))
            .rounded(px(9999.0))
            .bg(track_bg)
            .flex()
            .items_center()
            .cursor_pointer()
            .when(on, |d| d.justify_end())
            .when(!on, |d| d.justify_start())
            .child(
                div()
                    .w(px(16.0))
                    .h(px(16.0))
                    .rounded(px(9999.0))
                    .bg(rgb(0xFFFFFF)),
            )
    }

    fn btn_primary(&self, id: &'static str, label: &str) -> gpui::Stateful<Div> {
        div()
            .id(id)
            .px(px(14.0))
            .py(px(7.0))
            .rounded(px(8.0))
            .bg(self.theme.primary)
            .text_color(self.theme.on_primary)
            .text_size(px(12.5))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(|s| s.opacity(0.9))
            .child(label.to_string())
    }

    fn btn_secondary(&self, id: &'static str, label: &str) -> gpui::Stateful<Div> {
        div()
            .id(id)
            .px(px(12.0))
            .py(px(7.0))
            .rounded(px(8.0))
            .bg(self.theme.surface_high)
            .border_1()
            .border_color(self.theme.outline_variant)
            .text_color(self.theme.on_surface)
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .hover(|s| s.bg(self.theme.surface_highest))
            .child(label.to_string())
    }

    fn seg_btn(&self, id: impl Into<gpui::ElementId>, label: &str, selected: bool) -> gpui::Stateful<Div> {
        div()
            .id(id)
            .px(px(12.0))
            .py(px(6.0))
            .rounded(px(6.0))
            .text_size(px(12.0))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .when(selected, |d| {
                d.bg(self.theme.primary).text_color(self.theme.on_primary)
            })
            .when(!selected, |d| {
                d.text_color(self.theme.on_surface_variant)
                    .hover(|s| s.bg(self.theme.surface_high).text_color(self.theme.on_surface))
            })
            .child(label.to_string())
    }

    fn page_header(&self, title: &str, subtitle: &str) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(3.0))
            .mb(px(4.0))
            .child(
                div()
                    .text_size(px(22.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(self.theme.on_surface)
                    .child(title.to_string()),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(self.theme.on_surface_variant)
                    .child(subtitle.to_string()),
            )
    }

    // ==================== GLOBAL SHELL ====================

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
            .h(px(42.0))
            .w_full()
            .px(px(14.0))
            .flex()
            .items_center()
            .justify_between()
            .bg(self.theme.surface_low)
            .border_b_1()
            .border_color(self.theme.outline_variant)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .w(px(22.0))
                            .h(px(22.0))
                            .rounded(px(6.0))
                            .bg(self.theme.primary_container)
                            .border_1()
                            .border_color(self.theme.primary)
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
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(self.theme.on_surface)
                            .child("HyperMouse"),
                    )
                    .child(
                        div()
                            .px(px(8.0))
                            .py(px(2.0))
                            .rounded(px(9999.0))
                            .bg(self.theme.primary_container)
                            .text_size(px(10.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(self.theme.on_primary_container)
                            .child("v1.0 • RustyFiles Add-on"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    // Chuyển nhanh Profile
                    .child(
                        div()
                            .id("quick_profile_cycle")
                            .px(px(10.0))
                            .py(px(4.0))
                            .rounded(px(6.0))
                            .bg(self.theme.surface_container)
                            .border_1()
                            .border_color(self.theme.outline_variant)
                            .text_size(px(11.5))
                            .text_color(self.theme.on_surface)
                            .cursor_pointer()
                            .hover(|s| s.bg(self.theme.surface_high))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.settings.profiles.is_empty() {
                                    this.settings.active_profile_idx =
                                        (this.settings.active_profile_idx + 1)
                                            % this.settings.profiles.len();
                                    let p = this.settings.profiles[this.settings.active_profile_idx].clone();
                                    this.cfg.active_dpi_index = p.dpi_index.min(5);
                                    this.cfg.polling_rate_idx = p.polling_rate_idx;
                                    this.save_settings();
                                    cx.notify();
                                }
                            }))
                            .child(format!("Profile: {} ▾", profile_name)),
                    )
                    // Badge Pin mini
                    .child(
                        div()
                            .px(px(9.0))
                            .py(px(4.0))
                            .rounded(px(6.0))
                            .bg(self.theme.surface_container)
                            .border_1()
                            .border_color(self.theme.outline_variant)
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(self.theme.secondary)
                            .child(format!("Pin {}", bat_text)),
                    )
                    // 3 nút cửa sổ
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
            .py(px(7.0))
            .rounded(px(8.0))
            .flex()
            .items_center()
            .justify_between()
            .cursor_pointer()
            .when(selected, |d| {
                d.bg(self.theme.primary_container)
                    .border_l_2()
                    .border_color(self.theme.primary)
            })
            .when(!selected, |d| d.hover(|s| s.bg(self.theme.surface_container)))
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
                        self.theme.on_surface
                    })
                    .child(label.to_string()),
            )
            .when_some(badge, |d, b| {
                d.child(
                    div()
                        .px(px(6.0))
                        .py(px(1.0))
                        .rounded(px(4.0))
                        .bg(self.theme.surface_high)
                        .text_size(px(10.0))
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
            .unwrap_or("Lenovo Legion M6X");
        let dpi_cur = self.cfg.dpi_levels[self.cfg.active_dpi_index];
        let hz_cur = match self.cfg.polling_rate_idx {
            1 => 125,
            2 => 250,
            3 => 500,
            _ => 1000,
        };
        let bat = self.driver.status.battery_percent;

        div()
            .w(px(244.0))
            .h_full()
            .p(px(12.0))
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
                    .gap(px(10.0))
                    // Mini Device Card
                    .child(
                        div()
                            .p(px(12.0))
                            .rounded(px(10.0))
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
                                                    .w(px(8.0))
                                                    .h(px(8.0))
                                                    .rounded(px(9999.0))
                                                    .bg(if connected {
                                                        self.theme.status_success
                                                    } else {
                                                        self.theme.status_warning
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(self.theme.on_surface)
                                                    .child(if connected {
                                                        "Đã kết nối"
                                                    } else {
                                                        "Chưa thấy M6X"
                                                    }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(self.theme.primary)
                                            .child(
                                                bat.map(|b| format!("{}%", b))
                                                    .unwrap_or_else(|| "--%".into()),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(self.theme.on_surface_variant)
                                    .child(model_name),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(self.theme.outline)
                                    .child(format!("{} DPI • {} Hz", dpi_cur, hz_cur)),
                            ),
                    )
                    // Nhóm 1: THIẾT BỊ
                    .child(
                        div()
                            .mt(px(4.0))
                            .px(px(6.0))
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
                            .child(self.nav_btn("nav_1", Page::Overview, "Tổng quan & Telemetry", None, cx))
                            .child(self.nav_btn("nav_2", Page::DpiSensor, "DPI & Cảm biến", None, cx))
                            .child(self.nav_btn("nav_3", Page::ButtonsMacro, "Gán nút & Macro", None, cx)),
                    )
                    // Nhóm 2: TĂNG TỐC
                    .child(
                        div()
                            .mt(px(4.0))
                            .px(px(6.0))
                            .text_size(px(10.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(self.theme.outline)
                            .child("TĂNG TỐC & TỰ ĐỘNG"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(self.nav_btn("nav_4", Page::SwarmClick, "Auto Swarm Click", Some("F6"), cx))
                            .child(self.nav_btn("nav_5", Page::InfinityScroll, "Infinity Scroll", Some("F7"), cx))
                            .child(self.nav_btn("nav_6", Page::AutoProfiles, "Auto-Profile", None, cx)),
                    )
                    // Nhóm 3: CÔNG CỤ
                    .child(
                        div()
                            .mt(px(4.0))
                            .px(px(6.0))
                            .text_size(px(10.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(self.theme.outline)
                            .child("CÔNG CỤ & HỆ THỐNG"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(self.nav_btn("nav_7", Page::MouseLab, "Mouse Lab (Đo Hz)", None, cx))
                            .child(self.nav_btn("nav_8", Page::Settings, "Cài đặt & RustyFiles", None, cx)),
                    ),
            )
            // Footer Sidebar
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .px(px(10.0))
                            .py(px(7.0))
                            .rounded(px(8.0))
                            .bg(self.theme.error_container)
                            .border_1()
                            .border_color(self.theme.error)
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(self.theme.on_error_container)
                            .child("ESC / F8 • Dừng khẩn cấp"),
                    )
                    .child(
                        div()
                            .px(px(4.0))
                            .text_size(px(10.5))
                            .text_color(self.theme.outline)
                            .child(self.theme.sync_label.clone()),
                    ),
            )
    }

    // ==================== 8 PAGES ====================

    fn render_page_overview(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let model = self
            .driver
            .status
            .model
            .map(|m| m.display_name())
            .unwrap_or("Chưa phát hiện chuột Lenovo Legion M6X");
        let bat = self.driver.status.battery_percent;
        let bat_pct_str = bat.map(|b| format!("{}%", b)).unwrap_or_else(|| "--%".into());
        let est_hours = bat
            .map(|b| format!("~{} giờ còn lại ở 1000 Hz", (b as u32 * 45) / 100))
            .unwrap_or_else(|| "Di chuyển chuột rồi bấm Đọc Pin ngay".into());

        let swarm_armed = self.swarm.config.lock().unwrap().armed;
        let swarm_active = self.swarm.active.load(Ordering::Relaxed);
        let swarm_cps = self.swarm.config.lock().unwrap().cps;
        let swarm_total = self.swarm.total_clicks.load(Ordering::Relaxed);

        let scroll_armed = self.scroll.config.lock().unwrap().armed;
        let scroll_active = self.scroll.active.load(Ordering::Relaxed);
        let scroll_speed = self.scroll.config.lock().unwrap().speed;

        let dpi_cur = self.cfg.dpi_levels[self.cfg.active_dpi_index];
        let hz_cur = match self.cfg.polling_rate_idx {
            1 => 125,
            2 => 250,
            3 => 500,
            _ => 1000,
        };

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(self.page_header(
                "Tổng quan & Telemetry",
                "Trạng thái kết nối HID thời gian thực, ước tính pin và bảng bật nhanh các động cơ chuột",
            ))
            // Hero Device Card
            .child(
                self.card()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(16.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(16.0))
                                    // Vòng tròn Pin
                                    .child(
                                        div()
                                            .w(px(86.0))
                                            .h(px(86.0))
                                            .rounded(px(9999.0))
                                            .bg(self.theme.surface_low)
                                            .border_4()
                                            .border_color(self.theme.primary)
                                            .flex()
                                            .flex_col()
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                div()
                                                    .text_size(px(20.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(self.theme.on_surface)
                                                    .child(bat_pct_str),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(10.0))
                                                    .text_color(self.theme.primary)
                                                    .child(if self.driver.status.is_charging {
                                                        "Đang sạc"
                                                    } else {
                                                        "Pin M6X"
                                                    }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.0))
                                            .child(
                                                div()
                                                    .text_size(px(17.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(self.theme.on_surface)
                                                    .child(model),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.5))
                                                    .text_color(self.theme.on_surface_variant)
                                                    .child(est_hours),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(self.theme.outline)
                                                    .child(self.driver.status.last_message.clone()),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(8.0))
                                    .child(self.btn_primary("ov_read_bat", "Đọc Pin ngay").on_click(
                                        cx.listener(|this, _, _, cx| {
                                            let _ = this.driver.poll_device_info();
                                            cx.notify();
                                        }),
                                    ))
                                    .child(self.btn_secondary("ov_rescan", "Quét lại HID").on_click(
                                        cx.listener(|this, _, _, cx| {
                                            this.driver.reconnect();
                                            cx.notify();
                                        }),
                                    ))
                                    .child(
                                        self.btn_secondary(
                                            "ov_raw",
                                            if self.show_raw_hex { "Ẩn Raw" } else { "Raw HID" },
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.show_raw_hex = !this.show_raw_hex;
                                            cx.notify();
                                        })),
                                    ),
                            ),
                    )
                    .when(
                        self.show_raw_hex && !self.driver.status.raw_info_hex.is_empty(),
                        |d| {
                            d.child(
                                div()
                                    .p(px(10.0))
                                    .rounded(px(6.0))
                                    .bg(self.theme.surface_lowest)
                                    .text_size(px(11.0))
                                    .text_color(self.theme.secondary)
                                    .child(format!("HID 0x10: {}", self.driver.status.raw_info_hex)),
                            )
                        },
                    ),
            )
            // Quick Toggle Grid 2x2
            .child(
                div()
                    .flex()
                    .gap(px(12.0))
                    .child(
                        self.card()
                            .flex_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(self.theme.on_surface)
                                            .child("Auto Swarm Click (F6)"),
                                    )
                                    .child(self.toggle_pill("ov_t_swarm", swarm_armed).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            let mut c = this.swarm.config.lock().unwrap();
                                            c.armed = !c.armed;
                                            cx.notify();
                                        }),
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(if swarm_active {
                                        self.theme.status_success
                                    } else {
                                        self.theme.on_surface_variant
                                    })
                                    .child(format!(
                                        "{} • {:.0} CPS • Đã bắn: {}",
                                        if swarm_active {
                                            "● Đang bắn"
                                        } else if swarm_armed {
                                            "● Sẵn sàng"
                                        } else {
                                            "○ Đang tắt"
                                        },
                                        swarm_cps,
                                        swarm_total
                                    )),
                            ),
                    )
                    .child(
                        self.card()
                            .flex_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(self.theme.on_surface)
                                            .child("Infinity Scroll (F7)"),
                                    )
                                    .child(self.toggle_pill("ov_t_scroll", scroll_armed).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            let mut c = this.scroll.config.lock().unwrap();
                                            c.armed = !c.armed;
                                            cx.notify();
                                        }),
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(if scroll_active {
                                        self.theme.status_success
                                    } else {
                                        self.theme.on_surface_variant
                                    })
                                    .child(format!(
                                        "{} • Tốc độ {:.0} • Free-Spin 120Hz",
                                        if scroll_active {
                                            "● Đang cuộn"
                                        } else if scroll_armed {
                                            "● Sẵn sàng"
                                        } else {
                                            "○ Đang tắt"
                                        },
                                        scroll_speed
                                    )),
                            ),
                    ),
            )
            // Hàng 4 Stat Chips
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .child(self.stat_chip("DPI đang chọn", format!("{} DPI", dpi_cur), Some(self.theme.primary)))
                    .child(self.stat_chip("Polling Rate", format!("{} Hz", hz_cur), None))
                    .child(self.stat_chip("Debounce", format!("{} ms", self.cfg.debounce_ms), None))
                    .child(self.stat_chip("LOD", if self.cfg.lod_high { "2 mm".into() } else { "1 mm".into() }, None)),
            )
    }

    fn render_page_dpi(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let max_dpi = self.driver.status.model.map(|m| m.max_dpi()).unwrap_or(8000);
        let mut dpi_rows = div().flex().flex_col().gap(px(6.0));
        for i in 0..6 {
            let active = self.cfg.active_dpi_index == i;
            let dpi_val = self.cfg.dpi_levels[i];
            let dot_color = rgb(DPI_COLORS[i]);

            dpi_rows = dpi_rows.child(
                div()
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(8.0))
                    .bg(if active {
                        self.theme.primary_container
                    } else {
                        self.theme.surface_low
                    })
                    .border_1()
                    .border_color(if active {
                        self.theme.primary
                    } else {
                        self.theme.outline_variant
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .id(("dpi_sel", i))
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.cfg.active_dpi_index = i;
                                cx.notify();
                            }))
                            .child(div().w(px(10.0)).h(px(10.0)).rounded(px(9999.0)).bg(dot_color))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(self.theme.on_surface)
                                    .child(format!("Nấc {}", i + 1)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id(("dpi_dec", i))
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(6.0))
                                    .bg(self.theme.surface_high)
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.cfg.dpi_levels[i] =
                                            this.cfg.dpi_levels[i].saturating_sub(200).max(100);
                                        cx.notify();
                                    }))
                                    .child("-200"),
                            )
                            .child(
                                div()
                                    .w(px(86.0))
                                    .flex()
                                    .justify_center()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(self.theme.primary)
                                    .child(format!("{} DPI", dpi_val)),
                            )
                            .child(
                                div()
                                    .id(("dpi_inc", i))
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(6.0))
                                    .bg(self.theme.surface_high)
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.cfg.dpi_levels[i] =
                                            (this.cfg.dpi_levels[i] + 200).min(max_dpi);
                                        cx.notify();
                                    }))
                                    .child("+200"),
                            ),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(self.page_header(
                "DPI, Cảm biến & Năng lượng",
                "Ghi trực tiếp xuống bộ nhớ trong chuột Legion M6X qua kênh USB HID MI_02",
            ))
            .child(
                self.card()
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
                                    .child(
                                        div()
                                            .text_size(px(14.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("6 nấc DPI phần cứng (HID 0x04)"),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(self.theme.on_surface_variant)
                                                    .child("Tách X/Y"),
                                            )
                                            .child(
                                                self.toggle_pill("dpi_split_xy", self.split_xy_dpi)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.split_xy_dpi = !this.split_xy_dpi;
                                                        cx.notify();
                                                    })),
                                            ),
                                    ),
                            )
                            .child(self.btn_primary("dpi_apply", "Ghi DPI xuống chuột").on_click(
                                cx.listener(|this, _, _, cx| {
                                    let _ = this
                                        .driver
                                        .apply_dpi(&this.cfg.dpi_levels, this.cfg.active_dpi_index);
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(dpi_rows),
            )
            .child(
                self.card()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(14.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Cảm biến, Polling Rate & Sleep"),
                            )
                            .child(
                                self.btn_primary("sensor_apply", "Lưu cảm biến & Sleep").on_click(
                                    cx.listener(|this, _, _, cx| {
                                        let _ = this.driver.apply_sensor_params(
                                            this.cfg.lod_high,
                                            this.cfg.debounce_ms,
                                        );
                                        let _ = this.driver.apply_sleep_time(this.cfg.sleep_minutes);
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
                    // Polling Rate pills
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(self.theme.on_surface_variant)
                                    .child("Polling Rate (HID 0x02):"),
                            )
                            .child(
                                div()
                                    .p(px(3.0))
                                    .rounded(px(8.0))
                                    .bg(self.theme.surface_low)
                                    .flex()
                                    .gap(px(4.0))
                                    .child(self.seg_btn("hz_1", "125 Hz", self.cfg.polling_rate_idx == 1).on_click(cx.listener(|this, _, _, cx| {
                                        this.cfg.polling_rate_idx = 1;
                                        let _ = this.driver.apply_polling_rate(1);
                                        cx.notify();
                                    })))
                                    .child(self.seg_btn("hz_2", "250 Hz", self.cfg.polling_rate_idx == 2).on_click(cx.listener(|this, _, _, cx| {
                                        this.cfg.polling_rate_idx = 2;
                                        let _ = this.driver.apply_polling_rate(2);
                                        cx.notify();
                                    })))
                                    .child(self.seg_btn("hz_3", "500 Hz", self.cfg.polling_rate_idx == 3).on_click(cx.listener(|this, _, _, cx| {
                                        this.cfg.polling_rate_idx = 3;
                                        let _ = this.driver.apply_polling_rate(3);
                                        cx.notify();
                                    })))
                                    .child(self.seg_btn("hz_4", "1000 Hz", self.cfg.polling_rate_idx == 4).on_click(cx.listener(|this, _, _, cx| {
                                        this.cfg.polling_rate_idx = 4;
                                        let _ = this.driver.apply_polling_rate(4);
                                        cx.notify();
                                    }))),
                            ),
                    )
                    // Các công tắc cảm biến nâng cao
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(18.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(div().text_size(px(12.5)).child("LOD cao (2mm)"))
                                    .child(self.toggle_pill("t_lod", self.cfg.lod_high).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            this.cfg.lod_high = !this.cfg.lod_high;
                                            cx.notify();
                                        }),
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(div().text_size(px(12.5)).child("Angle Snapping"))
                                    .child(
                                        self.toggle_pill("t_angle", self.angle_snapping).on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.angle_snapping = !this.angle_snapping;
                                                cx.notify();
                                            }),
                                        ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(div().text_size(px(12.5)).child("Ripple Control"))
                                    .child(
                                        self.toggle_pill("t_ripple", self.ripple_control).on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.ripple_control = !this.ripple_control;
                                                cx.notify();
                                            }),
                                        ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(div().text_size(px(12.5)).child("Move Wakeup"))
                                    .child(
                                        self.toggle_pill("t_wake", self.move_wakeup).on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.move_wakeup = !this.move_wakeup;
                                                cx.notify();
                                            }),
                                        ),
                                    ),
                            ),
                    ),
            )
    }

    fn render_page_buttons(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let btn_names = [
            "1. Chuột trái (LMB)",
            "2. Chuột phải (RMB)",
            "3. Con lăn (MMB)",
            "4. Hông trước (X2)",
            "5. Hông sau (X1)",
            "6. Nút chuyển DPI",
        ];
        let presets = [
            "Chuột trái (Mặc định)",
            "Chuột phải (Mặc định)",
            "Chuyển nấc DPI",
            "Sniper DPI (Giữ giảm DPI)",
            "Kích hoạt Auto Swarm Click",
            "Kích hoạt Infinity Scroll",
            "Phím tắt: Copy (Ctrl+C)",
            "Phím tắt: Paste (Ctrl+V)",
            "Mở RustyFiles",
            "Vô hiệu hóa nút",
        ];

        let mut btn_list = div().flex().flex_col().gap(px(6.0));
        for (i, label) in btn_names.iter().enumerate() {
            let sel = self.selected_button == i;
            btn_list = btn_list.child(
                div()
                    .id(("mbtn", i))
                    .p(px(10.0))
                    .rounded(px(8.0))
                    .bg(if sel {
                        self.theme.primary_container
                    } else {
                        self.theme.surface_low
                    })
                    .border_1()
                    .border_color(if sel {
                        self.theme.primary
                    } else {
                        self.theme.outline_variant
                    })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected_button = i;
                        cx.notify();
                    }))
                    .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child(*label))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(self.theme.on_surface_variant)
                            .child(self.settings.button_bindings[i].clone()),
                    ),
            );
        }

        let mut action_grid = div().flex().flex_wrap().gap(px(6.0));
        for (idx, preset) in presets.iter().enumerate() {
            let is_cur = self.settings.button_bindings[self.selected_button] == *preset;
            let val = (*preset).to_string();
            action_grid = action_grid.child(self.seg_btn(("preset", idx), preset, is_cur).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.settings.button_bindings[this.selected_button] = val.clone();
                    this.save_settings();
                    cx.notify();
                }),
            ));
        }

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(self.page_header(
                "Gán nút & Macro Studio",
                "Tùy biến 6 nút phần cứng (HID 0x09) và quản lý chuỗi lệnh Macro (HID 0x08)",
            ))
            .child(
                div()
                    .flex()
                    .gap(px(12.0))
                    .child(self.card().w(px(290.0)).child(btn_list))
                    .child(
                        self.card()
                            .flex_1()
                            .child(
                                div()
                                    .text_size(px(14.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(format!(
                                        "Gán chức năng cho: {}",
                                        btn_names[self.selected_button]
                                    )),
                            )
                            .child(action_grid)
                            .child(
                                div()
                                    .mt(px(10.0))
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Macro đã lưu"),
                            )
                            .children(self.settings.macros.iter().enumerate().map(|(i, m)| {
                                div()
                                    .id(("mac", i))
                                    .p(px(10.0))
                                    .rounded(px(8.0))
                                    .bg(self.theme.surface_low)
                                    .border_1()
                                    .border_color(if self.selected_macro == i {
                                        self.theme.primary
                                    } else {
                                        self.theme.outline_variant
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(format!("{} ({} bước)", m.name, m.steps.len())),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(self.theme.primary)
                                            .child(m.loop_mode.clone()),
                                    )
                            })),
                    ),
            )
    }

    fn render_page_swarm(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let cfg = self.swarm.config.lock().unwrap().clone();
        let active = self.swarm.active.load(Ordering::Relaxed);
        let total = self.swarm.total_clicks.load(Ordering::Relaxed);

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(self.page_header(
                "Auto Swarm Click Pro",
                "Động cơ bắn click tốc độ cao độ trễ thấp • Phím nóng F6 • Dừng khẩn cấp ESC / F8",
            ))
            .child(
                self.card()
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
                                    .child(
                                        div()
                                            .text_size(px(15.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("Bật lắng nghe phím nóng F6"),
                                    )
                                    .child(self.toggle_pill("sw_arm", cfg.armed).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            let mut c = this.swarm.config.lock().unwrap();
                                            c.armed = !c.armed;
                                            cx.notify();
                                        }),
                                    )),
                            )
                            .child(
                                div()
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded(px(9999.0))
                                    .bg(if active {
                                        self.theme.primary_container
                                    } else {
                                        self.theme.surface_low
                                    })
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if active {
                                        self.theme.status_success
                                    } else {
                                        self.theme.on_surface_variant
                                    })
                                    .child(if active {
                                        "● ĐANG BẮN CLICK"
                                    } else {
                                        "○ Đang chờ"
                                    }),
                            ),
                    )
                    // 4 chế độ bắn
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_size(px(13.0)).text_color(self.theme.on_surface_variant).child("Chế độ bắn (Pattern):"))
                            .child(
                                div()
                                    .p(px(3.0))
                                    .rounded(px(8.0))
                                    .bg(self.theme.surface_low)
                                    .flex()
                                    .gap(px(4.0))
                                    .child(self.seg_btn("pat_1", "Đều (Steady)", self.swarm_pattern == SwarmPattern::Steady).on_click(cx.listener(|this, _, _, cx| {
                                        this.swarm_pattern = SwarmPattern::Steady;
                                        this.swarm.config.lock().unwrap().jitter_ms = 0;
                                        cx.notify();
                                    })))
                                    .child(self.seg_btn("pat_2", "Tự nhiên (Humanized)", self.swarm_pattern == SwarmPattern::Humanized).on_click(cx.listener(|this, _, _, cx| {
                                        this.swarm_pattern = SwarmPattern::Humanized;
                                        this.swarm.config.lock().unwrap().jitter_ms = 6;
                                        cx.notify();
                                    })))
                                    .child(self.seg_btn("pat_3", "Loạt ngắn (Burst)", self.swarm_pattern == SwarmPattern::Burst).on_click(cx.listener(|this, _, _, cx| {
                                        this.swarm_pattern = SwarmPattern::Burst;
                                        cx.notify();
                                    })))
                                    .child(self.seg_btn("pat_4", "Giữ chặt (Hold)", self.swarm_pattern == SwarmPattern::AutoHold).on_click(cx.listener(|this, _, _, cx| {
                                        this.swarm_pattern = SwarmPattern::AutoHold;
                                        cx.notify();
                                    }))),
                            ),
                    )
                    // Tốc độ CPS & Jitter
                    .child(
                        div()
                            .flex()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex_1()
                                    .p(px(12.0))
                                    .rounded(px(8.0))
                                    .bg(self.theme.surface_low)
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_size(px(13.0)).child(format!("Tốc độ: {:.0} CPS", cfg.cps)))
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(6.0))
                                            .child(self.btn_secondary("cps_m", "-5").on_click(cx.listener(|this, _, _, cx| {
                                                let mut c = this.swarm.config.lock().unwrap();
                                                c.cps = (c.cps - 5.0).max(1.0);
                                                cx.notify();
                                            })))
                                            .child(self.btn_secondary("cps_p", "+5").on_click(cx.listener(|this, _, _, cx| {
                                                let mut c = this.swarm.config.lock().unwrap();
                                                c.cps = (c.cps + 5.0).min(120.0);
                                                cx.notify();
                                            }))),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .p(px(12.0))
                                    .rounded(px(8.0))
                                    .bg(self.theme.surface_low)
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_size(px(13.0)).child(format!("Jitter: ±{} ms", cfg.jitter_ms)))
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(6.0))
                                            .child(self.btn_secondary("jit_m", "-2").on_click(cx.listener(|this, _, _, cx| {
                                                let mut c = this.swarm.config.lock().unwrap();
                                                c.jitter_ms = c.jitter_ms.saturating_sub(2);
                                                cx.notify();
                                            })))
                                            .child(self.btn_secondary("jit_p", "+2").on_click(cx.listener(|this, _, _, cx| {
                                                let mut c = this.swarm.config.lock().unwrap();
                                                c.jitter_ms = (c.jitter_ms + 2).min(30);
                                                cx.notify();
                                            }))),
                                    ),
                            ),
                    )
                    // Nút chuột & kiểu kích hoạt
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .p(px(3.0))
                                    .rounded(px(8.0))
                                    .bg(self.theme.surface_low)
                                    .flex()
                                    .gap(px(4.0))
                                    .child(self.seg_btn("btn_l", "Chuột trái", cfg.button == ClickButton::Left).on_click(cx.listener(|this, _, _, cx| {
                                        this.swarm.config.lock().unwrap().button = ClickButton::Left;
                                        cx.notify();
                                    })))
                                    .child(self.seg_btn("btn_r", "Chuột phải", cfg.button == ClickButton::Right).on_click(cx.listener(|this, _, _, cx| {
                                        this.swarm.config.lock().unwrap().button = ClickButton::Right;
                                        cx.notify();
                                    })))
                                    .child(self.seg_btn("btn_m", "Chuột giữa", cfg.button == ClickButton::Middle).on_click(cx.listener(|this, _, _, cx| {
                                        this.swarm.config.lock().unwrap().button = ClickButton::Middle;
                                        cx.notify();
                                    }))),
                            )
                            .child(
                                div()
                                    .p(px(3.0))
                                    .rounded(px(8.0))
                                    .bg(self.theme.surface_low)
                                    .flex()
                                    .gap(px(4.0))
                                    .child(self.seg_btn("mod_t", "Toggle (Bấm F6)", cfg.mode == TriggerMode::Toggle).on_click(cx.listener(|this, _, _, cx| {
                                        this.swarm.config.lock().unwrap().mode = TriggerMode::Toggle;
                                        cx.notify();
                                    })))
                                    .child(self.seg_btn("mod_h", "Hold (Giữ F6)", cfg.mode == TriggerMode::Hold).on_click(cx.listener(|this, _, _, cx| {
                                        this.swarm.config.lock().unwrap().mode = TriggerMode::Hold;
                                        cx.notify();
                                    }))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pt(px(8.0))
                            .border_t_1()
                            .border_color(self.theme.outline_variant)
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(self.theme.primary)
                                    .child(format!("Tổng số click đã gửi: {}", total)),
                            )
                            .child(self.btn_secondary("sw_reset", "Đặt lại bộ đếm").on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.swarm.total_clicks.store(0, Ordering::Relaxed);
                                    cx.notify();
                                }),
                            )),
                    ),
            )
    }

    fn render_page_scroll(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let cfg = self.scroll.config.lock().unwrap().clone();
        let active = self.scroll.active.load(Ordering::Relaxed);

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(self.page_header(
                "Infinity Scroll Pro",
                "Cuộn chuột vô cực 60–120Hz (Free-Spin), quán tính vật lý và cuộn ngang thông minh",
            ))
            .child(
                self.card()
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
                                    .child(
                                        div()
                                            .text_size(px(15.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("Bật lắng nghe Auto-Spin (Phím F7)"),
                                    )
                                    .child(self.toggle_pill("sc_arm", cfg.armed).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            let mut c = this.scroll.config.lock().unwrap();
                                            c.armed = !c.armed;
                                            cx.notify();
                                        }),
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if active {
                                        self.theme.status_success
                                    } else {
                                        self.theme.on_surface_variant
                                    })
                                    .child(if active { "● ĐANG CUỘN" } else { "○ Đang chờ" }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex_1()
                                    .p(px(12.0))
                                    .rounded(px(8.0))
                                    .bg(self.theme.surface_low)
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_size(px(13.0)).child(format!("Tốc độ cuộn: {:.0}", cfg.speed)))
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(6.0))
                                            .child(self.btn_secondary("spd_m", "-5").on_click(cx.listener(|this, _, _, cx| {
                                                let mut c = this.scroll.config.lock().unwrap();
                                                c.speed = (c.speed - 5.0).max(1.0);
                                                cx.notify();
                                            })))
                                            .child(self.btn_secondary("spd_p", "+5").on_click(cx.listener(|this, _, _, cx| {
                                                let mut c = this.scroll.config.lock().unwrap();
                                                c.speed = (c.speed + 5.0).min(100.0);
                                                cx.notify();
                                            }))),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .p(px(12.0))
                                    .rounded(px(8.0))
                                    .bg(self.theme.surface_low)
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_size(px(13.0)).child(format!("Độ mượt: mức {}/5", cfg.smoothness)))
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(6.0))
                                            .child(self.btn_secondary("sm_m", "-1").on_click(cx.listener(|this, _, _, cx| {
                                                let mut c = this.scroll.config.lock().unwrap();
                                                c.smoothness = c.smoothness.saturating_sub(1).max(1);
                                                cx.notify();
                                            })))
                                            .child(self.btn_secondary("sm_p", "+1").on_click(cx.listener(|this, _, _, cx| {
                                                let mut c = this.scroll.config.lock().unwrap();
                                                c.smoothness = (c.smoothness + 1).min(5);
                                                cx.notify();
                                            }))),
                                    ),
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
                                    .bg(self.theme.surface_low)
                                    .flex()
                                    .gap(px(4.0))
                                    .child(self.seg_btn("dir_d", "Cuộn xuống ↓", cfg.direction == ScrollDirection::Down).on_click(cx.listener(|this, _, _, cx| {
                                        this.scroll.config.lock().unwrap().direction = ScrollDirection::Down;
                                        cx.notify();
                                    })))
                                    .child(self.seg_btn("dir_u", "Cuộn lên ↑", cfg.direction == ScrollDirection::Up).on_click(cx.listener(|this, _, _, cx| {
                                        this.scroll.config.lock().unwrap().direction = ScrollDirection::Up;
                                        cx.notify();
                                    }))),
                            )
                            .child(
                                div()
                                    .p(px(3.0))
                                    .rounded(px(8.0))
                                    .bg(self.theme.surface_low)
                                    .flex()
                                    .gap(px(4.0))
                                    .child(self.seg_btn("sc_t", "Toggle (Bấm F7)", !cfg.hold_mode).on_click(cx.listener(|this, _, _, cx| {
                                        this.scroll.config.lock().unwrap().hold_mode = false;
                                        cx.notify();
                                    })))
                                    .child(self.seg_btn("sc_h", "Hold (Giữ F7)", cfg.hold_mode).on_click(cx.listener(|this, _, _, cx| {
                                        this.scroll.config.lock().unwrap().hold_mode = true;
                                        cx.notify();
                                    }))),
                            ),
                    ),
            )
            .child(
                self.card()
                    .child(div().text_size(px(14.5)).font_weight(FontWeight::SEMIBOLD).child("Quán tính & Cuộn ngang"))
                    .child(
                        div()
                            .flex()
                            .gap(px(24.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(div().text_size(px(13.0)).child("Quán tính Inertia Free-Spin"))
                                    .child(self.toggle_pill("t_inertia", self.inertia_enabled).on_click(cx.listener(|this, _, _, cx| {
                                        this.inertia_enabled = !this.inertia_enabled;
                                        cx.notify();
                                    }))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(div().text_size(px(13.0)).child("Shift + Cuộn để cuộn ngang"))
                                    .child(self.toggle_pill("t_hscroll", self.horizontal_scroll_shift).on_click(cx.listener(|this, _, _, cx| {
                                        this.horizontal_scroll_shift = !this.horizontal_scroll_shift;
                                        cx.notify();
                                    }))),
                            ),
                    ),
            )
    }

    fn render_page_profiles(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(self.page_header(
                "Auto-Profile theo ứng dụng",
                "Tự động đổi DPI, Polling Rate và chế độ cuộn khi chuyển cửa sổ game / phần mềm",
            ))
            .child(
                self.card()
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
                                    .child(div().text_size(px(14.5)).font_weight(FontWeight::SEMIBOLD).child("Tự động chuyển Profile"))
                                    .child(self.toggle_pill("t_autoprof", self.settings.auto_profile_enabled).on_click(cx.listener(|this, _, _, cx| {
                                        this.settings.auto_profile_enabled = !this.settings.auto_profile_enabled;
                                        this.save_settings();
                                        cx.notify();
                                    }))),
                            )
                            .child(self.btn_primary("add_prof", "+ Thêm Profile").on_click(cx.listener(|this, _, _, cx| {
                                let n = this.settings.profiles.len() + 1;
                                this.settings.profiles.push(MouseProfile {
                                    name: format!("Profile tùy chỉnh {}", n),
                                    target_exes: vec!["app.exe".into()],
                                    dpi_index: this.cfg.active_dpi_index,
                                    polling_rate_idx: this.cfg.polling_rate_idx,
                                    enable_infinity_scroll: false,
                                    enable_swarm_click: false,
                                });
                                this.save_settings();
                                cx.notify();
                            }))),
                    )
                    .children(self.settings.profiles.iter().enumerate().map(|(i, p)| {
                        let active = self.settings.active_profile_idx == i;
                        let dpi_v = self.cfg.dpi_levels[p.dpi_index.min(5)];
                        div()
                            .id(("prof_card", i))
                            .p(px(12.0))
                            .rounded(px(8.0))
                            .bg(if active {
                                self.theme.primary_container
                            } else {
                                self.theme.surface_low
                            })
                            .border_1()
                            .border_color(if active {
                                self.theme.primary
                            } else {
                                self.theme.outline_variant
                            })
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
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(self.theme.on_surface_variant)
                                            .child(format!("Ứng dụng: {}", p.target_exes.join(", "))),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(self.theme.primary)
                                    .child(format!("{} DPI • Nấc {}", dpi_v, p.dpi_index + 1)),
                            )
                    })),
            )
    }

    fn render_page_lab(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let max_hz = self
            .tester
            .hz_history
            .iter()
            .copied()
            .max()
            .unwrap_or(1000)
            .max(250) as f32;

        // Vẽ biểu đồ cột Polling Rate bằng Flexbox GPUI thuần (siêu mượt 60 FPS)
        let mut bars = div()
            .h(px(90.0))
            .w_full()
            .p(px(8.0))
            .rounded(px(8.0))
            .bg(self.theme.surface_lowest)
            .flex()
            .items_end()
            .gap(px(2.0));
        for &hz in self.tester.hz_history.iter() {
            let h = ((hz as f32 / max_hz).clamp(0.04, 1.0) * 70.0).max(3.0);
            bars = bars.child(
                div()
                    .flex_1()
                    .h(px(h))
                    .rounded_t(px(2.0))
                    .bg(self.theme.primary),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(self.page_header(
                "Mouse Lab — Đo Polling Rate & Double-Click",
                "Đo tần số phản hồi thực tế (Hz), CPS và phát hiện lỗi switch double-click (< 80 ms)",
            ))
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .child(self.stat_chip("Polling Rate", format!("{} Hz", self.tester.current_hz), Some(self.theme.primary)))
                    .child(self.stat_chip("Đỉnh (Peak)", format!("{} Hz", self.tester.peak_hz), None))
                    .child(self.stat_chip("CPS hiện tại", format!("{:.1}", self.tester.current_cps), None))
                    .child(self.stat_chip(
                        "Lỗi Double-Click",
                        format!("{}", self.tester.double_click_warnings),
                        if self.tester.double_click_warnings > 0 {
                            Some(self.theme.error)
                        } else {
                            Some(self.theme.status_success)
                        },
                    )),
            )
            .child(
                self.card()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child("Biểu đồ Polling Rate trực tiếp"))
                            .child(self.btn_secondary("lab_reset", "Làm mới").on_click(cx.listener(|this, _, _, cx| {
                                this.tester.reset();
                                cx.notify();
                            }))),
                    )
                    .child(bars)
                    // Test Pad tương tác trực tiếp bằng GPUI mouse events
                    .child(
                        div()
                            .id("mouse_test_pad")
                            .h(px(170.0))
                            .w_full()
                            .rounded(px(10.0))
                            .bg(self.theme.surface_low)
                            .border_1()
                            .border_color(self.theme.primary)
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
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.tester.record_click();
                                    cx.notify();
                                }),
                            )
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(|this, _, _, cx| {
                                    this.tester.record_click();
                                    cx.notify();
                                }),
                            )
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(self.theme.on_surface)
                                    .child("Rê chuột vòng tròn tại đây để đo Polling Rate (Hz)"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(self.theme.on_surface_variant)
                                    .child(format!(
                                        "Bấm chuột trái/phải liên tục để đo CPS & Double-Click • Khoảng cách gần nhất: {}",
                                        self.tester
                                            .last_click_gap_ms
                                            .map(|ms| format!("{} ms", ms))
                                            .unwrap_or_else(|| "--".into())
                                    )),
                            ),
                    ),
            )
    }

    fn render_page_settings(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(self.page_header(
                "Cài đặt & Tích hợp RustyFiles",
                "Đồng bộ giao diện từ %APPDATA%\\rustyfiles\\settings.toml và quản lý tài nguyên",
            ))
            .child(
                self.card()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child("Tự động đồng bộ theme RustyFiles"))
                                    .child(div().text_size(px(11.5)).text_color(self.theme.on_surface_variant).child("Đọc màu nhấn, Dark/Light và Mica từ settings.toml")),
                            )
                            .child(self.toggle_pill("set_sync", self.settings.sync_rustyfiles_theme).on_click(cx.listener(|this, _, _, cx| {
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
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child("Bấm X thoát sạch 100% RAM"))
                                    .child(div().text_size(px(11.5)).text_color(self.theme.on_surface_variant).child("Không giữ tiến trình nền và gỡ toàn bộ hook ngay khi đóng cửa sổ")),
                            )
                            .child(self.toggle_pill("set_ram", self.settings.exit_clears_ram).on_click(cx.listener(|this, _, _, cx| {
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
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child("Cảnh báo Pin yếu (< 15%) & OSD đổi DPI"))
                                    .child(div().text_size(px(11.5)).text_color(self.theme.on_surface_variant).child("Hiện thông báo gọn khi pin chuột yếu")),
                            )
                            .child(self.toggle_pill("set_osd", self.settings.osd_low_battery_warn).on_click(cx.listener(|this, _, _, cx| {
                                this.settings.osd_low_battery_warn = !this.settings.osd_low_battery_warn;
                                this.save_settings();
                                cx.notify();
                            }))),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(10.0))
                            .pt(px(8.0))
                            .border_t_1()
                            .border_color(self.theme.outline_variant)
                            .child(self.btn_primary("set_reload", "Đồng bộ lại Theme ngay").on_click(cx.listener(|this, _, _, cx| {
                                this.refresh_theme();
                                cx.notify();
                            })))
                            .child(self.btn_secondary("set_reset_all", "Khôi phục mặc định").on_click(cx.listener(|this, _, _, cx| {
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
                            .p(px(20.0))
                            .child(content),
                    ),
            )
    }
}
