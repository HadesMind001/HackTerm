use crate::modules::system::SystemState;
use crate::modules::themes::Theme;
use crate::modules::widgets::sparkline::sparkline_row;
use crate::modules::widgets::card::{card, section_header, divider};
use egui::{self, FontId};

pub fn show_left_sidebar(ui: &mut egui::Ui, system: &SystemState, theme: &Theme) {
    ui.set_min_width(210.0);
    ui.set_max_width(210.0);

    ui.add_space(2.0);

    card(ui, theme, |ui| {
        section_header(ui, "SYSTEM", theme);

        let cpu_data: Vec<f32> = cpu_core_avg(&system.cpu_history);
        let cpu_val = system.cpu_total;
        let cpu_color = if cpu_val > 80.0 {
            theme.error
        } else if cpu_val > 60.0 {
            theme.warning
        } else {
            theme.accent
        };
        sparkline_row(
            ui,
            "CPU",
            &format!("{:.1}%", cpu_val),
            &cpu_data,
            cpu_color,
            theme,
        );

        let ram_color = if system.ram_usage_percent > 80.0 {
            theme.error
        } else if system.ram_usage_percent > 60.0 {
            theme.warning
        } else {
            theme.accent2
        };
        sparkline_row(
            ui,
            "RAM",
            &format!("{:.1}%", system.ram_usage_percent),
            &system.ram_history,
            ram_color,
            theme,
        );

        let disk_color = theme.info;
        sparkline_row(
            ui,
            "DSK",
            &format!(
                "{:.0}%",
                system
                    .disk_history
                    .last()
                    .copied()
                    .unwrap_or(0.0)
            ),
            &system.disk_history,
            disk_color,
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
            sparkline_row(
                ui,
                "TMP",
                &format!("{:.0}°C", system.temperature),
                &system.temp_history,
                temp_color,
                theme,
            );
        }

        if system.battery_percent.is_some() {
            let bat_val = system.battery_percent.unwrap_or(0.0);
            let bat_color = if bat_val < 20.0 {
                theme.error
            } else if bat_val < 50.0 {
                theme.warning
            } else {
                theme.success
            };
            sparkline_row(
                ui,
                "BAT",
                &format!("{:.0}%", bat_val),
                &system.battery_history,
                bat_color,
                theme,
            );
        }
    });

    card(ui, theme, |ui| {
        section_header(ui, "PROCESSES", theme);

        egui::ScrollArea::vertical()
            .max_height(240.0)
            .show(ui, |ui| {
                let mono = FontId::monospace(14.0);

                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("PID")
                            .color(theme.text_secondary)
                            .font(mono.clone()),
                    );
                    ui.label(
                        egui::RichText::new("CPU")
                            .color(theme.text_secondary)
                            .font(mono.clone()),
                    );
                    ui.label(
                        egui::RichText::new("NAME")
                            .color(theme.text_secondary)
                            .font(mono.clone()),
                    );
                });
                divider(ui, theme);
                ui.add_space(1.0);

                for proc in system.processes.iter().take(20) {
                    let cpu_color = if proc.cpu > 50.0 {
                        theme.error
                    } else if proc.cpu > 10.0 {
                        theme.warning
                    } else {
                        theme.text_secondary
                    };
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("{:>5}", proc.pid))
                                .color(theme.text_secondary)
                                .font(mono.clone()),
                        );
                        ui.label(
                            egui::RichText::new(format!("{:>5.1}", proc.cpu))
                                .color(cpu_color)
                                .font(mono.clone()),
                        );
                        let name = if proc.name.len() > 16 {
                            &proc.name[..15]
                        } else {
                            &proc.name
                        };
                        ui.label(
                            egui::RichText::new(name)
                                .color(theme.fg)
                                .font(mono.clone()),
                        );
                    });
                }
            });
    });
}

fn cpu_core_avg(history: &[Vec<f32>]) -> Vec<f32> {
    if history.is_empty() {
        return Vec::new();
    }
    let len = history[0].len();
    (0..len)
        .map(|i| {
            let sum: f32 = history
                .iter()
                .map(|h| h.get(i).copied().unwrap_or(0.0))
                .sum();
            sum / history.len() as f32
        })
        .collect()
}
