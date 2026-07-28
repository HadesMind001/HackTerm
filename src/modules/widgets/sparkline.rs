use crate::modules::themes::Theme;
use egui::{self, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};

pub fn sparkline_row(
    ui: &mut egui::Ui,
    label: &str,
    value_text: &str,
    data: &[f32],
    color: Color32,
    theme: &Theme,
) {
    let mono = FontId::monospace(14.0);
    let w = ui.available_width();
    let row_h = 32.0;

    let (response, painter) = ui.allocate_painter(Vec2::new(w, row_h), Sense::hover());
    let rect = response.rect;

    let spark_h = 14.0;
    let spark_y_offset = (row_h - spark_h) / 2.0;
    let spark_rect = Rect::from_min_size(
        rect.min + Vec2::new(0.0, spark_y_offset),
        Vec2::new(rect.width(), spark_h),
    );

    painter.rect_filled(spark_rect, 2.0, theme.bg_card);

    if data.len() >= 2 {
        let max_val = data.iter().copied().fold(0.0f32, f32::max).max(1.0);

        let points: Vec<Pos2> = data
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let x =
                    spark_rect.left() + (i as f32 / (data.len() - 1) as f32) * spark_rect.width();
                let y = spark_rect.bottom() - (v / max_val) * spark_rect.height();
                Pos2::new(x, y)
            })
            .collect();

        let fill = Color32::from_rgba_premultiplied(color.r(), color.g(), color.b(), 20);
        let mut fill_pts = points.clone();
        fill_pts.push(Pos2::new(spark_rect.right(), spark_rect.bottom()));
        fill_pts.push(Pos2::new(spark_rect.left(), spark_rect.bottom()));
        if fill_pts.len() >= 3 {
            painter.add(egui::Shape::convex_polygon(
                fill_pts,
                fill,
                Stroke::NONE,
            ));
        }

        painter.add(egui::Shape::line(
            points,
            Stroke::new(1.5, color),
        ));
    }

    painter.text(
        spark_rect.min + Vec2::new(4.0, 1.0),
        egui::Align2::LEFT_TOP,
        label,
        mono.clone(),
        theme.text_bright,
    );

    painter.text(
        spark_rect.min + Vec2::new(spark_rect.width() - 4.0, 1.0),
        egui::Align2::RIGHT_TOP,
        value_text,
        mono.clone(),
        theme.text_bright,
    );
}
