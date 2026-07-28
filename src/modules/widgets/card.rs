use crate::modules::themes::Theme;
use egui::{self, FontId, Rect, Sense, Stroke, Vec2, Color32};

pub fn card<R>(
    ui: &mut egui::Ui,
    theme: &Theme,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> (R, Rect) {
    let outer_margin = 4.0;
    let inner_margin = 8.0;

    let frame = egui::Frame::new()
        .fill(theme.bg_card)
        .corner_radius(egui::CornerRadius::same(4))
        .inner_margin(inner_margin)
        .outer_margin(outer_margin)
        .stroke(Stroke::new(1.0, theme.border_subtle));

    let resp = frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        add_contents(ui)
    });

    (resp.inner, resp.response.rect)
}

pub fn section_header(ui: &mut egui::Ui, title: &str, theme: &Theme) {
    let mono = FontId::monospace(14.0);
    ui.add_space(2.0);
    ui.label(
        egui::RichText::new(title)
            .color(theme.accent)
            .font(mono)
            .strong(),
    );
    ui.add_space(1.0);
}

pub fn divider(ui: &mut egui::Ui, theme: &Theme) {
    let w = ui.available_width();
    let (response, painter) = ui.allocate_painter(Vec2::new(w, 1.0), Sense::hover());
    let rect = response.rect;
    painter.rect_filled(rect, 0.0, theme.border_subtle);
}

pub fn status_dot(ui: &mut egui::Ui, color: Color32) {
    let (response, painter) = ui.allocate_painter(Vec2::new(8.0, 8.0), Sense::hover());
    let center = response.rect.center();
    painter.circle_filled(center, 3.0, color);
}
