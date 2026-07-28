use crate::modules::themes::Theme;
use egui::{self, FontId, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickAction {
    None,
    OpenGit,
    OpenDocker,
    OpenNotes,
    OpenFiles,
    OpenLogs,
    OpenScripts,
    OpenSSH,
    OpenAI,
    NewTerminal,
}

pub fn show_bottom_panel(ui: &mut egui::Ui, theme: &Theme) -> QuickAction {
    let mut action = QuickAction::None;
    let mono = FontId::monospace(14.0);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;

        let buttons: &[(&str, &str, QuickAction)] = &[
            ("⌥", "Git", QuickAction::OpenGit),
            ("◆", "Docker", QuickAction::OpenDocker),
            ("¶", "Notes", QuickAction::OpenNotes),
            ("⊞", "Files", QuickAction::OpenFiles),
            ("≡", "Logs", QuickAction::OpenLogs),
            ("{}", "Scripts", QuickAction::OpenScripts),
            ("→", "SSH", QuickAction::OpenSSH),
            ("◈", "Assistant", QuickAction::OpenAI),
            ("+", "New", QuickAction::NewTerminal),
        ];

        for (icon, label, btn_action) in buttons {
            let resp = ui.add(
                egui::Button::new(
                    egui::RichText::new(format!("{} {}", icon, label))
                        .color(theme.text_secondary)
                        .font(mono.clone()),
                )
                .min_size(Vec2::new(0.0, 24.0)),
            );

            if resp.clicked() {
                action = *btn_action;
            }
        }
    });

    action
}
