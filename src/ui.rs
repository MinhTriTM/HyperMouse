//! Giao diện đồ họa HyperMouse — phong cách Addon chuẩn RustyFiles (Sidebar + Card Mica/Glass)

use crate::hid_m6x::{M6xConfig, M6xDriver};
use crate::infinity_scroll::{InfinityScrollEngine, ScrollDirection};
use crate::rusty_theme::RustyPalette;
use crate::swarm_click::{ClickButton, SwarmClickEngine, TriggerMode};
use crate::tester::MouseTester;
use egui::{Color32, CornerRadius, Frame, Margin, RichText, Stroke, Ui, Vec2};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Overview,
    DpiSensor,
    SwarmClick,
    InfinityScroll,
    Tester,
}

pub struct HyperMouseApp {
    palette: RustyPalette,
    cli_theme: Option<String>,
    last_theme_sync: Instant,
    tab: ActiveTab,
    driver: M6xDriver,
    cfg: M6xConfig,
    swarm: SwarmClickEngine,
    scroll: InfinityScrollEngine,
    tester: MouseTester,
    last_battery_poll: Instant,
}

impl HyperMouseApp {
    pub fn new(cc: &eframe::CreationContext<'_>, cli_theme: Option<String>) -> Self {
        load_vietnamese_font(&cc.egui_ctx);
        let palette = RustyPalette::load(cli_theme.as_deref());
        palette.apply_to_egui(&cc.egui_ctx);

        Self {
            palette,
            cli_theme,
            last_theme_sync: Instant::now(),
            tab: ActiveTab::Overview,
            driver: M6xDriver::new(),
            cfg: M6xConfig::default(),
            swarm: SwarmClickEngine::start(),
            scroll: InfinityScrollEngine::start(),
            tester: MouseTester::default(),
            last_battery_poll: Instant::now(),
        }
    }

    fn card_frame(&self) -> Frame {
        Frame::new()
            .fill(self.palette.bg_card)
            .stroke(Stroke::new(1.0_f32, self.palette.border))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::same(16))
    }
}

impl eframe::App for HyperMouseApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Tự đồng bộ lại theme từ RustyFiles mỗi 2.5 giây (giống HyperTask)
        if self.last_theme_sync.elapsed() > Duration::from_millis(2500) {
            self.palette = RustyPalette::load(self.cli_theme.as_deref());
            self.palette.apply_to_egui(ctx);
            self.last_theme_sync = Instant::now();
        }

        // Cập nhật pin chuột mỗi 15 giây nếu đang kết nối
        if self.driver.status.connected && self.last_battery_poll.elapsed() > Duration::from_secs(15)
        {
            let _ = self.driver.poll_device_info();
            self.last_battery_poll = Instant::now();
        }

        self.tester.refresh_cps();

        // Yêu cầu vẽ lại định kỳ nhẹ (20 FPS khi active, 4 FPS khi nghỉ)
        let is_busy = self.swarm.active.load(Ordering::Relaxed)
            || self.scroll.active.load(Ordering::Relaxed)
            || self.tab == ActiveTab::Tester;
        ctx.request_repaint_after(Duration::from_millis(if is_busy { 50 } else { 250 }));

        // SIDEBAR TRÁI CHUẨN RUSTYFILES ADDON
        egui::SidePanel::left("hypermouse_sidebar")
            .resizable(false)
            .exact_width(225.0)
            .frame(
                Frame::new()
                    .fill(self.palette.bg_sidebar)
                    .stroke(Stroke::new(1.0_f32, self.palette.border))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("HyperMouse")
                            .size(20.0)
                            .strong()
                            .color(self.palette.text_primary),
                    );
                });
                ui.label(
                    RichText::new("Tiện ích bổ sung RustyFiles")
                        .size(11.5)
                        .color(self.palette.text_muted),
                );
                ui.add_space(12.0);

                // Card trạng thái chuột mini trên sidebar
                self.card_frame().inner_margin(Margin::same(12)).show(ui, |ui| {
                    let (dot_color, state_text) = if self.driver.status.connected {
                        (Color32::from_rgb(34, 197, 94), "Đã kết nối")
                    } else {
                        (Color32::from_rgb(245, 158, 11), "Chưa thấy M6X")
                    };
                    ui.horizontal(|ui| {
                        ui.colored_label(dot_color, "●");
                        ui.label(RichText::new(state_text).strong().size(12.5));
                    });
                    if let Some(m) = self.driver.status.model {
                        ui.label(
                            RichText::new(m.display_name())
                                .size(11.5)
                                .color(self.palette.text_muted),
                        );
                    }
                    if let Some(bat) = self.driver.status.battery_percent {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!(
                                "Pin: {}%{}",
                                bat,
                                if self.driver.status.is_charging {
                                    " (Đang sạc)"
                                } else {
                                    ""
                                }
                            ))
                            .size(12.5)
                            .strong()
                            .color(self.palette.accent),
                        );
                    }
                });

                ui.add_space(14.0);

                // Danh mục trang điều hướng
                self.nav_button(ui, ActiveTab::Overview, "Tổng quan & Pin");
                self.nav_button(ui, ActiveTab::DpiSensor, "DPI & Cảm biến M6X");
                self.nav_button(ui, ActiveTab::SwarmClick, "Auto Swarm Click");
                self.nav_button(ui, ActiveTab::InfinityScroll, "Infinity Scroll");
                self.nav_button(ui, ActiveTab::Tester, "Đo Hz & Double-Click");

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.label(
                        RichText::new(&self.palette.source_label)
                            .size(10.5)
                            .color(self.palette.text_muted),
                    );
                    ui.label(
                        RichText::new("ESC / F8: Dừng khẩn cấp")
                            .size(11.0)
                            .color(Color32::from_rgb(248, 113, 113)),
                    );
                });
            });

        // NỘI DUNG CHÍNH
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(self.palette.bg_window)
                    .inner_margin(Margin::same(20)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                    ActiveTab::Overview => self.render_overview(ui),
                    ActiveTab::DpiSensor => self.render_dpi_sensor(ui),
                    ActiveTab::SwarmClick => self.render_swarm_click(ui),
                    ActiveTab::InfinityScroll => self.render_infinity_scroll(ui),
                    ActiveTab::Tester => self.render_tester(ui),
                });
            });
    }
}

