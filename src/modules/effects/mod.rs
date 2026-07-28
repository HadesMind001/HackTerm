use egui::{self, Color32, FontId, Pos2, Rect, Stroke, Vec2};
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub alpha: f32,
    pub size: f32,
    pub life: f32,
    pub max_life: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BootPhase {
    PowerOn,
    Post,
    Bios,
    Kernel,
    Memory,
    Storage,
    Network,
    Security,
    Services,
    Ready,
    Done,
}

#[derive(Debug, Clone)]
struct BootLine {
    text: String,
    color: Color32,
    reveal: f32,
    y_offset: f32,
}

impl BootLine {
    fn new(text: impl Into<String>, color: Color32) -> Self {
        Self { text: text.into(), color, reveal: 0.0, y_offset: 20.0 }
    }
}

pub struct EffectsState {
    pub particles: Vec<Particle>,
    pub boot_phase: BootPhase,
    pub boot_start: Instant,
    pub boot_progress: f32,
    boot_logs: Vec<BootLine>,

    ring_angle: f32,
    ring_angle2: f32,
    core_pulse: f32,
    orbit_angle: f32,
    last_update: Option<Instant>,
    jarvis_last_update: Option<Instant>,
    pub scan_offset: f32,
    pub scanline_opacity: f32,
    pub show_grid: bool,
    pub show_scanlines: bool,
    pub show_particles: bool,
    pub show_matrix_rain: bool,
    pub matrix_rain: Vec<MatrixDrop>,
    pub blink_on: bool,
    pub blink_timer: f32,
}

#[derive(Debug, Clone)]
pub struct MatrixDrop {
    x: f32,
    y: f32,
    speed: f32,
    chars: Vec<char>,
    head_color: Color32,
    tail_color: Color32,
}

impl EffectsState {
    pub fn new() -> Self {
        let mut state = Self {
            particles: Vec::new(),
            boot_phase: BootPhase::PowerOn,
            boot_start: Instant::now(),
            boot_progress: 0.0,
            boot_logs: Vec::new(),

            ring_angle: 0.0,
            ring_angle2: 0.0,
            core_pulse: 0.0,
            orbit_angle: 0.0,
            last_update: None,
            jarvis_last_update: None,
            scan_offset: 0.0,
            scanline_opacity: 0.04,
            show_grid: false,
            show_scanlines: true,
            show_particles: true,
            show_matrix_rain: false,
            matrix_rain: Vec::new(),
            blink_on: true,
            blink_timer: 0.0,
        };
        state.seed_boot_logs();
        state
    }

    pub fn boot_elapsed_ms(&self) -> f32 {
        self.boot_start.elapsed().as_secs_f32() * 1000.0
    }

    fn seed_boot_logs(&mut self) {
        self.boot_logs.push(BootLine::new("POWER: BIOS revision 2.14.1263-cyber".to_string(), Color32::from_rgb(120, 120, 120)));
    }

    fn push_log(&mut self, text: impl Into<String>, color: Color32) {
        let text = text.into();
        if self.boot_logs.last().map_or(true, |l| l.text != text) {
            self.boot_logs.push(BootLine::new(text, color));
        }
    }

    pub fn update_boot(&mut self) -> bool {
        if self.boot_phase == BootPhase::Done {
            return true;
        }

        // Use real frame delta for smooth animation, clamped to avoid huge jumps.
        let now = Instant::now();
        let dt = self
            .last_update
            .map(|last| now.duration_since(last).as_secs_f32().min(0.1))
            .unwrap_or(0.016);
        self.last_update = Some(now);

        self.update_boot_timers(dt);
        let elapsed = self.boot_elapsed_ms();

        let total_boot_time = 10500.0;
        self.boot_progress = (elapsed / total_boot_time).min(1.0);

        let phase_durations: [(BootPhase, f32); 11] = [
            (BootPhase::PowerOn, 0.0),
            (BootPhase::Post, 400.0),
            (BootPhase::Bios, 1100.0),
            (BootPhase::Kernel, 2200.0),
            (BootPhase::Memory, 3600.0),
            (BootPhase::Storage, 4800.0),
            (BootPhase::Network, 6000.0),
            (BootPhase::Security, 7200.0),
            (BootPhase::Services, 8400.0),
            (BootPhase::Ready, 9500.0),
            (BootPhase::Done, 10500.0),
        ];

        let new_phase = phase_durations
            .iter()
            .rev()
            .find(|(_, start)| elapsed >= *start)
            .map(|(phase, _)| phase.clone())
            .unwrap_or(BootPhase::PowerOn);

        if new_phase != self.boot_phase {
            self.boot_phase = new_phase;
            self.emit_phase_logs();
        }

        if elapsed >= total_boot_time {
            self.boot_phase = BootPhase::Done;
            return true;
        }

        false
    }

