use egui::Color32;

#[derive(Debug, Clone)]
pub struct Theme {
    // Core
    pub bg: Color32,
    pub fg: Color32,
    pub accent: Color32,
    pub accent2: Color32,

    // Surfaces
    pub bg_surface: Color32,
    pub bg_card: Color32,

    // Borders
    pub border_subtle: Color32,
    pub border_default: Color32,

    // Terminal
    pub terminal_bg: Color32,
    pub terminal_fg: Color32,
    pub terminal_cursor: Color32,

    // Effects
    pub grid_color: Color32,
    pub particle_color: Color32,
    pub scanline_color: Color32,

    // Text
    pub text_dim: Color32,
    pub text_secondary: Color32,
    pub text_bright: Color32,

    // Semantic
    pub error: Color32,
    pub warning: Color32,
    pub success: Color32,
    pub info: Color32,

    // Tabs
    pub tab_active: Color32,
    pub tab_inactive: Color32,

    // Panel
    pub panel_bg: Color32,
}

impl Theme {
    pub fn new() -> Self {
        Self {
            bg: Color32::from_rgb(5, 5, 5),
            fg: Color32::from_rgb(240, 240, 240),
            accent: Color32::from_rgb(220, 220, 220),
            accent2: Color32::from_rgb(180, 180, 180),
            bg_surface: Color32::from_rgb(14, 14, 14),
            bg_card: Color32::from_rgb(20, 20, 20),
            border_subtle: Color32::from_rgba_premultiplied(180, 180, 180, 25),
            border_default: Color32::from_rgba_premultiplied(180, 180, 180, 45),
            terminal_bg: Color32::from_rgb(2, 2, 2),
            terminal_fg: Color32::from_rgb(240, 240, 240),
            terminal_cursor: Color32::from_rgb(255, 255, 255),
            grid_color: Color32::from_rgba_premultiplied(180, 180, 180, 12),
            particle_color: Color32::from_rgba_premultiplied(180, 180, 180, 30),
            scanline_color: Color32::from_rgba_premultiplied(0, 0, 0, 14),
            text_dim: Color32::from_rgb(140, 140, 140),
            text_secondary: Color32::from_rgb(190, 190, 190),
            text_bright: Color32::from_rgb(255, 255, 255),
            error: Color32::from_rgb(255, 80, 80),
            warning: Color32::from_rgb(255, 200, 80),
            success: Color32::from_rgb(100, 255, 100),
            info: Color32::from_rgb(120, 180, 255),
            tab_active: Color32::from_rgb(200, 200, 200),
            tab_inactive: Color32::from_rgb(45, 45, 45),
            panel_bg: Color32::from_rgb(10, 10, 10),
        }
    }
}
