use std::time::Instant;

use egui::{self, Color32, FontId, Rect, Vec2, Pos2, Sense, Stroke};
use egui::containers::panel::{Panel, CentralPanel};

use crate::modules::ai::provider::ProviderType;
use crate::modules::ai::safety::SafetyLevel;
use crate::modules::ai::{AIState, ChatRole};
use crate::modules::docker::DockerState;
use crate::modules::effects::{draw_centered_text, EffectsState};
use crate::modules::files::FileManagerState;
use crate::modules::logs::{LogState, LogSource};
use crate::modules::network::NetworkState;
use crate::modules::ssh::SSHState;
use crate::modules::system::SystemState;
use crate::modules::terminal::{TerminalState, TerminalBuffer};
use crate::modules::themes::Theme;
use crate::modules::widgets::bottom_panel::QuickAction;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidePanel {
    Files,
    Docker,
    Logs,
    SSH,
    None,
}

pub struct CyberTerm {
    pub terminal: TerminalState,
    pub system: SystemState,
    pub network: NetworkState,
    pub theme: Theme,
    pub effects: EffectsState,
    pub files: FileManagerState,
    pub docker: DockerState,
    pub logs: LogState,
    pub ssh: SSHState,
    pub ai: AIState,
    pub side_panel: SidePanel,
    pub show_left_sidebar: bool,
    pub show_right_sidebar: bool,
    pub show_bottom_panel: bool,
    pub ai_panel_open: bool,
    pub ai_settings_open: bool,
    pub jarvis_mode: bool,
    pub jarvis_zoom: f32,
    pub jarvis_leaving: bool,
    pub jarvis_transition_start: Instant,
    pub jarvis_start_zoom: f32,
    pub jarvis_target_zoom: f32,
    pub show_boot: bool,
    pub last_system_update: Instant,
    pub last_network_update: Instant,
    pub terminal_size: (u16, u16),
}

impl CyberTerm {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let theme = Theme::new();
        let mut system = SystemState::new();
        system.update();
        let mut network = NetworkState::new();
        network.update();
        let terminal = TerminalState::new(theme.terminal_fg, theme.terminal_bg);

        Self {
            terminal,
            system,
            network,
            theme: theme.clone(),
            effects: EffectsState::new(),
            files: FileManagerState::new(),
            docker: DockerState::new(),
            logs: LogState::new(),
            ssh: SSHState::new(),
            ai: AIState::new(),
            side_panel: SidePanel::None,
            show_left_sidebar: true,
            show_right_sidebar: true,
            show_bottom_panel: true,
            ai_panel_open: true,
            ai_settings_open: false,
            jarvis_mode: false,
            jarvis_zoom: 0.0,
            jarvis_leaving: false,
            jarvis_transition_start: Instant::now(),
            jarvis_start_zoom: 0.0,
            jarvis_target_zoom: 0.0,
            show_boot: true,
            last_system_update: Instant::now(),
            last_network_update: Instant::now(),
            terminal_size: (80, 24),
        }
    }

    fn update_state(&mut self) {
        if self.last_system_update.elapsed() > std::time::Duration::from_millis(1000) {
            self.system.update();
            self.last_system_update = Instant::now();
        }
        if self.last_network_update.elapsed() > std::time::Duration::from_secs(1) {
            self.network.update();
            self.last_network_update = Instant::now();
        }
        self.terminal.process_updates();
    }

    fn update_jarvis_zoom(&mut self) {
        if !self.jarvis_mode && !self.jarvis_leaving {
            self.jarvis_zoom = 0.0;
            return;
        }

        const BOOT_DURATION: f32 = 0.65;
        const LEAVE_DURATION: f32 = 0.45;
        let elapsed = self.jarvis_transition_start.elapsed().as_secs_f32();
        let duration = if self.jarvis_target_zoom >= self.jarvis_start_zoom {
            BOOT_DURATION
        } else {
            LEAVE_DURATION
        };
        let t = (elapsed / duration).clamp(0.0, 1.0);
        self.jarvis_zoom = self.jarvis_start_zoom + (self.jarvis_target_zoom - self.jarvis_start_zoom) * t;
    }

    fn start_jarvis_transition(&mut self, target: f32) {
        self.jarvis_start_zoom = self.jarvis_zoom;
        self.jarvis_target_zoom = target;
        self.jarvis_transition_start = Instant::now();
    }

    fn panel_frame(color: Color32, margin: f32, stroke: Stroke) -> egui::Frame {
        egui::Frame::new().fill(color).inner_margin(margin).stroke(stroke)
    }

    fn draw_terminal_buffer(
        painter: &egui::Painter,
        buffer: &TerminalBuffer,
        paint_rect: Rect,
        theme: &Theme,
        search_matches: &[(usize, usize)],
        cols: usize,
        rows: usize,
    ) {
        // Measure actual monospace font metrics for accurate cursor positioning
        let base_font = FontId::monospace(17.0);
        let metric_galley = painter.layout_no_wrap("M".to_owned(), base_font.clone(), Color32::WHITE);
        let char_width = metric_galley.size().x;
        let line_height = metric_galley.size().y;
        let visible_lines = buffer.lines.len().min(rows);

        for y in 0..visible_lines {
            if y >= buffer.lines.len() { continue; }
            let line = &buffer.lines[y];
            let mut job = egui::text::LayoutJob::default();
            let mut i = 0;
            while i < line.len() && i < cols {
                let cell = &line[i];
                let fg = if cell.reverse { cell.bg } else { cell.fg };
                let bg = if cell.reverse { cell.fg } else { cell.bg };
                let bold = cell.bold;
                let mut run_text = String::new();
                let mut j = i;
                while j < line.len() && j < cols {
                    let c = &line[j];
                    let c_fg = if c.reverse { c.bg } else { c.fg };
                    let c_bg = if c.reverse { c.fg } else { c.bg };
                    if c_fg == fg && c_bg == bg && c.bold == bold && c.ch != '\0' {
                        run_text.push(c.ch);
                        j += 1;
                    } else {
                        break;
                    }
                }
                let is_hl = search_matches.iter().any(|&(sy, sx)| sy == y && sx >= i && sx < j);
                let bg_c = if is_hl {
                    Color32::from_rgb(bg.r().saturating_add(60), bg.g(), bg.b().saturating_add(30))
                } else { bg };
                let font_size = if bold { 18.0 } else { 17.0 };
                job.append(&run_text, 0.0, egui::TextFormat {
                    font_id: FontId::monospace(font_size),
                    color: fg,
                    background: bg_c,
                    ..Default::default()
                });
                i = j;
            }
            let galley = painter.layout_job(job);
            let pos = Pos2::new(paint_rect.left(), paint_rect.top() + y as f32 * line_height);
            painter.galley(pos, galley, theme.fg);
        }

        if buffer.cursor_visible {
            let cx = buffer.cursor_x.min(cols);
            let cy = buffer.cursor_y.min(visible_lines.saturating_sub(1));
            // Compute the cursor's x position by measuring the actual rendered text
            // up to the cursor column, so it stays aligned even with bold text or
            // non-ASCII characters.
            let cursor_x_offset = Self::measure_cursor_offset(painter, &buffer.lines[cy], cx, char_width);
            let cursor_rect = Rect::from_min_size(
                Pos2::new(paint_rect.left() + cursor_x_offset, paint_rect.top() + cy as f32 * line_height),
                Vec2::new(char_width, line_height),
            );
            let t = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() % 1000) as f32 / 1000.0;
            let alpha = ((t * std::f32::consts::PI * 2.0).sin() * 0.5 + 0.5) * 200.0 + 55.0;
            painter.rect_filled(cursor_rect, 0.0, Color32::from_rgba_premultiplied(
                theme.terminal_cursor.r(), theme.terminal_cursor.g(), theme.terminal_cursor.b(), alpha as u8,
            ));
        }
    }

    fn measure_cursor_offset(
        painter: &egui::Painter,
        line: &[crate::modules::terminal::Cell],
        cx: usize,
        char_width: f32,
    ) -> f32 {
        let mut x = 0.0;
        let mut i = 0;
        while i < line.len() && i < cx {
            let cell = &line[i];
            if cell.ch == '\0' {
                x += char_width;
                i += 1;
                continue;
            }
            let fg = if cell.reverse { cell.bg } else { cell.fg };
            let bg = if cell.reverse { cell.fg } else { cell.bg };
            let bold = cell.bold;
            let mut run_text = String::new();
            let mut j = i;
            while j < line.len() && j < cx {
                let c = &line[j];
                if c.ch == '\0' {
                    break;
                }
                let c_fg = if c.reverse { c.bg } else { c.fg };
                let c_bg = if c.reverse { c.fg } else { c.bg };
                if c_fg == fg && c_bg == bg && c.bold == bold {
                    run_text.push(c.ch);
                    j += 1;
                } else {
                    break;
                }
            }
            let font_size = if bold { 18.0 } else { 17.0 };
            let galley = painter.layout_no_wrap(run_text, FontId::monospace(font_size), Color32::WHITE);
            x += galley.size().x;
            i = j;
        }
        x
    }
}