    fn emit_phase_logs(&mut self) {
        let gray = Color32::from_rgb(150, 150, 150);
        let light = Color32::from_rgb(220, 220, 220);
        let ok = Color32::from_rgb(100, 255, 100);

        match self.boot_phase {
            BootPhase::Post => {
                self.push_log(format!("POST: CPU {} @ {} GHz — {} cores", "AMD RYZEN-9 9950X", 4.5, 16), light);
                self.push_log(format!("POST: microcode 0x{:08x}", rand_hex()), gray);
            }
            BootPhase::Bios => {
                self.push_log("BIOS: UEFI secure boot enabled".to_string(), light);
                self.push_log(format!("BIOS: ACPI tables mapped at 0x{}", rand_addr()), gray);
            }
            BootPhase::Kernel => {
                self.push_log(format!("kernel: loading linux 6.12.0-cyber{}-x86_64", rand_int(99)), gray);
                self.push_log("kernel: decompressing initramfs".to_string(), gray);
            }
            BootPhase::Memory => {
                self.push_log(format!("memory: {} MB DDR5-5600 detected", 65536), light);
                self.push_log("memory: integrity check passed".to_string(), ok);
            }
            BootPhase::Storage => {
                self.push_log(format!("nvme0n1: 2048 GB — S/N {}", rand_serial()), light);
                self.push_log("filesystem: mounted / (btrfs) rw".to_string(), gray);
            }
            BootPhase::Network => {
                self.push_log("eth0: link up 10 Gbps — 10.0.0.42/24".to_string(), light);
                self.push_log("wireguard: tunnel wg0 established".to_string(), ok);
            }
            BootPhase::Security => {
                self.push_log("tpm: PCR attestation verified".to_string(), light);
                self.push_log("selinux: enforcing mode".to_string(), gray);
            }
            BootPhase::Services => {
                self.push_log("systemd: sysinit.target reached".to_string(), light);
                self.push_log("ollama: local inference engine ready".to_string(), ok);
            }
            BootPhase::Ready => {
                self.push_log("system: ready".to_string(), Color32::from_rgb(240, 240, 240));
            }
            _ => {}
        }
    }

    fn update_boot_timers(&mut self, dt: f32) {
        self.blink_timer += dt;
        if self.blink_timer > 0.6 {
            self.blink_on = !self.blink_on;
            self.blink_timer = 0.0;
        }

        // Smoothly reveal the newest log line and drift older ones up
        if let Some(last) = self.boot_logs.last_mut() {
            last.reveal = (last.reveal + 3.75 * dt).min(1.0);
            last.y_offset = (last.y_offset - 37.5 * dt).max(0.0);
        }
        for i in 0..self.boot_logs.len().saturating_sub(1) {
            self.boot_logs[i].y_offset = (self.boot_logs[i].y_offset - 12.5 * dt).max(0.0);
        }

        // Rotate rings/orbit at time-based rates (60fps baseline = 0.016s).
        self.ring_angle += 0.1875 * dt;
        self.ring_angle2 -= 0.125 * dt;
        self.core_pulse += 3.125 * dt;
        self.orbit_angle += 1.25 * dt;
    }