impl HyperMouseApp {
    fn nav_button(&mut self, ui: &mut Ui, tab: ActiveTab, label: &str) {
        let selected = self.tab == tab;
        let fill = if selected {
            self.palette.accent
        } else {
            Color32::TRANSPARENT
        };
        let text_color = if selected {
            Color32::WHITE
        } else {
            self.palette.text_primary
        };

        let btn = egui::Button::new(RichText::new(label).size(13.5).color(text_color))
            .fill(fill)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(10))
            .min_size(Vec2::new(ui.available_width(), 36.0));

        if ui.add(btn).clicked() {
            self.tab = tab;
        }
        ui.add_space(4.0);
    }

    fn render_overview(&mut self, ui: &mut Ui) {
        ui.heading(RichText::new("Tổng quan thiết bị & Pin").size(22.0).strong());
        ui.add_space(12.0);

        self.card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    let title = self
                        .driver
                        .status
                        .model
                        .map(|m| m.display_name())
                        .unwrap_or("Chưa kết nối chuột Lenovo Legion M6X");
                    ui.label(RichText::new(title).size(16.0).strong());
                    ui.label(
                        RichText::new(&self.driver.status.last_message)
                            .size(12.5)
                            .color(self.palette.text_muted),
                    );
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Quét lại HID").clicked() {
                        self.driver.reconnect();
                    }
                    if ui.button("Đọc Pin ngay").clicked() {
                        let _ = self.driver.poll_device_info();
                    }
                });
            });

            ui.add_space(12.0);
            if let Some(bat) = self.driver.status.battery_percent {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Mức pin hiện tại: {}%", bat)).strong());
                });
                let bar = egui::ProgressBar::new((bat as f32) / 100.0)
                    .fill(self.palette.accent)
                    .show_percentage();
                ui.add(bar);
            } else {
                ui.label(
                    RichText::new("Mẹo: Di chuyển chuột để đánh thức từ chế độ ngủ rồi bấm 'Đọc Pin ngay'.")
                        .size(12.0)
                        .color(self.palette.text_muted),
                );
            }

            if !self.driver.status.raw_info_hex.is_empty() {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("Raw HID (0x10): {}", self.driver.status.raw_info_hex))
                        .size(10.5)
                        .monospace()
                        .color(self.palette.text_muted),
                );
            }
        });

        ui.add_space(12.0);

        // Card tóm tắt trạng thái 2 động cơ mở rộng
        ui.columns(2, |cols| {
            self.card_frame().show(&mut cols[0], |ui| {
                let active = self.swarm.active.load(Ordering::Relaxed);
                ui.label(RichText::new("Auto Swarm Click").size(15.0).strong());
                ui.label(
                    RichText::new(if active {
                        "ĐANG CHẠY (Bấm F6 hoặc ESC để dừng)"
                    } else {
                        "Đang chờ — phím nóng F6"
                    })
                    .color(if active {
                        Color32::from_rgb(34, 197, 94)
                    } else {
                        self.palette.text_muted
                    }),
                );
                ui.label(format!(
                    "Tổng click đã gửi: {}",
                    self.swarm.total_clicks.load(Ordering::Relaxed)
                ));
            });

            self.card_frame().show(&mut cols[1], |ui| {
                let active = self.scroll.active.load(Ordering::Relaxed);
                ui.label(RichText::new("Infinity Scroll").size(15.0).strong());
                ui.label(
                    RichText::new(if active {
                        "ĐANG CUỘN VÔ CỰC (Bấm F7 hoặc ESC để dừng)"
                    } else {
                        "Đang chờ — phím nóng F7"
                    })
                    .color(if active {
                        Color32::from_rgb(34, 197, 94)
                    } else {
                        self.palette.text_muted
                    }),
                );
                ui.label("Cuộn mượt 60–120Hz không cần phần cứng Free-Spin");
            });
        });
    }

    fn render_dpi_sensor(&mut self, ui: &mut Ui) {
        ui.heading(RichText::new("DPI & Cảm biến Legion M6X").size(22.0).strong());
        ui.add_space(12.0);

        let max_dpi = self.driver.status.model.map(|m| m.max_dpi()).unwrap_or(8000);

        self.card_frame().show(ui, |ui| {
            ui.label(RichText::new("6 nấc DPI (Lưu trực tiếp vào chuột)").size(15.0).strong());
            ui.add_space(8.0);

            for i in 0..6 {
                ui.horizontal(|ui| {
                    let is_active = self.cfg.active_dpi_index == i;
                    if ui
                        .selectable_label(is_active, format!("Nấc {}", i + 1))
                        .clicked()
                    {
                        self.cfg.active_dpi_index = i;
                    }
                    ui.add(
                        egui::Slider::new(&mut self.cfg.dpi_levels[i], 100..=max_dpi)
                            .step_by(50.0)
                            .suffix(" DPI"),
                    );
                });
            }

            ui.add_space(10.0);
            if ui.button("Áp dụng DPI xuống chuột").clicked() {
                let _ = self
                    .driver
                    .apply_dpi(&self.cfg.dpi_levels, self.cfg.active_dpi_index);
            }
        });

        ui.add_space(12.0);

        self.card_frame().show(ui, |ui| {
            ui.label(RichText::new("Polling Rate, LOD, Debounce & Sleep").size(15.0).strong());
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.label("Tần số phản hồi (Polling Rate):");
                for (idx, label) in [(1, "125 Hz"), (2, "250 Hz"), (3, "500 Hz"), (4, "1000 Hz")] {
                    if ui
                        .selectable_label(self.cfg.polling_rate_idx == idx, label)
                        .clicked()
                    {
                        self.cfg.polling_rate_idx = idx;
                        let _ = self.driver.apply_polling_rate(idx);
                    }
                }
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.cfg.lod_high, "LOD cao (2mm thay vì 1mm)");
                ui.add_space(16.0);
                ui.label("Debounce:");
                ui.add(egui::Slider::new(&mut self.cfg.debounce_ms, 2..=20).suffix(" ms"));
            });

            ui.horizontal(|ui| {
                ui.label("Tự ngủ sau:");
                ui.add(egui::Slider::new(&mut self.cfg.sleep_minutes, 0..=30).suffix(" phút"));
                if ui.button("Áp dụng Cảm biến & Sleep").clicked() {
                    let _ = self
                        .driver
                        .apply_sensor_params(self.cfg.lod_high, self.cfg.debounce_ms);
                    let _ = self.driver.apply_sleep_time(self.cfg.sleep_minutes);
                }
            });
        });
    }

    fn render_swarm_click(&mut self, ui: &mut Ui) {
        ui.heading(RichText::new("Auto Swarm Click").size(22.0).strong());
        ui.add_space(12.0);

        let mut cfg = self.swarm.config.lock().unwrap();
        let active = self.swarm.active.load(Ordering::Relaxed);

        self.card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut cfg.armed, RichText::new("Kích hoạt lắng nghe phím nóng F6").strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let badge = if active { "● ĐANG BẮN CLICK" } else { "○ Đang nghỉ" };
                    let color = if active {
                        Color32::from_rgb(34, 197, 94)
                    } else {
                        self.palette.text_muted
                    };
                    ui.colored_label(color, RichText::new(badge).strong());
                });
            });

            ui.add_space(10.0);
            ui.add(egui::Slider::new(&mut cfg.cps, 1.0..=100.0).text("Tốc độ (CPS - Click/giây)"));
            ui.add(egui::Slider::new(&mut cfg.jitter_ms, 0..=30).text("Độ lệch ngẫu nhiên (Jitter +- ms)"));

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Nút chuột:");
                ui.selectable_value(&mut cfg.button, ClickButton::Left, "Chuột trái");
                ui.selectable_value(&mut cfg.button, ClickButton::Right, "Chuột phải");
                ui.selectable_value(&mut cfg.button, ClickButton::Middle, "Chuột giữa");
            });

            ui.horizontal(|ui| {
                ui.label("Chế độ kích hoạt:");
                ui.selectable_value(&mut cfg.mode, TriggerMode::Toggle, "Bấm F6 để Bật / Tắt");
                ui.selectable_value(&mut cfg.mode, TriggerMode::Hold, "Giữ F6 để bắn liên tục");
            });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(format!(
                    "Tổng số click đã thực hiện: {}",
                    self.swarm.total_clicks.load(Ordering::Relaxed)
                ));
                if ui.button("Đặt lại bộ đếm").clicked() {
                    self.swarm.total_clicks.store(0, Ordering::Relaxed);
                }
            });
        });
    }

    fn render_infinity_scroll(&mut self, ui: &mut Ui) {
        ui.heading(RichText::new("Infinity Scroll (Cuộn chuột vô cực)").size(22.0).strong());
        ui.add_space(12.0);

        let mut cfg = self.scroll.config.lock().unwrap();
        let active = self.scroll.active.load(Ordering::Relaxed);

        self.card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut cfg.armed, RichText::new("Kích hoạt lắng nghe phím nóng F7").strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let badge = if active { "● ĐANG CUỘN" } else { "○ Đang nghỉ" };
                    let color = if active {
                        Color32::from_rgb(34, 197, 94)
                    } else {
                        self.palette.text_muted
                    };
                    ui.colored_label(color, RichText::new(badge).strong());
                });
            });

            ui.add_space(10.0);
            ui.add(egui::Slider::new(&mut cfg.speed, 1.0..=100.0).text("Tốc độ cuộn vô cực"));
            ui.add(egui::Slider::new(&mut cfg.smoothness, 1..=5).text("Độ mượt khung hình (1–5)"));

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Chiều cuộn:");
                ui.selectable_value(&mut cfg.direction, ScrollDirection::Down, "Cuộn xuống ↓");
                ui.selectable_value(&mut cfg.direction, ScrollDirection::Up, "Cuộn lên ↑");
            });

            ui.horizontal(|ui| {
                ui.label("Kiểu điều khiển:");
                ui.selectable_value(&mut cfg.hold_mode, false, "Bấm F7 để Bật / Tắt");
                ui.selectable_value(&mut cfg.hold_mode, true, "Giữ F7 để cuộn liên tục");
            });
        });
    }

    fn render_tester(&mut self, ui: &mut Ui) {
        ui.heading(RichText::new("Đo Polling Rate (Hz) & Kiểm tra Double-Click").size(22.0).strong());
        ui.add_space(12.0);

        self.card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Polling Rate: {} Hz (Đỉnh: {} Hz)", self.tester.current_hz, self.tester.peak_hz))
                        .size(16.0)
                        .strong()
                        .color(self.palette.accent),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Làm mới").clicked() {
                        self.tester.reset();
                    }
                });
            });

            ui.label(format!(
                "CPS hiện tại: {:.1} (Đỉnh: {:.1}) | Tổng click: {} | Cảnh báo Double-Click (<80ms): {}",
                self.tester.current_cps,
                self.tester.peak_cps,
                self.tester.total_test_clicks,
                self.tester.double_click_warnings
            ));
            if let Some(gap) = self.tester.last_click_gap_ms {
                ui.label(
                    RichText::new(format!("Khoảng cách 2 click gần nhất: {} ms", gap))
                        .color(self.palette.text_muted),
                );
            }

            ui.add_space(12.0);
            let desired = Vec2::new(ui.available_width(), 200.0);
            let (rect, response) = ui.allocate_exact_size(desired, egui::Sense::click_and_drag());

            if response.hovered() && ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
                self.tester.record_move();
            }
            if response.clicked() || response.secondary_clicked() || response.middle_clicked() {
                self.tester.record_click();
            }

            ui.painter().rect(
                rect,
                CornerRadius::same(12),
                self.palette.bg_sidebar,
                Stroke::new(1.5_f32, self.palette.accent),
                egui::StrokeKind::Inside,
            );
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Rê chuột vòng tròn tại đây để đo Polling Rate (Hz)\nhoặc bấm liên tục để test CPS & lỗi Double-Click",
                egui::FontId::proportional(14.0),
                self.palette.text_muted,
            );
        });
    }
}

/// Nạp font Segoe UI hệ thống để hiển thị 100% tiếng Việt có dấu sắc nét
fn load_vietnamese_font(ctx: &egui::Context) {
    let font_path = r"C:\Windows\Fonts\segoeui.ttf";
    if let Ok(bytes) = std::fs::read(font_path) {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "segoe_ui".to_owned(),
            egui::FontData::from_owned(bytes).into(),
        );
        if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            prop.insert(0, "segoe_ui".to_owned());
        }
        ctx.set_fonts(fonts);
    }
}