impl eframe::App for CyberTerm {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        ctx.set_visuals(make_visuals(&self.theme));
        self.update_state();

        if self.show_boot {
            let screen = ui.max_rect();
            let painter = ui.painter().clone();
            self.effects.update_particles(screen);
            self.effects.update_matrix_rain(screen, self.theme.accent);
            self.effects.draw_background(&painter, screen);
            self.effects.draw_matrix_rain(&painter, screen, self.theme.accent);
            self.effects.draw_particles(&painter, screen, self.theme.particle_color);
            self.effects.draw_boot_sequence(&painter, screen, &self.theme);
            self.effects.draw_scanlines(&painter, screen, self.theme.scanline_color);
            if self.effects.update_boot() { self.show_boot = false; }
            ctx.request_repaint();
            return;
        }

        let screen = ui.max_rect();
        {
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("bg")));
            self.effects.update_particles(screen);
            self.effects.draw_hex_grid(&painter, screen, self.theme.grid_color);
            self.effects.draw_scanlines(&painter, screen, self.theme.scanline_color);
            self.effects.draw_particles(&painter, screen, self.theme.particle_color);
            self.effects.draw_vignette(&painter, screen);
        }

        // JARVIS zoom animation runs every frame while the mode is active or finishing.
        self.update_jarvis_zoom();

        // Update AI state once whenever the assistant is visible (AI panel or JARVIS mode).
        if self.ai_panel_open || self.jarvis_mode {
            self.ai.update();
        }

        let top_frame = egui::Frame::new()
            .fill(self.theme.panel_bg)
            .inner_margin(4.0)
            .stroke(Stroke::new(1.0, self.theme.border_subtle));
        Panel::top("top_bar").frame(top_frame).show(ui, |ui| {
            ui.add_space(4.0);
            crate::modules::widgets::top_bar::show_top_bar(ui, &self.system, &self.network, &self.theme);
            ui.add_space(2.0);
        });

        let mut bottom_action = QuickAction::None;
        if self.show_bottom_panel {
            let bottom_frame = egui::Frame::new()
                .fill(self.theme.panel_bg)
                .inner_margin(4.0)
                .stroke(Stroke::new(1.0, self.theme.border_subtle));
            Panel::bottom("bottom_bar").frame(bottom_frame).show(ui, |ui| {
                ui.add_space(2.0);
                bottom_action = crate::modules::widgets::bottom_panel::show_bottom_panel(ui, &self.theme);
                ui.add_space(2.0);
            });
        }

        match bottom_action {
            QuickAction::OpenGit => { self.terminal.new_tab(); self.terminal.send_input("git status\n"); }
            QuickAction::OpenDocker => {
                self.side_panel = if self.side_panel == SidePanel::Docker { SidePanel::None } else { SidePanel::Docker };
                self.docker.refresh_containers();
            }
            QuickAction::OpenNotes => {
                self.terminal.new_tab();
                let p = dirs::home_dir().unwrap_or_default().join("notes.md");
                self.terminal.send_input(&format!("nano {}\n", p.display()));
            }
            QuickAction::OpenFiles => {
                self.side_panel = if self.side_panel == SidePanel::Files { SidePanel::None } else { SidePanel::Files };
            }
            QuickAction::OpenLogs => {
                self.side_panel = if self.side_panel == SidePanel::Logs { SidePanel::None } else { SidePanel::Logs };
                self.logs.refresh();
            }
            QuickAction::OpenScripts => {
                self.terminal.new_tab();
                let p = dirs::home_dir().unwrap_or_default().join("scripts");
                self.terminal.send_input(&format!("ls -la {}\n", p.display()));
            }
            QuickAction::OpenSSH => {
                self.side_panel = if self.side_panel == SidePanel::SSH { SidePanel::None } else { SidePanel::SSH };
            }
            QuickAction::OpenAI => {
                self.ai_panel_open = !self.ai_panel_open;
            }
            QuickAction::NewTerminal => { self.terminal.new_tab(); }
            QuickAction::None => {}
        }

        let sidebar_frame = |t: &Theme| -> egui::Frame {
            egui::Frame::new()
                .fill(t.panel_bg)
                .inner_margin(4.0)
                .outer_margin(0.0)
                .stroke(Stroke::new(1.0, t.border_subtle))
        };

        if self.show_left_sidebar {
            Panel::left("left").resizable(true).default_size(230.0).min_size(180.0).max_size(320.0)
                .frame(sidebar_frame(&self.theme))
                .show(ui, |ui| crate::modules::widgets::left_sidebar::show_left_sidebar(ui, &self.system, &self.theme));
        }

        if self.show_right_sidebar {
            Panel::right("right").resizable(true).default_size(240.0).min_size(190.0).max_size(360.0)
                .frame(sidebar_frame(&self.theme))
                .show(ui, |ui| {
                    if self.side_panel == SidePanel::None {
                        crate::modules::widgets::right_sidebar::show_right_sidebar(ui, &self.network, &self.theme);
                    } else {
                        self.render_side(ui);
                    }
                });
        }

        if self.ai_panel_open {
            let time = ui.input(|i| i.time) as f32;
            let pulse = (time * 2.0).sin() * 0.5 + 0.5;
            let glow_alpha = (pulse * 60.0 + 40.0) as u8;
            let glow_color = Color32::from_rgba_premultiplied(self.theme.accent.r(), self.theme.accent.g(), self.theme.accent.b(), glow_alpha);
            let ai_frame = egui::Frame::new()
                .fill(self.theme.bg_surface)
                .inner_margin(8.0)
                .stroke(Stroke::new(1.5, glow_color));
            Panel::bottom("ai_assistant")
                .resizable(true)
                .min_size(180.0)
                .max_size(500.0)
                .frame(ai_frame)
                .show(ui, |ui| self.render_ai_panel(ui));
        }

        CentralPanel::default()
            .frame(Self::panel_frame(self.theme.bg, 0.0, Stroke::NONE))
            .show(ui, |ui| self.render_terminal(ui));

        // JARVIS assistant mode is rendered on top of the normal UI. During
        // boot-up and leaving transitions the underlying UI remains visible so
        // the zoom effect can be seen.
        if self.jarvis_mode || self.jarvis_leaving {
            let zoom = self.jarvis_zoom.clamp(0.0, 1.0);
            self.render_jarvis_mode(ui, screen, zoom);
            if zoom <= 0.0 && self.jarvis_leaving {
                self.jarvis_mode = false;
                self.jarvis_leaving = false;
                self.jarvis_start_zoom = 0.0;
                self.jarvis_target_zoom = 0.0;
                self.jarvis_zoom = 0.0;
            }
        }

        self.handle_keyboard(&ctx);
        ctx.request_repaint();
    }
}