    pub fn update_particles(&mut self, rect: Rect) {
        if self.show_particles {
            while self.particles.len() < 20 && rect.width() > 0.0 {
                self.particles.push(Particle {
                    x: rand_f32(rect.width()),
                    y: rect.height() + rand_f32(20.0),
                    vx: (rand_f32(2.0) - 1.0) * 0.3,
                    vy: -rand_f32(0.5) - 0.15,
                    alpha: rand_f32(0.6),
                    size: rand_f32(2.0) + 0.4,
                    life: rand_f32(10.0) + 4.0,
                    max_life: 14.0,
                });
            }

            self.particles.retain_mut(|p| {
                p.x += p.vx;
                p.y += p.vy;
                p.life -= 0.016;
                p.alpha = (p.life / p.max_life * 1.2).min(1.0).max(0.0);
                p.life > 0.0
                    && p.x >= 0.0 && p.x <= rect.width()
                    && p.y >= 0.0 && p.y <= rect.height()
            });
        }

        self.scan_offset += 1.2;
        if self.scan_offset > rect.height() {
            self.scan_offset = 0.0;
        }
    }

    pub fn update_matrix_rain(&mut self, rect: Rect, color: Color32) {
        if !self.show_matrix_rain || rect.width() <= 0.0 {
            return;
        }
        if self.matrix_rain.len() < 6 {
            self.matrix_rain.push(MatrixDrop::new(rect.width(), color));
        }
        let bottom = rect.bottom() + 50.0;
        self.matrix_rain.retain_mut(|drop| {
            drop.y += drop.speed;
            drop.y < bottom
        });
        self.matrix_rain.iter_mut().for_each(|drop| {
            if rand_f32(1.0) < 0.15 {
                drop.chars.rotate_right(1);
            }
        });
    }

    // ── Drawing ──

    pub fn draw_background(&self, painter: &egui::Painter, rect: Rect) {
        painter.rect_filled(rect, 0.0, Color32::BLACK);
    }

    pub fn draw_scanlines(&self, painter: &egui::Painter, rect: Rect, color: Color32) {
        if !self.show_scanlines || self.scanline_opacity <= 0.0 {
            return;
        }
        let line_spacing = 3.0;
        let mut y = rect.top();
        while y <= rect.bottom() {
            painter.line_segment(
                [pos2(rect.left(), y), pos2(rect.right(), y)],
                Stroke::new(1.5, with_alpha(color, (self.scanline_opacity * 255.0) as u8)),
            );
            y += line_spacing;
        }

        let scan_y = rect.top() + self.scan_offset % rect.height();
        painter.line_segment(
            [pos2(rect.left(), scan_y), pos2(rect.right(), scan_y)],
            Stroke::new(3.0, with_alpha(color, 30)),
        );
    }

    pub fn draw_particles(&self, painter: &egui::Painter, rect: Rect, color: Color32) {
        if !self.show_particles {
            return;
        }
        for p in &self.particles {
            let a = (p.alpha * 70.0) as u8;
            painter.circle_filled(
                pos2(rect.left() + p.x, rect.top() + p.y),
                p.size,
                with_alpha(color, a),
            );
        }
    }

    pub fn draw_matrix_rain(&self, painter: &egui::Painter, rect: Rect, _color: Color32) {
        if !self.show_matrix_rain {
            return;
        }
        let mono = FontId::monospace(14.0);
        for drop in &self.matrix_rain {
            for (i, ch) in drop.chars.iter().enumerate() {
                let y = drop.y - i as f32 * 14.0;
                if y < rect.top() - 10.0 || y > rect.bottom() + 10.0 { continue; }
                let alpha = if i == 0 { 100 } else { 90u32.saturating_sub(i as u32 * 10).max(10) as u8 };
                let c = if i == 0 { drop.head_color } else { with_alpha(drop.tail_color, alpha) };
                painter.text(pos2(rect.left() + drop.x, y), egui::Align2::LEFT_TOP, ch.to_string(), mono.clone(), c);
            }
        }
    }

    pub fn draw_vignette(&self, painter: &egui::Painter, rect: Rect) {
        let center = rect.center();
        let max_dist = rect.size().max_elem() * 0.65;
        let steps = 8;
        for i in 0..steps {
            let t = i as f32 / steps as f32;
            let alpha = ((1.0 - t) * 25.0) as u8;
            let r = max_dist * (1.0 - t);
            painter.rect_filled(
                Rect::from_center_size(center, Vec2::splat(r * 2.0)),
                0.0,
                Color32::from_rgba_premultiplied(0, 0, 0, alpha),
            );
        }
    }

