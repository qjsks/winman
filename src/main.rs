#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod devices;
mod explorer;
mod fonts;
mod util;

fn main() -> eframe::Result<()> {
    let mut vp = egui::ViewportBuilder::default()
        .with_inner_size([1220.0, 780.0])
        .with_min_inner_size([880.0, 540.0])
        .with_title("WinMan · 设备管理器 / 资源管理器");
    if std::env::var("WINMAN_MAX").is_ok() {
        vp = vp.with_maximized(true);
    }

    let options = eframe::NativeOptions {
        viewport: vp,
        renderer: eframe::Renderer::Glow,
        vsync: true,
        ..Default::default()
    };

    eframe::run_native(
        "WinMan",
        options,
        Box::new(|cc| {
            fonts::install(&cc.egui_ctx);
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(app::WinManApp::new(cc)))
        }),
    )
}
