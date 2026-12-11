//! Bộ thành phần UI GPUI chuẩn 1:1 theo Design System "HyperMouse — Mica Precision" (Stitch)

use crate::theme::MicaTheme;
use gpui::prelude::*;
use gpui::{div, px, rgb, Div, ElementId, FontWeight, Hsla, IntoElement, Stateful};

/// Thẻ bề mặt Mica chuẩn Stitch (surface-container-low + viền 1px outline-variant)
pub fn mica_card(t: &MicaTheme) -> Div {
    div()
        .flex()
        .flex_col()
        .p(px(14.0))
        .gap(px(10.0))
        .rounded(px(10.0))
        .bg(t.surface_low)
        .border_1()
        .border_color(t.outline_variant)
}

/// Công tắc Toggle chuẩn Stitch (w-10 h-5 rounded-full, màu secondary #2EE5B5 khi bật)
pub fn toggle_switch(id: impl Into<ElementId>, on: bool, t: &MicaTheme) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(40.0))
        .h(px(20.0))
        .px(px(2.0))
        .rounded(px(9999.0))
        .bg(if on { t.secondary } else { t.surface_highest })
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
                .bg(if on { t.on_primary } else { t.on_surface_variant }),
        )
}

/// Nút chính chuẩn Stitch (bg-dark-secondary #2EE5B5, chữ đậm #042F25)
pub fn btn_primary(id: impl Into<ElementId>, label: &str, t: &MicaTheme) -> Stateful<Div> {
    div()
        .id(id)
        .px(px(12.0))
        .py(px(6.0))
        .rounded(px(8.0))
        .bg(t.secondary)
        .text_color(t.on_primary)
        .text_size(px(12.0))
        .font_weight(FontWeight::SEMIBOLD)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.opacity(0.9))
        .child(label.to_string())
}

/// Nút phụ chuẩn Stitch (surface-container-high + viền outline-variant, hover viền secondary)
pub fn btn_secondary(id: impl Into<ElementId>, label: &str, t: &MicaTheme) -> Stateful<Div> {
    div()
        .id(id)
        .px(px(10.0))
        .py(px(6.0))
        .rounded(px(8.0))
        .bg(t.surface_high)
        .border_1()
        .border_color(t.outline_variant)
        .text_color(t.on_surface)
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.border_color(t.secondary).bg(t.surface_highest))
        .child(label.to_string())
}

/// Segmented Pill chuẩn Stitch (primary-container + viền secondary khi chọn)
pub fn seg_pill(
    id: impl Into<ElementId>,
    label: &str,
    selected: bool,
    t: &MicaTheme,
) -> Stateful<Div> {
    div()
        .id(id)
        .px(px(10.0))
        .py(px(5.0))
        .rounded(px(6.0))
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .when(selected, |d| {
            d.bg(t.primary_container)
                .border_1()
                .border_color(t.secondary)
                .text_color(t.on_primary_container)
        })
        .when(!selected, |d| {
            d.border_1()
                .border_color(gpui::transparent_black())
                .text_color(t.on_surface_variant)
                .hover(|s| s.bg(t.surface_high).text_color(t.on_surface))
        })
        .child(label.to_string())
}

/// Thanh tiến độ / Slider trực quan có track fill màu Emerald + núm tròn
pub fn visual_bar(frac: f32, width_px: f32, t: &MicaTheme) -> impl IntoElement {
    let clamped = frac.clamp(0.0, 1.0);
    let fill_w = (width_px * clamped).max(6.0);
    div()
        .w(px(width_px))
        .h(px(6.0))
        .rounded(px(9999.0))
        .bg(t.surface_highest)
        .flex()
        .items_center()
        .child(
            div()
                .w(px(fill_w))
                .h(px(6.0))
                .rounded(px(9999.0))
                .bg(t.secondary)
                .flex()
                .items_center()
                .justify_end()
                .child(
                    div()
                        .w(px(12.0))
                        .h(px(12.0))
                        .rounded(px(9999.0))
                        .bg(rgb(0xF8FAFC))
                        .border_2()
                        .border_color(t.secondary),
                ),
        )
}

/// Thẻ chỉ số Telemetry nhỏ gọn (6 Stat Chips ở Page 1 / 5 Chips ở Page 7)
pub fn stat_chip(label: &str, value: String, accent: Option<Hsla>, t: &MicaTheme) -> impl IntoElement {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .px(px(10.0))
        .py(px(8.0))
        .rounded(px(8.0))
        .bg(t.surface_low)
        .border_1()
        .border_color(t.outline_variant)
        .child(
            div()
                .text_size(px(10.5))
                .text_color(t.on_surface_variant)
                .child(label.to_string()),
        )
        .child(
            div()
                .text_size(px(14.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(accent.unwrap_or(t.on_surface))
                .child(value),
        )
}

/// Tiêu đề trang kèm badge thông số kỹ thuật bên phải chuẩn Stitch
pub fn page_heading(title: &str, right_badge: String, t: &MicaTheme) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_size(px(20.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.on_surface)
                .child(title.to_string()),
        )
        .child(
            div()
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(6.0))
                .bg(t.surface_low)
                .border_1()
                .border_color(t.outline_variant)
                .text_size(px(11.0))
                .text_color(t.on_surface_variant)
                .child(right_badge),
        )
}