    pub fn update_jarvis_animation(&mut self) {
        let now = Instant::now();
        let dt = self.jarvis_last_update.map(|last| now.duration_since(last).as_secs_f32().min(0.1)).unwrap_or(0.016);
        self.jarvis_last_update = Some(now);
        self.ring_angle += 0.5 * dt;
        self.ring_angle2 -= 0.3 * dt;
        self.core_pulse += 2.0 * dt;
        self.orbit_angle += 1.0 * dt;
    }

    pub fn draw_jarvis_hud(&self, painter: &egui::Painter, rect: Rect, _time: f32, activity: f32) {
        let cx = rect.center().x;
        let cy = rect.center().y;
        let jarvis_cyan = Color32::from_rgb(0, 210, 255);
        let jarvis_blue = Color32::from_rgb(0, 120, 255);

        // Outer rotating rings
        let ring_base = rect.width().min(rect.height()) * 0.3;
        self.draw_rotating_ring(painter, pos2(cx, cy), ring_base, self.ring_angle, jarvis_cyan, 0.7, 16);
        self.draw_rotating_ring(painter, pos2(cx, cy), ring_base * 0.75, -self.ring_angle2, jarvis_blue, 0.5, 12);
        self.draw_rotating_ring(painter, pos2(cx, cy), ring_base * 1.35, self.ring_angle2 * 0.5, jarvis_cyan, 0.4, 20);

        // Orbiting particles
        self.draw_orbiting_particles(painter, pos2(cx, cy), ring_base * 1.05, jarvis_cyan, 8);

        // Central core
        self.draw_jarvis_core(painter, pos2(cx, cy));

        // Voice waveform, reactive to AI streaming activity
        let activity = activity.clamp(0.0, 1.0);
        self.draw_jarvis_waveform(painter, pos2(cx, cy), ring_base * 1.55, jarvis_cyan, activity);
    }

    fn draw_jarvis_core(&self, painter: &egui::Painter, center: Pos2) {
        let jarvis_cyan = Color32::from_rgb(0, 210, 255);
        let pulse = self.core_pulse.sin() * 0.5 + 0.5;
        let base_r = 22.0 + pulse * 6.0;

        // Glow rings
        for i in 1..=4 {
            let r = base_r + i as f32 * 14.0 + pulse * 6.0;
            let alpha = (60.0 / i as f32) as u8;
            painter.circle_stroke(center, r, Stroke::new(1.0, with_alpha(jarvis_cyan, alpha)));
        }

        painter.circle_filled(center, base_r, jarvis_cyan);
        painter.circle_filled(center, base_r * 0.65, Color32::from_rgb(200, 245, 255));
        painter.circle_filled(center, base_r * 0.35, Color32::BLACK);
    }

    fn draw_jarvis_waveform(&self, painter: &egui::Painter, center: Pos2, radius: f32, color: Color32, activity: f32) {
        let bars = 64;
        let step = std::f32::consts::TAU / bars as f32;
        for i in 0..bars {
            let a = i as f32 * step + self.orbit_angle * 0.5;
            let idle = 0.15 + 0.08 * (self.core_pulse * 2.0 + i as f32 * 0.4).sin();
            let reactive = activity * (0.5 + 0.5 * (self.core_pulse * 4.0 + i as f32 * 0.6).sin());
            let h = 10.0 + (idle + reactive) * 50.0;
            let x0 = center.x + radius * a.cos();
            let y0 = center.y + radius * a.sin() * 0.35;
            let x1 = center.x + (radius + h) * a.cos();
            let y1 = center.y + (radius + h) * a.sin() * 0.35;
            let alpha = (80.0 + activity * 175.0) as u8;
            painter.line_segment([pos2(x0, y0), pos2(x1, y1)], Stroke::new(2.0, with_alpha(color, alpha)));
        }
    }