impl CyberTerm {
    fn render_terminal(&mut self, ui: &mut egui::Ui) {
        let available = ui.available_size();
        let has_search = self.terminal.active_tab()
            .and_then(|t| t.panes.get(t.active_pane))
            .is_some_and(|p| p.search_visible);                let search_h = if has_search { 36.0 } else { 0.0 };
        let term_h = available.y - 36.0 - search_h;

        ui.vertical(|ui| {
            self.render_tab_bar(ui);

            if has_search { self.render_search_bar(ui); }

            let (resp, painter) = ui.allocate_painter(Vec2::new(available.x, term_h.max(100.0)), Sense::click_and_drag());
            let pr = resp.rect;
            painter.rect_filled(pr, 0.0, self.theme.terminal_bg);

            // Measure actual monospace metrics for accurate terminal sizing
            let base_font = FontId::monospace(17.0);
            let metric_galley = painter.layout_no_wrap("M".to_owned(), base_font, Color32::WHITE);
            let char_w = metric_galley.size().x;
            let line_h = metric_galley.size().y;

            // Subtle frame lines around terminal area — glow/pulse when focused
            let t = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as f32) * 0.001;
            let pulse = (t * 2.0).sin() * 0.5 + 0.5;
            let frame_alpha = if resp.has_focus() {
                (pulse * 35.0 + 25.0) as u8
            } else {
                25u8
            };
            let frame_color = Color32::from_rgba_premultiplied(180, 180, 180, frame_alpha);
            painter.line_segment([Pos2::new(pr.left(), pr.top()), Pos2::new(pr.right(), pr.top())], Stroke::new(1.5, frame_color));
            painter.line_segment([Pos2::new(pr.left(), pr.bottom()), Pos2::new(pr.right(), pr.bottom())], Stroke::new(1.5, frame_color));

            let cols = (pr.width() / char_w) as usize;
            let rows = (pr.height() / line_h) as usize;

            if cols != self.terminal_size.0 as usize || rows != self.terminal_size.1 as usize {
                self.terminal_size = (cols.max(20) as u16, rows.max(5) as u16);
                self.terminal.resize_active_pane(self.terminal_size.0, self.terminal_size.1);
            }

            // Clone buffer data to avoid borrow conflict
            let buffer_clone = self.terminal.active_tab()
                .and_then(|t| t.panes.get(t.active_pane))
                .map(|p| p.buffer.clone());

            if let Some(buffer) = buffer_clone {
                let query = self.terminal.active_tab()
                    .and_then(|t| t.panes.get(t.active_pane))
                    .map(|p| p.search_text.clone())
                    .unwrap_or_default();
                let matches = if query.is_empty() { Vec::new() }
                else { TerminalState::search_in_buffer(&buffer, &query) };

                Self::draw_terminal_buffer(&painter, &buffer, pr, &self.theme, &matches, cols, rows);
            }

            if resp.has_focus() {
                let events: Vec<_> = ui.input(|i| i.events.clone());
                for event in &events {
                    match event {
                        egui::Event::Text(text) => { self.terminal.send_input(text); }
                        egui::Event::Key { key, modifiers, pressed, .. } => {
                            if *pressed {
                                let seq = key_to_escape_sequence(*key, *modifiers);
                                if !seq.is_empty() { self.terminal.send_input(&seq); }
                            }
                        }
                        _ => {}
                    }
                }
            }
            if resp.clicked() { resp.request_focus(); }
        });
    }

    fn render_tab_bar(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        let mono = FontId::monospace(14.5);
        ui.horizontal(|ui| {
            ui.style_mut().spacing.button_padding = Vec2::new(10.0, 5.0);
            let tab_count = self.terminal.tabs.len();
            let mut close_tab: Option<usize> = None;
            let mut new_tab = false;
            let mut switch_tab: Option<usize> = None;

            for (i, tab) in self.terminal.tabs.iter().enumerate() {
                let active = i == self.terminal.active_tab;
                let bg = if active { theme.tab_active } else { theme.tab_inactive };
                let fg = if active { theme.bg } else { theme.text_secondary };
                let label = if tab.title.len() > 16 {
                    format!("{}…", &tab.title[..15])
                } else {
                    tab.title.clone()
                };

                let btn = egui::Button::new(
                    egui::RichText::new(format!(" {} ", label))
                        .color(fg)
                        .font(mono.clone()),
                )
                .fill(bg)
                .corner_radius(egui::CornerRadius::same(3))
                .min_size(Vec2::new(0.0, 32.0));

                if ui.add(btn).clicked() {
                    switch_tab = Some(i);
                }
                if tab_count > 1 {
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("×").color(fg).font(mono.clone()),
                        ),
                    )
                    .clicked()
                {
                    close_tab = Some(i);
                }
                }
            }

            let add_btn = egui::Button::new(
                egui::RichText::new("+").color(theme.accent).font(mono.clone()),
            );
            if ui.add(add_btn).clicked() {
                new_tab = true;
            }

            if let Some(i) = switch_tab {
                self.terminal.active_tab = i;
            }
            if let Some(i) = close_tab {
                self.terminal.close_tab(i);
            }
            if new_tab {
                self.terminal.new_tab();
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // AI assistant toggle
                {
                    let ai_active = self.ai_panel_open;
                    let color = if ai_active { theme.accent } else { theme.text_secondary };
                    let bg = if ai_active {
                        Color32::from_rgba_premultiplied(
                            theme.accent.r(),
                            theme.accent.g(),
                            theme.accent.b(),
                            15,
                        )
                    } else {
                        theme.bg_card
                    };
                    let btn = egui::Button::new(
                        egui::RichText::new("◈").color(color).font(mono.clone()),
                    )
                    .fill(bg)
                    .corner_radius(egui::CornerRadius::same(3))
                    .frame(true);
                    if ui.add(btn).clicked() {
                        self.ai_panel_open = !self.ai_panel_open;
                    }
                }

                // JARVIS mode toggle (arc-reactor style)
                {
                    let active = self.jarvis_mode;
                    let jarvis_cyan = Color32::from_rgb(0, 210, 255);
                    let color = if active { jarvis_cyan } else { theme.text_secondary };
                    let t = ui.input(|i| i.time) as f32;
                    let pulse = (t * 3.0).sin() * 0.5 + 0.5;
                    let glow_alpha = if active { (pulse * 80.0 + 60.0) as u8 } else { 25 };
                    let bg = Color32::from_rgba_unmultiplied(0, 180, 220, glow_alpha);
                    let stroke_color = if active { jarvis_cyan } else { theme.border_subtle };
                    let btn = egui::Button::new(
                        egui::RichText::new("◉").color(color).font(mono.clone()).strong(),
                    )
                    .fill(bg)
                    .corner_radius(egui::CornerRadius::same(4))
                    .frame(true)
                    .stroke(Stroke::new(if active { 1.5 } else { 1.0 }, stroke_color));
                    let resp = ui.add(btn).on_hover_text("JARVIS Assistant Mode");
                    if resp.clicked() {
                        if self.jarvis_leaving {
                            // Reverse the leaving animation and boot back in.
                            self.jarvis_leaving = false;
                            self.jarvis_mode = true;
                            self.start_jarvis_transition(1.0);
                        } else if self.jarvis_mode {
                            self.jarvis_leaving = true;
                            self.start_jarvis_transition(0.0);
                        } else {
                            self.jarvis_mode = true;
                            self.jarvis_leaving = false;
                            self.jarvis_zoom = 0.0;
                            self.start_jarvis_transition(1.0);
                        }
                    }
                }

                for (icon, panel) in [
                    ("→", SidePanel::SSH),
                    ("≡", SidePanel::Logs),
                    ("⊞", SidePanel::Files),
                ] {
                    let active = self.side_panel == panel;
                    let color = if active { theme.accent } else { theme.text_secondary };
                    let bg = if active {
                        Color32::from_rgba_premultiplied(
                            theme.accent.r(),
                            theme.accent.g(),
                            theme.accent.b(),
                            15,
                        )
                    } else {
                        theme.bg_card
                    };
                    let btn = egui::Button::new(
                        egui::RichText::new(icon).color(color).font(mono.clone()),
                    )
                    .fill(bg)
                    .corner_radius(egui::CornerRadius::same(3))
                    .frame(true);
                    if ui.add(btn).clicked() {
                        self.side_panel = if active {
                            SidePanel::None
                        } else {
                            panel
                        };
                    }
                }
            });
        });
    }

    fn render_search_bar(&mut self, ui: &mut egui::Ui) {
        let theme = &self.theme.clone();
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("🔍").color(theme.accent));
            let mut text = self.terminal.active_tab_mut().and_then(|t| t.panes.get_mut(t.active_pane)).map(|p| p.search_text.clone()).unwrap_or_default();
            let resp = ui.add(egui::TextEdit::singleline(&mut text).desired_width(200.0).font(FontId::monospace(13.0)).text_color(theme.fg).hint_text("Search..."));
            if resp.changed() {
                if let Some(p) = self.terminal.active_tab_mut().and_then(|t| t.panes.get_mut(t.active_pane)) { p.search_text = text; }
            }
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) { self.terminal.toggle_search(); }
            if ui.add(egui::Button::new(egui::RichText::new("✕").color(theme.text_dim).font(FontId::monospace(13.0)))).clicked() {
                self.terminal.toggle_search();
            }
        });
    }

    fn render_side(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        let accent = theme.accent;
        let mono = FontId::monospace(14.5);

        match self.side_panel {
            SidePanel::Files => {
                ui.label(egui::RichText::new("■ FILE MANAGER").color(accent).font(mono.clone()));
                ui.add_space(4.0);
                ui.label(egui::RichText::new(&self.files.path_input).color(theme.fg).font(mono.clone()));
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(egui::RichText::new("↑").color(accent).font(mono.clone()))).clicked() { self.files.go_up(); }
                    if ui.add(egui::Button::new(egui::RichText::new("").color(accent).font(mono.clone()))).clicked() { self.files.refresh(); }
                    let h = if self.files.show_hidden { "◉" } else { "○" };
                    if ui.add(egui::Button::new(egui::RichText::new(format!("{} Hidden", h)).color(theme.text_secondary).font(mono.clone()))).clicked() { self.files.toggle_hidden(); }
                });
                let mut q = self.files.search_query.clone();
                if ui.add(egui::TextEdit::singleline(&mut q).desired_width(ui.available_width()).font(mono.clone()).text_color(theme.fg).hint_text("Filter...")).changed() {
                    self.files.search_query = q;
                }
                let entries: Vec<_> = self.files.filtered_entries().into_iter().map(|(i, e)| (i, e.clone())).collect();
                egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
                    for (orig_idx, entry) in &entries {
                        let icon = if entry.is_dir { "📁" } else { "📄" };
                        let color = if entry.is_dir { accent } else { theme.fg };
                        let nm = if entry.name.len() > 24 { format!("{}…", &entry.name[..23]) } else { entry.name.clone() };
                        if ui.add(egui::Button::new(egui::RichText::new(format!("{} {}", icon, nm)).color(color).font(mono.clone())).min_size(Vec2::new(ui.available_width(), 26.0))).clicked() {
                            self.files.selected = Some(*orig_idx);
                            if entry.is_dir { self.files.navigate_to(entry.path.clone()); } else { self.files.load_preview(); }
                        }
                    }
                });
                if let Some(ref preview) = self.files.preview_content {
                    ui.add_space(4.0); ui.separator();
                    ui.label(egui::RichText::new("PREVIEW").color(accent).font(mono.clone()));
                    let mut pv = if preview.len() > 500 { preview[..500].to_string() } else { preview.clone() };
                    ui.add(egui::TextEdit::multiline(&mut pv).font(mono.clone()).text_color(theme.text_secondary).desired_width(f32::INFINITY));
                }
            }
            SidePanel::Docker => {
                ui.label(egui::RichText::new("■ DOCKER").color(accent).font(mono.clone()));
                if !self.docker.is_available { ui.label(egui::RichText::new("Docker not available").color(theme.error).font(mono.clone())); return; }
                if ui.add(egui::Button::new(egui::RichText::new("⟳ Refresh").color(accent).font(mono.clone()))).clicked() { self.docker.refresh_containers(); }
                let containers = self.docker.containers.clone();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for c in &containers {
                        let sc = if c.state == "running" { theme.success } else { theme.text_dim };
                        ui.horizontal(|ui| { ui.label(egui::RichText::new("●").color(sc).font(mono.clone())); ui.label(egui::RichText::new(&c.name).color(theme.fg).font(mono.clone())); });
                        ui.label(egui::RichText::new(format!("  {} | {}", c.image, c.status)).color(theme.text_secondary).font(mono.clone()));
                        let id = c.id.clone();
                        let running = c.state == "running";
                        ui.horizontal(|ui| {
                            if running {
                                if ui.add(egui::Button::new(egui::RichText::new("stop").color(theme.error).font(mono.clone()))).clicked() { self.docker.stop_container(&id); }
                                if ui.add(egui::Button::new(egui::RichText::new("restart").color(theme.warning).font(mono.clone()))).clicked() { self.docker.restart_container(&id); }
                            } else {
                                if ui.add(egui::Button::new(egui::RichText::new("start").color(theme.success).font(mono.clone()))).clicked() { self.docker.start_container(&id); }
                                if ui.add(egui::Button::new(egui::RichText::new("rm").color(theme.error).font(mono.clone()))).clicked() { self.docker.remove_container(&id); }
                            }
                        });
                        ui.add_space(4.0);
                    }
                });
            }
            SidePanel::Logs => {
                ui.label(egui::RichText::new("■ LOG VIEWER").color(accent).font(mono.clone()));
                ui.horizontal(|ui| {
                    let is_j = self.logs.source == LogSource::Journalctl;
                    if ui.add(egui::Button::new(egui::RichText::new("Journal").color(if is_j { accent } else { theme.text_dim }).font(mono.clone()))).clicked() { self.logs.set_source(LogSource::Journalctl); }
                    let is_d = self.logs.source == LogSource::Dmesg;
                    if ui.add(egui::Button::new(egui::RichText::new("dmesg").color(if is_d { accent } else { theme.text_dim }).font(mono.clone()))).clicked() { self.logs.set_source(LogSource::Dmesg); }
                    if ui.add(egui::Button::new(egui::RichText::new("⟳").color(accent).font(mono.clone()))).clicked() { self.logs.refresh(); }
                });
                let mut f = self.logs.filter_text.clone();
                if ui.add(egui::TextEdit::singleline(&mut f).desired_width(ui.available_width()).font(mono.clone()).text_color(theme.fg).hint_text("Filter...")).changed() { self.logs.filter_text = f; }
                let entries = self.logs.filtered_entries();
                egui::ScrollArea::vertical().max_height(500.0).stick_to_bottom(true).show(ui, |ui| {
                    for e in entries.iter().rev().take(200) {
                        let c = match e.level.as_str() { "ERROR" | "CRIT" => theme.error, "WARN" => theme.warning, _ => theme.text_secondary };
                        ui.label(egui::RichText::new(format!("[{}] {}", e.level, e.message)).color(c).font(mono.clone()));
                    }
                });
            }
            SidePanel::SSH => {
                ui.label(egui::RichText::new("■ SSH MANAGER").color(accent).font(mono.clone()));
                if ui.add(egui::Button::new(egui::RichText::new("+ Add Host").color(accent).font(mono.clone()))).clicked() { self.ssh.show_add_dialog = true; }
                if self.ssh.show_add_dialog {
                    ui.add(egui::TextEdit::singleline(&mut self.ssh.new_host_name).font(mono.clone()).text_color(theme.fg).hint_text("Name"));
                    ui.add(egui::TextEdit::singleline(&mut self.ssh.new_host_addr).font(mono.clone()).text_color(theme.fg).hint_text("Host/IP"));
                    ui.add(egui::TextEdit::singleline(&mut self.ssh.new_host_port).font(mono.clone()).text_color(theme.fg).hint_text("Port"));
                    ui.add(egui::TextEdit::singleline(&mut self.ssh.new_host_user).font(mono.clone()).text_color(theme.fg).hint_text("User"));
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(egui::RichText::new("Save").color(theme.success).font(mono.clone()))).clicked() { self.ssh.add_host(); }
                        if ui.add(egui::Button::new(egui::RichText::new("Cancel").color(theme.error).font(mono.clone()))).clicked() { self.ssh.show_add_dialog = false; }
                    });
                }
                let hosts = self.ssh.hosts.clone();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (i, h) in hosts.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("→").color(accent).font(mono.clone()));
                            ui.label(egui::RichText::new(&h.name).color(theme.fg).font(mono.clone()));
                            ui.label(egui::RichText::new(format!("{}@{}:{}", h.user, h.host, h.port)).color(theme.text_secondary).font(mono.clone()));
                        });
                        ui.horizontal(|ui| {
                            if ui.add(egui::Button::new(egui::RichText::new("connect").color(theme.success).font(mono.clone()))).clicked() {
                                if let Some(cmd) = self.ssh.get_connect_command(i) { self.terminal.new_tab(); self.terminal.send_input(&format!("{}\n", cmd)); }
                            }
                            if ui.add(egui::Button::new(egui::RichText::new("rm").color(theme.error).font(mono.clone()))).clicked() { self.ssh.remove_host(i); }
                        });
                    }
                });
            }
            SidePanel::None => {}
        }
    }

    fn handle_keyboard(&mut self, ctx: &egui::Context) {
        ctx.input(|i| {
            if i.modifiers.ctrl && i.key_pressed(egui::Key::T) { self.terminal.new_tab(); }
            if i.modifiers.ctrl && i.key_pressed(egui::Key::W) { let t = self.terminal.active_tab; self.terminal.close_tab(t); }
            if i.modifiers.ctrl && i.key_pressed(egui::Key::Tab) { self.terminal.active_tab = (self.terminal.active_tab + 1) % self.terminal.tabs.len().max(1); }
            if i.modifiers.ctrl && i.key_pressed(egui::Key::F) { self.terminal.toggle_search(); }
            if i.modifiers.ctrl && i.key_pressed(egui::Key::L) { self.show_left_sidebar = !self.show_left_sidebar; }
            if i.modifiers.ctrl && i.key_pressed(egui::Key::R) { self.show_right_sidebar = !self.show_right_sidebar; }
            if self.jarvis_mode && !self.jarvis_leaving && !i.modifiers.ctrl && !i.modifiers.alt && !i.modifiers.shift && i.key_pressed(egui::Key::Escape) {
                self.jarvis_leaving = true;
                self.start_jarvis_transition(0.0);
            }
        });
    }

    fn render_ai_panel(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        let accent = theme.accent;
        let mono = FontId::monospace(13.5);
        let mono_sm = FontId::monospace(12.0);

        // Settings modal
        if self.ai_settings_open {
            self.render_ai_settings(ui);
        }

        ui.vertical(|ui| {
            // Header
            ui.horizontal(|ui| {
                let persona_name = self.ai.persona_name.clone();
                let time = ui.input(|i| i.time) as f32;
                let pulse = (time * 2.5).sin() * 0.5 + 0.5;
                let glow_alpha = (pulse * 180.0 + 75.0) as u8;
                let glow_color = Color32::from_rgba_premultiplied(accent.r(), accent.g(), accent.b(), glow_alpha);
                ui.label(egui::RichText::new("●").color(glow_color).font(mono.clone()).strong());
                ui.label(egui::RichText::new(format!("◈ {} ASSISTANT", persona_name.to_uppercase())).color(accent).font(mono.clone()).strong());

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // Close panel
                    if ui.add(egui::Button::new(egui::RichText::new("×").color(theme.text_dim).font(mono.clone()))).clicked() {
                        self.ai_panel_open = false;
                    }

                    // Settings gear
                    if ui.add(egui::Button::new(egui::RichText::new("⚙").color(theme.text_secondary).font(mono_sm.clone()))).clicked() {
                        self.ai_settings_open = true;
                    }

                    if ui.add(egui::Button::new(egui::RichText::new("Clear").color(theme.text_secondary).font(mono_sm.clone()))).clicked() {
                        self.ai.clear_conversation();
                    }

                    // Model selector
                    let models = self.ai.available_models.clone();
                    egui::ComboBox::from_id_salt("ai_model_bottom")
                        .selected_text(egui::RichText::new(&self.ai.selected_model).font(mono_sm.clone()).color(theme.fg))
                        .show_ui(ui, |ui| {
                            for m in &models {
                                ui.selectable_value(&mut self.ai.selected_model, m.clone(), egui::RichText::new(m).font(mono_sm.clone()));
                            }
                        });

                    if !self.ai.is_available {
                        ui.label(egui::RichText::new("AI offline").color(theme.error).font(mono_sm.clone()));
                    } else {
                        ui.label(egui::RichText::new("●").color(theme.success).font(mono_sm.clone()));
                    }
                });
            });

            ui.add_space(4.0);

            // Tool status indicator
            if let Some(status) = &self.ai.current_tool_status {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("⚙").color(theme.warning).font(mono_sm.clone()));
                    ui.label(egui::RichText::new(status).color(theme.warning).font(mono_sm.clone()).italics());
                });
                ui.add_space(2.0);
            }

            // Chat history
            let is_generating = self.ai.is_generating;
            egui::ScrollArea::vertical()
                .id_salt("ai_chat_scroll")
                .stick_to_bottom(true)
                .max_height(ui.available_height() - 80.0)
                .show(ui, |ui| {
                    let message_count = self.ai.messages.len();
                    for idx in 0..message_count {
                        let msg = &self.ai.messages[idx];
                        match msg.role {
                            ChatRole::User => {
                                let frame = egui::Frame::new()
                                    .fill(Color32::from_rgba_premultiplied(accent.r(), accent.g(), accent.b(), 20))
                                    .corner_radius(egui::CornerRadius::same(4))
                                    .inner_margin(6.0);
                                frame.show(ui, |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(egui::RichText::new("you: ").color(accent).font(mono_sm.clone()).strong());
                                        ui.label(egui::RichText::new(&msg.content).color(theme.fg).font(mono_sm.clone()));
                                    });
                                });
                            }
                            ChatRole::Assistant => {
                                let frame = egui::Frame::new()
                                    .fill(Color32::TRANSPARENT)
                                    .corner_radius(egui::CornerRadius::same(4))
                                    .inner_margin(6.0);
                                frame.show(ui, |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(egui::RichText::new("◈ ").color(accent).font(mono_sm.clone()).strong());
                                        ui.label(egui::RichText::new(&msg.content).color(theme.text_bright).font(mono_sm.clone()));
                                    });

                                    // Extract and offer any bash code block
                                    if let Some(cmd) = crate::modules::ai::extract_code_block(&msg.content) {
                                        ui.horizontal(|ui| {
                                            if ui.add(egui::Button::new(egui::RichText::new(" Terminal").color(theme.accent).font(mono_sm.clone()))).clicked() {
                                                self.terminal.send_input(&cmd);
                                                self.terminal.send_input("\n");
                                            }
                                            if ui.add(egui::Button::new(egui::RichText::new("Copy").color(theme.text_secondary).font(mono_sm.clone()))).clicked() {
                                                ui.copy_text(cmd);
                                            }
                                        });
                                    }
                                });
                            }
                            ChatRole::Tool => {
                                let tool_name = self.ai.messages[idx].name.clone().unwrap_or_else(|| "tool".into());
                                let collapsed = self.ai.messages[idx].collapsed;
                                let tool_content = self.ai.messages[idx].content.clone();
                                let frame = egui::Frame::new()
                                    .fill(Color32::from_rgba_premultiplied(theme.warning.r(), theme.warning.g(), theme.warning.b(), 15))
                                    .corner_radius(egui::CornerRadius::same(4))
                                    .inner_margin(6.0);
                                frame.show(ui, |ui| {
                                    let header = format!("{} Tool result: {}", if collapsed { "▶" } else { "▼" }, tool_name);
                                    if ui.add(egui::Button::new(
                                        egui::RichText::new(&header).color(theme.warning).font(mono_sm.clone()).strong()
                                    ).frame(false)).clicked() {
                                        self.ai.messages[idx].collapsed = !collapsed;
                                    }
                                    if !collapsed {
                                        let mut display = tool_content.clone();
                                        ui.add(egui::TextEdit::multiline(&mut display)
                                            .font(mono_sm.clone())
                                            .text_color(theme.text_secondary)
                                            .desired_width(f32::INFINITY));
                                        ui.horizontal(|ui| {
                                            if ui.add(egui::Button::new(egui::RichText::new("Copy").color(theme.text_secondary).font(mono_sm.clone()))).clicked() {
                                                ui.copy_text(tool_content);
                                            }
                                        });
                                    }
                                });
                            }
                        }
                        ui.add_space(6.0);
                    }

                    if is_generating && self.ai.messages.last().map_or(false, |m| m.role == ChatRole::Assistant && m.content.is_empty()) {
                        let time = ui.input(|i| i.time) as f32;
                        let phase = ((time * 4.0) % 3.0) as usize;
                        let dots = match phase {
                            0 => ".  ",
                            1 => ".. ",
                            _ => "...",
                        };
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("◈").color(accent).font(mono_sm.clone()).strong());
                            ui.label(egui::RichText::new(format!("thinking{}", dots)).color(theme.text_dim).font(mono_sm.clone()).italics());
                        });
                    }
                });

            ui.add_space(4.0);

            // Quick actions
            ui.horizontal(|ui| {
                let context = self.terminal.active_pane_text(60);
                let btn = egui::Button::new(egui::RichText::new("Explain output").color(theme.text_secondary).font(mono_sm.clone()));
                if ui.add(btn).clicked() && !self.ai.is_generating {
                    let ctx = context.clone();
                    self.ai.explain_output(&ctx);
                }

                let btn = egui::Button::new(egui::RichText::new("Generate cmd").color(theme.text_secondary).font(mono_sm.clone()));
                if ui.add(btn).clicked() && !self.ai.is_generating {
                    let desc = self.ai.input_text.trim().to_string();
                    if desc.is_empty() {
                        self.ai.generate_command("based on the terminal context");
                    } else {
                        self.ai.generate_command(&desc);
                    }
                }

                let btn = egui::Button::new(egui::RichText::new("Summarize").color(theme.text_secondary).font(mono_sm.clone()));
                if ui.add(btn).clicked() && !self.ai.is_generating {
                    let ctx = context.clone();
                    self.ai.summarize_output(&ctx);
                }
            });

            // Input area
            ui.horizontal(|ui| {
                let available_width = ui.available_width();
                let input_width = (available_width - 86.0).max(200.0);
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.ai.input_text)
                        .desired_width(input_width)
                        .font(mono.clone())
                        .text_color(theme.fg)
                        .hint_text("Ask the assistant… (Ctrl+Enter to send)")
                        .margin(egui::Vec2::new(6.0, 6.0))
                );

                // Neon glow around the input when focused
                if resp.has_focus() {
                    let time = ui.input(|i| i.time) as f32;
                    let pulse = (time * 3.0).sin() * 0.5 + 0.5;
                    let glow_alpha = (pulse * 80.0 + 100.0) as u8;
                    ui.painter().rect_stroke(
                        resp.rect,
                        4.0,
                        Stroke::new(1.5, Color32::from_rgba_premultiplied(accent.r(), accent.g(), accent.b(), glow_alpha)),
                        egui::StrokeKind::Outside,
                    );
                }

                if resp.changed() {
                    // input_text updated in-place
                }

                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && i.modifiers.ctrl) {
                    self.submit_ai_prompt();
                }

                let send_btn = egui::Button::new(egui::RichText::new("Send").color(theme.bg).font(mono.clone())).fill(accent).min_size(Vec2::new(60.0, 28.0));
                if ui.add(send_btn).clicked() {
                    self.submit_ai_prompt();
                }

                if self.ai.is_generating {
                    if ui.add(egui::Button::new(egui::RichText::new("Stop").color(theme.error).font(mono_sm.clone()))).clicked() {
                        self.ai.cancel_generation();
                    }
                }
            });
        });
    }

    fn render_ai_settings(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        let accent = theme.accent;
        let mono = FontId::monospace(13.5);
        let mono_sm = FontId::monospace(12.0);

        egui::Window::new("AI Settings")
            .collapsible(false)
            .resizable(false)
            .default_size([420.0, 360.0])
            .show(ui.ctx(), |ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("Provider").color(accent).font(mono.clone()).strong());
                    ui.horizontal(|ui| {
                        let mut is_ollama = self.ai.provider_type == ProviderType::Ollama;
                        let mut is_openai = self.ai.provider_type == ProviderType::OpenAi;
                        if ui.add(egui::Checkbox::new(&mut is_ollama, "Ollama")).clicked() {
                            self.ai.provider_type = ProviderType::Ollama;
                            self.ai.check_availability_async();
                        }
                        if ui.add(egui::Checkbox::new(&mut is_openai, "OpenAI")).clicked() {
                            self.ai.provider_type = ProviderType::OpenAi;
                        }
                    });

                    ui.add_space(8.0);

                    ui.label(egui::RichText::new("Model").color(accent).font(mono.clone()).strong());
                    ui.add(egui::TextEdit::singleline(&mut self.ai.selected_model).font(mono.clone()).text_color(theme.fg));

                    if self.ai.provider_type == ProviderType::Ollama {
                        ui.label(egui::RichText::new("Ollama URL").color(accent).font(mono.clone()).strong());
                        ui.add(egui::TextEdit::singleline(&mut self.ai.ollama_url).font(mono.clone()).text_color(theme.fg));
                    }

                    if self.ai.provider_type == ProviderType::OpenAi {
                        ui.label(egui::RichText::new("OpenAI API Key").color(accent).font(mono.clone()).strong());
                        ui.add(egui::TextEdit::singleline(&mut self.ai.openai_api_key).font(mono.clone()).text_color(theme.fg).password(true));
                        ui.label(egui::RichText::new("Base URL (optional)").color(accent).font(mono.clone()).strong());
                        ui.add(egui::TextEdit::singleline(&mut self.ai.openai_base_url).font(mono.clone()).text_color(theme.fg));
                    }

                    ui.add_space(8.0);

                    ui.label(egui::RichText::new("Persona Name").color(accent).font(mono.clone()).strong());
                    ui.add(egui::TextEdit::singleline(&mut self.ai.persona_name).font(mono.clone()).text_color(theme.fg));

                    ui.label(egui::RichText::new("Safety Level").color(accent).font(mono.clone()).strong());
                    egui::ComboBox::from_id_salt("ai_safety_level")
                        .selected_text(egui::RichText::new(self.ai.safety_level.as_str()).font(mono_sm.clone()).color(theme.fg))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.ai.safety_level, SafetyLevel::Autonomous, "autonomous");
                            ui.selectable_value(&mut self.ai.safety_level, SafetyLevel::Standard, "standard");
                            ui.selectable_value(&mut self.ai.safety_level, SafetyLevel::Strict, "strict");
                        });

                    ui.add_space(8.0);

                    ui.checkbox(&mut self.ai.enable_proactive, "Enable proactive monitoring");

                    ui.add_space(12.0);

                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(egui::RichText::new("Save & Close").color(theme.bg).font(mono.clone())).fill(accent)).clicked() {
                            self.ai.check_availability_async();
                            self.ai_settings_open = false;
                        }
                        if ui.add(egui::Button::new(egui::RichText::new("Cancel").color(theme.text_secondary).font(mono.clone()))).clicked() {
                            self.ai_settings_open = false;
                        }
                    });
                });
            });
    }

    fn submit_ai_prompt(&mut self) {
        let text = self.ai.input_text.trim();
        if text.is_empty() || self.ai.is_generating {
            return;
        }
        let prompt = text.to_string();
        self.ai.ask(&prompt);
        self.ai.input_text.clear();
    }

    fn render_jarvis_mode(&mut self, ui: &mut egui::Ui, rect: Rect, zoom: f32) {
        // update_state() and ai.update() are handled in ui().

        let ctx = ui.ctx().clone();
        let theme = self.theme.clone();
        // JARVIS palette: cyan/blue glow on near-black.
        let jarvis_cyan = Color32::from_rgb(0, 210, 255);
        let jarvis_blue = Color32::from_rgb(0, 120, 255);
        let mono = FontId::monospace(14.0);
        let mono_sm = FontId::monospace(12.0);
        let time = ui.input(|i| i.time) as f32;

        // Eased zoom values. Boot-up uses an ease-out-back for a punchy deploy;
        // leaving eases in for a smooth collapse.
        let visual_zoom = if self.jarvis_leaving {
            ease_in(zoom)
        } else {
            ease_out_back(zoom)
        };
        let center = rect.center();

        let painter = ui.painter().clone();

        // Dark translucent backdrop covers the whole screen and fades with zoom.
        let bg_alpha = (visual_zoom * 245.0).min(245.0) as u8;
        painter.rect_filled(rect, 0.0, Color32::from_rgba_premultiplied(0, 0, 0, bg_alpha));

        // Update animation timers
        self.effects.update_jarvis_animation();

        // Central holographic HUD — scales from a point at the center.
        let hud_size = Vec2::new(rect.width().min(rect.height()) * 0.55, rect.height() * 0.55) * visual_zoom.max(0.01);
        let hud_rect = Rect::from_center_size(center, hud_size);
        self.effects.draw_jarvis_hud(&painter, hud_rect, time, self.ai.stream_activity);

        // Title/status above core, sliding in from the center.
        let title_target = Pos2::new(rect.center().x, rect.top() + 60.0);
        let title_pos = center + (title_target - center) * visual_zoom;
        let title_alpha = smoothstep(visual_zoom, 0.25, 0.65) as u8;
        let title_color = with_alpha(jarvis_cyan, title_alpha);
        draw_centered_text(&painter, "J.A.R.V.I.S.", title_pos.x, title_pos.y, (26.0 * visual_zoom).max(1.0), title_color);
        let status = if self.ai.is_generating { "PROCESSING..." } else { "ONLINE" };
        let status_target = Pos2::new(rect.center().x, rect.top() + 92.0);
        let status_pos = center + (status_target - center) * visual_zoom;
        let status_color = with_alpha(jarvis_blue, title_alpha);
        draw_centered_text(&painter, status, status_pos.x, status_pos.y, (14.0 * visual_zoom).max(1.0), status_color);

        // UI panels fade in once the HUD has mostly deployed.
        let panel_alpha = smoothstep(visual_zoom, 0.55, 0.9);

        // Top-right exit button
        let exit_target = Pos2::new(rect.right() - 10.0, rect.top() + 10.0);
        let exit_pos = center + (exit_target - center) * visual_zoom;
        if panel_alpha > 0.0 {
            egui::Area::new(egui::Id::new("jarvis_exit"))
                .fixed_pos(exit_pos)
                .show(ui.ctx(), |ui| {
                    let btn = egui::Button::new(egui::RichText::new("Exit [Esc]").color(theme.error).font(mono_sm.clone()));
                    if ui.add(btn).clicked() {
                        self.jarvis_leaving = true;
                        self.start_jarvis_transition(0.0);
                    }
                });
        }

        // Conversation panel on the left
        let chat_width = (rect.width() * 0.35).min(420.0);
        let chat_target = rect.left_top() + Vec2::new(20.0, 100.0);
        let chat_pos = center + (chat_target - center) * visual_zoom;
        let chat_bg_alpha = (panel_alpha * 160.0) as u8;
        let chat_stroke_alpha = (panel_alpha * 255.0) as u8;
        egui::Area::new(egui::Id::new("jarvis_chat"))
            .fixed_pos(chat_pos)
            .show(ui.ctx(), |ui| {
                let frame = egui::Frame::new()
                    .fill(Color32::from_rgba_premultiplied(0, 0, 0, chat_bg_alpha))
                    .stroke(Stroke::new(1.0, with_alpha(jarvis_cyan, chat_stroke_alpha)))
                    .corner_radius(egui::CornerRadius::same(4))
                    .inner_margin(8.0);
                frame.show(ui, |ui| {
                    ui.set_min_size(Vec2::new(chat_width, rect.height() - 180.0));
                    ui.vertical(|ui| {
                        let chat_cyan = with_alpha(jarvis_cyan, (panel_alpha * 255.0) as u8);
                        ui.label(egui::RichText::new("◈ CONVERSATION").color(chat_cyan).font(mono.clone()).strong());
                        ui.add_space(6.0);
                        egui::ScrollArea::vertical().stick_to_bottom(true).max_height(ui.available_height() - 8.0).show(ui, |ui| {
                            for msg in &self.ai.messages {
                                match msg.role {
                                ChatRole::User => {
                                    let chat_fg = with_alpha(theme.fg, (panel_alpha * 255.0) as u8);
                                    ui.add(egui::Label::new(egui::RichText::new(format!("> {}", msg.content)).color(chat_fg).font(mono_sm.clone())).wrap());
                                }
                                ChatRole::Assistant => {
                                    let chat_cyan = with_alpha(jarvis_cyan, (panel_alpha * 255.0) as u8);
                                    ui.add(egui::Label::new(egui::RichText::new(format!("◈ {}", msg.content)).color(chat_cyan).font(mono_sm.clone())).wrap());
                                }
                                ChatRole::Tool => {
                                    let chat_warning = with_alpha(theme.warning, (panel_alpha * 255.0) as u8);
                                    let name = msg.name.as_deref().unwrap_or("tool");
                                    ui.add(egui::Label::new(egui::RichText::new(format!("[{}] {}", name, msg.content)).color(chat_warning).font(mono_sm.clone())).wrap());
                                }
                                }
                                ui.add_space(4.0);
                            }
                            if self.ai.is_generating && self.ai.messages.last().map_or(false, |m| m.role == ChatRole::Assistant && m.content.is_empty()) {
                                let chat_cyan = with_alpha(jarvis_cyan, (panel_alpha * 255.0) as u8);
                                ui.add(egui::Label::new(egui::RichText::new(" ...").color(chat_cyan).font(mono_sm.clone()).italics()).wrap());
                            }
                        });
                    });
                });
            });

        // Input at bottom center — only show once the panels have mostly faded in.
        if panel_alpha > 0.5 {
        let input_target = rect.center_bottom() + Vec2::new(0.0, -60.0);
        let input_pos = center + (input_target - center) * visual_zoom;
        let input_alpha = (panel_alpha * 255.0) as u8;
        let input_cyan = with_alpha(jarvis_cyan, input_alpha);
        egui::Area::new(egui::Id::new("jarvis_input"))
            .fixed_pos(input_pos)
            .show(ui.ctx(), |ui| {
                ui.horizontal(|ui| {
                    let input_width = (rect.width() * 0.5).min(600.0) - 90.0;
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.ai.input_text)
                            .desired_width(input_width)
                            .font(mono.clone())
                            .text_color(theme.fg)
                            .hint_text("Speak to JARVIS… (Enter to send)")
                            .margin(egui::Vec2::new(8.0, 8.0))
                    );
                    let enter_pressed = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if enter_pressed && (resp.has_focus() || resp.lost_focus()) {
                        self.submit_ai_prompt();
                    }
                    let send_btn = egui::Button::new(egui::RichText::new("Send").color(Color32::BLACK).font(mono.clone())).fill(input_cyan).min_size(Vec2::new(70.0, 32.0));
                    if ui.add(send_btn).clicked() {
                        self.submit_ai_prompt();
                    }
                    if self.ai.is_generating {
                        if ui.add(egui::Button::new(egui::RichText::new("Stop").color(theme.error).font(mono_sm.clone()))).clicked() {
                            self.ai.cancel_generation();
                        }
                    }
                });
            });
        }

        ctx.request_repaint();
    }
}

