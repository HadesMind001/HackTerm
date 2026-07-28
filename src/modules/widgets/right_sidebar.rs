use crate::modules::network::NetworkState;
use crate::modules::themes::Theme;
use crate::modules::widgets::sparkline::sparkline_row;
use crate::modules::widgets::card::{card, section_header, divider, status_dot};
use egui::{self, FontId};

pub fn show_right_sidebar(ui: &mut egui::Ui, network: &NetworkState, theme: &Theme) {
    ui.set_min_width(230.0);
    ui.set_max_width(230.0);

    ui.add_space(2.0);

    card(ui, theme, |ui| {
        section_header(ui, "NETWORK", theme);
        let mono = FontId::monospace(14.0);

        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("IP").color(theme.text_secondary).font(mono.clone()));
            ui.label(egui::RichText::new(&network.ip_address).color(theme.fg).font(mono.clone()));
        });

        if !network.public_ip.is_empty() {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("PUB").color(theme.text_secondary).font(mono.clone()));
                ui.label(egui::RichText::new(&network.public_ip).color(theme.fg).font(mono.clone()));
            });
        }

        if !network.gateway.is_empty() {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("GW").color(theme.text_secondary).font(mono.clone()));
                ui.label(egui::RichText::new(&network.gateway).color(theme.fg).font(mono.clone()));
            });
        }
    });

    card(ui, theme, |ui| {
        let dl_color = theme.success;
        let dl_data: Vec<f32> = network.download_history.iter().map(|&v| v as f32).collect();
        sparkline_row(
            ui,
            "DOWN",
            &format_bytes(network.download_history.last().copied().unwrap_or(0.0)),
            &dl_data,
            dl_color,
            theme,
        );

        let ul_color = theme.info;
        let ul_data: Vec<f32> = network.upload_history.iter().map(|&v| v as f32).collect();
        sparkline_row(
            ui,
            "UP",
            &format_bytes(network.upload_history.last().copied().unwrap_or(0.0)),
            &ul_data,
            ul_color,
            theme,
        );
    });

    card(ui, theme, |ui| {
        section_header(ui, "INTERFACES", theme);

        for iface in &network.interfaces {
            let status_color = if iface.is_up {
                theme.success
            } else {
                theme.error
            };
            ui.horizontal(|ui| {
                status_dot(ui, status_color);
                ui.label(
                    egui::RichText::new(&iface.name).color(theme.fg).font(FontId::monospace(14.0)),
                );
                if iface.speed > 0 {
                    ui.label(
                        egui::RichText::new(format!("{}M", iface.speed)).color(theme.text_secondary).font(FontId::monospace(13.5)),
                    );
                }
            });
            for ip in &iface.ips {
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(ip).color(theme.text_secondary).font(FontId::monospace(13.0)),
                    );
                });
            }
        }
    });

    card(ui, theme, |ui| {
        section_header(ui, "CONNECTIONS", theme);
        let mono = FontId::monospace(13.5);

        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("{} active", network.connections.len()))
                    .color(theme.text_secondary)
                    .font(mono.clone()),
            );
            ui.label(
                egui::RichText::new(format!("{} listening", network.listening_ports.len()))
                    .color(theme.text_secondary)
                    .font(mono.clone()),
            );
        });

        divider(ui, theme);

        egui::ScrollArea::vertical()
            .max_height(100.0)
            .show(ui, |ui| {
                for conn in network.connections.iter().take(8) {
                    let state_color = match conn.state.as_str() {
                        "ESTABLISHED" => theme.success,
                        "LISTEN" => theme.accent,
                        "TIME_WAIT" => theme.warning,
                        _ => theme.text_dim,
                    };
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("{:>5}", conn.local_port))
                                .color(state_color)
                                .font(mono.clone()),
                        );
                        ui.label(
                            egui::RichText::new("→")
                                .color(theme.text_dim)
                                .font(mono.clone()),
                        );
                        let remote = if conn.remote_addr.len() > 18 {
                            format!("{}…", &conn.remote_addr[..17])
                        } else {
                            conn.remote_addr.clone()
                        };
                        ui.label(
                            egui::RichText::new(remote)
                                .color(theme.fg)
                                .font(mono.clone()),
                        );
                    });
                }
            });
    });

    if !network.docker_containers.is_empty() {
        card(ui, theme, |ui| {
            section_header(ui, "DOCKER", theme);
            for container in &network.docker_containers {
                let status_color = if container.status.contains("Up") {
                    theme.success
                } else {
                    theme.text_dim
                };
                ui.horizontal(|ui| {
                    status_dot(ui, status_color);
                    ui.label(
                        egui::RichText::new(&container.name).color(theme.fg).font(FontId::monospace(14.0)),
                    );
                });
            }
        });
    }

    if !network.ssh_sessions.is_empty() {
        card(ui, theme, |ui| {
            section_header(ui, "SSH", theme);
            for ssh in &network.ssh_sessions {
                ui.horizontal(|ui| {
                    status_dot(ui, theme.accent);
                    ui.label(
                        egui::RichText::new(&ssh.host).color(theme.fg).font(FontId::monospace(14.0)),
                    );
                });
            }
        });
    }
}

fn format_bytes(bytes: f64) -> String {
    if bytes < 1024.0 {
        format!("{:.0} B/s", bytes)
    } else if bytes < 1024.0 * 1024.0 {
        format!("{:.1} KB/s", bytes / 1024.0)
    } else if bytes < 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} MB/s", bytes / 1024.0 / 1024.0)
    } else {
        format!("{:.2} GB/s", bytes / 1024.0 / 1024.0 / 1024.0)
    }
}