    pub fn draw_boot_sequence(&self, painter: &egui::Painter, rect: Rect, theme: &crate::modules::themes::Theme) {
        let elapsed = self.boot_elapsed_ms();
        let cx = rect.center().x;
        let cy = rect.center().y;
        let t = self.boot_progress;

        // Background radial wash
        self.draw_boot_gradient(painter, rect, theme);

        // Phase label above the core
        let phase_name = match self.boot_phase {
            BootPhase::PowerOn => "POWER ON",
            BootPhase::Post => "POST",
            BootPhase::Bios => "BIOS",
            BootPhase::Kernel => "KERNEL",
            BootPhase::Memory => "MEMORY",
            BootPhase::Storage => "STORAGE",
            BootPhase::Network => "NETWORK",
            BootPhase::Security => "SECURITY",
            BootPhase::Services => "SERVICES",
            BootPhase::Ready => "READY",
            BootPhase::Done => "COMPLETE",
        };

        let ring_base = 120.0f32.min(rect.width() * 0.18).max(60.0);

        // Draw three rotating rings
        self.draw_rotating_ring(painter, pos2(cx, cy), ring_base, self.ring_angle, theme.accent, 0.6, 12);
        self.draw_rotating_ring(painter, pos2(cx, cy), ring_base * 1.35, self.ring_angle2, theme.accent2, 0.4, 16);
        self.draw_rotating_ring(painter, pos2(cx, cy), ring_base * 0.75, -self.ring_angle * 1.5, theme.success, 0.3, 8);

        // Orbiting particles
        self.draw_orbiting_particles(painter, pos2(cx, cy), ring_base * 1.2, theme.accent, 6);

        // Central pulsing core
        self.draw_core(painter, pos2(cx, cy), theme);

        // Circular progress around the outer ring
        self.draw_circular_progress(painter, pos2(cx, cy), ring_base * 1.55, t, theme.accent);

        // Logo text - smooth fade in
        let logo_alpha = ((elapsed / 600.0).min(1.0) * 255.0) as u8;
        draw_centered_text(painter, "CYBERTERM", cx, cy - ring_base * 1.9, 22.0, with_alpha(theme.fg, logo_alpha));

        // Phase label with smooth slide up
        let phase_y = cy + ring_base * 1.9;
        let phase_target_y = phase_y;
        let phase_slide = ease_out_cubic((elapsed / 800.0).min(1.0));
        let current_phase_y = phase_target_y + (1.0 - phase_slide) * 20.0;
        draw_centered_text(painter, phase_name, cx, current_phase_y, 14.0, with_alpha(theme.accent, logo_alpha));

        // Progress percentage
        let pct = format!("{:.0}%", t * 100.0);
        draw_centered_text(painter, &pct, cx, cy + 8.0, 11.0, with_alpha(theme.text_secondary, logo_alpha));

        // Boot log feed at bottom
        self.draw_boot_feed(painter, rect, theme);

        // Subtle vignette
        self.draw_boot_vignette(painter, rect);
    }

    fn draw_boot_gradient(&self, painter: &egui::Painter, rect: Rect, theme: &crate::modules::themes::Theme) {
        // Draw concentric radial gradient using translucent rects
        let center = rect.center();
        let max_dist = rect.size().max_elem() * 0.7;
        let steps = 12;
        for i in 0..steps {
            let t = i as f32 / steps as f32;
            let alpha = (t * 60.0) as u8;
            let r = max_dist * (1.0 - t);
            painter.rect_filled(
                Rect::from_center_size(center, Vec2::splat(r * 2.0)),
                0.0,
                Color32::from_rgba_premultiplied(theme.bg.r(), theme.bg.g(), theme.bg.b(), alpha),
            );
        }
    }

    fn draw_rotating_ring(&self, painter: &egui::Painter, center: Pos2, radius: f32, angle: f32, color: Color32, alpha_mult: f32, segments: usize) {
        let alpha = (alpha_mult * 200.0) as u8;
        let stroke = Stroke::new(1.5, with_alpha(color, alpha));
        let arc_len = std::f32::consts::PI * 1.2;
        let start = angle;
        let end = start + arc_len;
        let step = arc_len / segments.max(1) as f32;

        for i in 0..segments {
            let a0 = start + i as f32 * step;
            let a1 = (a0 + step * 0.8).min(end);
            if a0 > end { break; }
            let p0 = pos2(center.x + radius * a0.cos(), center.y + radius * a0.sin() * 0.35);
            let p1 = pos2(center.x + radius * a1.cos(), center.y + radius * a1.sin() * 0.35);
            painter.line_segment([p0, p1], stroke);
        }
    }