fn ease_out_back(t: f32) -> f32 {
    // Back-out easing: overshoots slightly before settling (t in [0,1]).
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

fn ease_in(t: f32) -> f32 {
    t * t
}

fn smoothstep(t: f32, edge0: f32, edge1: f32) -> f32 {
    if edge1 <= edge0 { return if t >= edge0 { 1.0 } else { 0.0 }; }
    let x = ((t - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_premultiplied(color.r(), color.g(), color.b(), alpha)
}

fn make_visuals(theme: &Theme) -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    v.panel_fill = theme.panel_bg;
    v.window_fill = theme.bg;
    v.faint_bg_color = theme.bg_surface;
    v.extreme_bg_color = theme.bg;

    // Non-interactive surfaces (labels, separators, etc.)
    v.widgets.noninteractive.bg_fill = theme.bg_surface;
    v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.5, theme.text_secondary);
    v.widgets.noninteractive.corner_radius = egui::CornerRadius::same(3);

    // Inactive buttons / clickable widgets — visible box with border
    v.widgets.inactive.bg_fill = theme.bg_card;
    v.widgets.inactive.weak_bg_fill = theme.bg_card;
    v.widgets.inactive.fg_stroke = egui::Stroke::new(1.5, theme.text_secondary);
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, theme.border_default);
    v.widgets.inactive.corner_radius = egui::CornerRadius::same(4);

    // Hovered buttons
    v.widgets.hovered.bg_fill = Color32::from_rgba_premultiplied(
        theme.accent.r(),
        theme.accent.g(),
        theme.accent.b(),
        35,
    );
    v.widgets.hovered.weak_bg_fill = v.widgets.hovered.bg_fill;
    v.widgets.hovered.fg_stroke = egui::Stroke::new(1.5, theme.accent);
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, theme.accent);
    v.widgets.hovered.corner_radius = egui::CornerRadius::same(4);

    // Active / pressed buttons
    v.widgets.active.bg_fill = Color32::from_rgba_premultiplied(
        theme.accent.r(),
        theme.accent.g(),
        theme.accent.b(),
        55,
    );
    v.widgets.active.weak_bg_fill = v.widgets.active.bg_fill;
    v.widgets.active.fg_stroke = egui::Stroke::new(1.5, theme.accent);
    v.widgets.active.bg_stroke = egui::Stroke::new(1.0, theme.accent);
    v.widgets.active.corner_radius = egui::CornerRadius::same(4);

    v.selection.bg_fill = Color32::from_rgba_premultiplied(180, 180, 180, 55);
    v.selection.stroke = egui::Stroke::new(1.5, Color32::from_rgb(200, 200, 200));
    v
}

