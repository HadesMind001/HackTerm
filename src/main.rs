mod app;
mod modules;

use app::CyberTerm;

fn main() -> eframe::Result<()> {
    env_logger::init();

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1600.0, 900.0])
            .with_min_inner_size([1024.0, 600.0])
            .with_title("CyberTerm"),
        ..Default::default()
    };

    eframe::run_native(
        "CyberTerm",
        native_options,
        Box::new(|cc| Ok(Box::new(CyberTerm::new(cc)))),
    )
}
