use crate::modules::network::NetworkState;
use crate::modules::system::SystemState;
use crate::modules::themes::Theme;
use chrono::Local;
use egui::{self, Color32, FontId, Stroke};

pub fn show_top_bar(
    ui: &mut egui::Ui,
    system: &SystemState,
    _network: &NetworkState,
    theme: &Theme,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;

        let mono = FontId::monospace(15.0);
        let mono_sm = FontId::monospace(14.0);

        let brand_bg = Color32::from_rgba_premultiplied(
            theme.accent.r(),
            theme.accent.g(),
            theme.accent.b(),
            20,
        );
        let brand_frame = egui::Frame::new()
            .fill(brand_bg)
            .corner_radius(egui::CornerRadius::same(3))
            .inner_margin(egui::Margin::symmetric(8, 3));
        brand_frame.show(ui, |ui| {
            ui.label(
                egui::RichText::new("CYBERTERM")
                    .color(theme.accent)
                    .font(mono.clone())
                    .strong(),
            );
        });

        ui.add_space(8.0);

        chip(ui, &format!(
            "{}@{}",
            system.username, system.hostname
        ), theme.text_dim, &mono_sm, theme);

        ui.add_space(4.0);

        let cwd = std::env::current_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| "~".into());
        let short_cwd = if cwd.len() > 30 {
            format!("…{}", &cwd[cwd.len() - 28..])
        } else {
            cwd
        };
        chip(ui, &short_cwd, theme.text_dim, &mono_sm, theme);

        ui.add_space(8.0);

        let cpu_color = if system.cpu_total > 80.0 {
            theme.error
        } else if system.cpu_total > 60.0 {
            theme.warning
        } else {
            theme.accent
        };
        metric_chip(ui, "CPU", &format!("{:.1}%", system.cpu_total), cpu_color, theme);

        let ram_color = if system.ram_usage_percent > 80.0 {
            theme.error
        } else if system.ram_usage_percent > 60.0 {
            theme.warning
        } else {
            theme.accent2
        };
        metric_chip(
            ui,
            "RAM",
            &format!("{:.1}%", system.ram_usage_percent),
            ram_color,
            theme,
        );

        if system.temperature > 0.0 {
            let temp_color = if system.temperature > 80.0 {
                theme.error
            } else if system.temperature > 60.0 {
                theme.warning
            } else {
                theme.accent
            };
            metric_chip(
                ui,
                "TMP",
                &format!("{:.0}°C", system.temperature),
                temp_color,
                theme,
            );
        }

        if let Some(bat) = system.battery_percent {
            let bat_color = if bat < 20.0 {
                theme.error
            } else if bat < 50.0 {
                theme.warning
            } else {
                theme.success
            };
            let charging = if system.battery_charging { "⚡" } else { "" };
            metric_chip(
                ui,
                "BAT",
                &format!("{}{:.0}%", charging, bat),
                bat_color,
                theme,
            );
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            let now = Local::now();

            let time_bg = Color32::from_rgba_premultiplied(
                theme.accent.r(),
                theme.accent.g(),
                theme.accent.b(),
                15,
            );
            let time_frame = egui::Frame::new()
                .fill(time_bg)
                .corner_radius(egui::CornerRadius::same(3))
                .inner_margin(egui::Margin::symmetric(6, 2));
            time_frame.show(ui, |ui| {
                ui.label(
                    egui::RichText::new(now.format("%H:%M:%S").to_string())
                        .color(theme.accent)
                        .font(mono.clone()),
                );
            });

            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(now.format("%a %b %d").to_string())
                    .color(theme.text_dim)
                    .font(mono_sm),
            );
        });
    });
}

fn chip(ui: &mut egui::Ui, text: &str, color: Color32, font: &FontId, _theme: &Theme) {
    ui.label(egui::RichText::new(text).color(color).font(font.clone()));
}

fn metric_chip(
    ui: &mut egui::Ui,
    label: &str,
    value: &str,
    color: Color32,
    theme: &Theme,
) {
    let mono = FontId::monospace(14.0);
    let bg = Color32::from_rgba_premultiplied(color.r(), color.g(), color.b(), 12);
    let border_color = Color32::from_rgba_premultiplied(color.r(), color.g(), color.b(), 35);

    let frame = egui::Frame::new()
        .fill(bg)
        .corner_radius(egui::CornerRadius::same(3))
        .inner_margin(egui::Margin::symmetric(6, 2))
        .outer_margin(egui::Margin::symmetric(2, 0))
        .stroke(Stroke::new(1.0, border_color));

    frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(
                egui::RichText::new(label)
                    .color(theme.text_secondary)
                    .font(mono.clone()),
            );
            ui.label(egui::RichText::new(value).color(theme.text_bright).font(mono));
        });
    });
}