    fn draw_orbiting_particles(&self, painter: &egui::Painter, center: Pos2, radius: f32, color: Color32, count: usize) {
        for i in 0..count {
            let a = self.orbit_angle + (i as f32 / count as f32) * std::f32::consts::TAU;
            let x = center.x + radius * a.cos();
            let y = center.y + radius * a.sin() * 0.35;
            let pulse = (self.core_pulse + i as f32).sin() * 0.5 + 0.5;
            let size = 2.0 + pulse * 1.5;
            painter.circle_filled(pos2(x, y), size, with_alpha(color, 200));
        }
    }

    fn draw_core(&self, painter: &egui::Painter, center: Pos2, theme: &crate::modules::themes::Theme) {
        let pulse = self.core_pulse.sin() * 0.5 + 0.5;
        let base_r = 18.0;

        // Outer glow rings
        for i in 1..=3 {
            let r = base_r + i as f32 * 12.0 + pulse * 4.0;
            let alpha = (40.0 / i as f32) as u8;
            painter.circle_stroke(center, r, Stroke::new(1.0, with_alpha(theme.accent, alpha)));
        }

        // Main core
        let core_r = base_r + pulse * 3.0;
        painter.circle_filled(center, core_r, theme.accent);
        painter.circle_filled(center, core_r * 0.7, theme.fg);

        // Inner pulse dot
        let inner_r = 4.0 + pulse * 2.0;
        painter.circle_filled(center, inner_r, Color32::BLACK);
    }

    fn draw_circular_progress(&self, painter: &egui::Painter, center: Pos2, radius: f32, progress: f32, color: Color32) {
        let stroke_bg = Stroke::new(3.0, with_alpha(color, 30));
        let stroke_fg = Stroke::new(3.0, with_alpha(color, 220));

        // Background track
        self.draw_arc(painter, center, radius, 0.0, std::f32::consts::TAU, stroke_bg);

        // Foreground arc
        let eased = ease_out_cubic(progress);
        self.draw_arc(painter, center, radius, -std::f32::consts::FRAC_PI_2, -std::f32::consts::FRAC_PI_2 + eased * std::f32::consts::TAU, stroke_fg);
    }

    fn draw_arc(&self, painter: &egui::Painter, center: Pos2, radius: f32, start: f32, end: f32, stroke: Stroke) {
        let steps = 24;
        let step = (end - start) / steps as f32;
        let mut last = pos2(center.x + radius * start.cos(), center.y + radius * start.sin() * 0.35);
        for i in 1..=steps {
            let a = start + i as f32 * step;
            let p = pos2(center.x + radius * a.cos(), center.y + radius * a.sin() * 0.35);
            painter.line_segment([last, p], stroke);
            last = p;
        }
    }

    fn draw_boot_feed(&self, painter: &egui::Painter, rect: Rect, _theme: &crate::modules::themes::Theme) {
        let mono = FontId::monospace(11.0);
        let start_y = rect.bottom() - 60.0;
        let line_h = 16.0;
        let max_visible = 5usize;
        let start_idx = self.boot_logs.len().saturating_sub(max_visible);

        for (i, line) in self.boot_logs.iter().enumerate().skip(start_idx) {
            let local_i = i - start_idx;
            let y = start_y + local_i as f32 * line_h + line.y_offset;
            let alpha = (line.reveal * 220.0) as u8;
            let char_count = line.text.chars().count();
            let len = (char_count as f32 * line.reveal) as usize;
            let text: String = line.text.chars().take(len.min(char_count)).collect();
            painter.text(
                pos2(rect.left() + 24.0, y),
                egui::Align2::LEFT_TOP,
                format!("$ {}", text),
                mono.clone(),
                with_alpha(line.color, alpha),
            );
        }
    }