fn key_to_escape_sequence(key: egui::Key, m: egui::Modifiers) -> String {
    if m.ctrl && !m.alt && !m.shift {
        match key {
            egui::Key::A => "\x01".into(), egui::Key::B => "\x02".into(), egui::Key::C => "\x03".into(),
            egui::Key::D => "\x04".into(), egui::Key::E => "\x05".into(), egui::Key::F => "\x06".into(),
            egui::Key::G => "\x07".into(), egui::Key::H => "\x08".into(), egui::Key::I => "\x09".into(),
            egui::Key::J => "\x0a".into(), egui::Key::K => "\x0b".into(), egui::Key::L => "\x0c".into(),
            egui::Key::M => "\x0d".into(), egui::Key::N => "\x0e".into(), egui::Key::O => "\x0f".into(),
            egui::Key::P => "\x10".into(), egui::Key::Q => "\x11".into(), egui::Key::R => "\x12".into(),
            egui::Key::S => "\x13".into(), egui::Key::T => "\x14".into(), egui::Key::U => "\x15".into(),
            egui::Key::V => "\x16".into(), egui::Key::W => "\x17".into(), egui::Key::X => "\x18".into(),
            egui::Key::Y => "\x19".into(), egui::Key::Z => "\x1a".into(),
            _ => String::new(),
        }
    } else {
        match key {
            egui::Key::ArrowUp => "\x1b[A".into(), egui::Key::ArrowDown => "\x1b[B".into(),
            egui::Key::ArrowRight => "\x1b[C".into(), egui::Key::ArrowLeft => "\x1b[D".into(),
            egui::Key::Home => "\x1b[H".into(), egui::Key::End => "\x1b[F".into(),
            egui::Key::Insert => "\x1b[2~".into(), egui::Key::Delete => "\x1b[3~".into(),
            egui::Key::PageUp => "\x1b[5~".into(), egui::Key::PageDown => "\x1b[6~".into(),
            egui::Key::Enter => "\r".into(), egui::Key::Backspace => "\x7f".into(),
            egui::Key::Tab => "\t".into(), egui::Key::Escape => "\x1b".into(),
            _ => String::new(),
        }
    }
}