    fn draw_boot_vignette(&self, painter: &egui::Painter, rect: Rect) {
        let center = rect.center();
        let max_dist = rect.size().max_elem() * 0.55;
        for i in 0..8 {
            let t = i as f32 / 16.0;
            let alpha = ((1.0 - t) * 45.0) as u8;
            let r = max_dist * (1.0 - t);
            painter.rect_filled(
                Rect::from_center_size(center, Vec2::splat(r * 2.0)),
                0.0,
                Color32::from_rgba_premultiplied(0, 0, 0, alpha),
            );
        }
    }

    pub fn draw_hex_grid(&self, painter: &egui::Painter, rect: Rect, color: Color32) {
        if !self.show_grid {
            return;
        }
        let radius = 30.0;
        let height = radius * 3.0f32.sqrt();
        let stroke = Stroke::new(1.0, color);

        let mut y = rect.top() - height;
        while y <= rect.bottom() + height {
            let mut row = 0;
            let mut x = rect.left() - radius;
            while x <= rect.right() + radius {
                let offset = if row % 2 == 0 { 0.0 } else { radius * 1.5 };
                draw_hexagon(painter, pos2(x + offset, y), radius, stroke);
                x += radius * 3.0;
                row += 1;
            }
            y += height * 0.5;
        }
    }
}

impl MatrixDrop {
    fn new(max_x: f32, _color: Color32) -> Self {
        let chars = "0123456789ABCDEF".chars().collect::<Vec<_>>();
        let length = 6 + rand_f32(15.0) as usize;
        Self {
            x: rand_f32(max_x.max(1.0)),
            y: -rand_f32(200.0) - 50.0,
            speed: rand_f32(2.0) + 1.5,
            chars: (0..length).map(|_| chars[rand_f32(chars.len() as f32) as usize % chars.len()]).collect(),
            head_color: with_alpha(Color32::from_rgb(160, 160, 160), 80),
            tail_color: with_alpha(Color32::from_rgb(160, 160, 160), 40),
        }
    }
}

fn draw_hexagon(painter: &egui::Painter, center: Pos2, radius: f32, stroke: Stroke) {
    let mut points = Vec::new();
    for i in 0..6 {
        let angle = std::f32::consts::PI / 3.0 * i as f32 - std::f32::consts::PI / 6.0;
        points.push(pos2(center.x + radius * angle.cos(), center.y + radius * angle.sin()));
    }
    for i in 0..6 {
        painter.line_segment([points[i], points[(i + 1) % 6]], stroke);
    }
}

pub fn draw_centered_text(painter: &egui::Painter, text: &str, x: f32, y: f32, size: f32, color: Color32) {
    let job = egui::text::LayoutJob::single_section(
        text.to_string(),
        egui::TextFormat { font_id: FontId::monospace(size), color, ..Default::default() },
    );
    let galley = painter.layout_job(job);
    let text_rect = Rect::from_center_size(pos2(x, y + galley.size().y / 2.0), galley.size());
    painter.galley(text_rect.min, galley, color);
}

fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

fn pos2(x: f32, y: f32) -> Pos2 {
    Pos2::new(x, y)
}

fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_premultiplied(color.r(), color.g(), color.b(), alpha)
}

static mut SEED: u32 = 12345;
fn rand_f32(max: f32) -> f32 {
    unsafe {
        SEED = SEED.wrapping_mul(1664525).wrapping_add(101390423);
        (SEED as f32 / u32::MAX as f32) * max
    }
}

fn rand_u32(max: u32) -> u32 {
    unsafe {
        SEED = SEED.wrapping_mul(1664525).wrapping_add(101390423);
        ((SEED as u64 * max as u64) >> 32) as u32
    }
}

fn rand_int(max: u32) -> u32 {
    rand_u32(max)
}

fn rand_hex() -> u32 {
    rand_u32(u32::MAX)
}

fn rand_addr() -> String {
    format!("{:016X}", ((rand_hex() as u64) << 32) | (rand_hex() as u64))
}

fn rand_serial() -> String {
    let chars: Vec<char> = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789".chars().collect();
    (0..12)
        .map(|_| chars[rand_u32(chars.len() as u32) as usize])
        .collect()
}
