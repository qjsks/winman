//! 主窗口：顶部标签切换两个模式。

use crate::{devices, explorer};

#[derive(PartialEq, Eq, Clone, Copy)]
enum Tab {
    Explorer,
    Devices,
}

pub struct WinManApp {
    tab: Tab,
    explorer: explorer::Explorer,
    devices: devices::Devices,
}

impl WinManApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let tab = match std::env::var("WINMAN_TAB").as_deref() {
            Ok("devices") => Tab::Devices,
            _ => Tab::Explorer,
        };
        Self {
            tab,
            explorer: explorer::Explorer::new(),
            devices: devices::Devices::new(),
        }
    }
}

impl eframe::App for WinManApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("WinMan")
                        .strong()
                        .size(18.0)
                        .color(egui::Color32::from_rgb(140, 200, 255)),
                );
                ui.label(egui::RichText::new("设备管理器 / 资源管理器").small().weak());
                ui.add_space(18.0);
                ui.selectable_value(&mut self.tab, Tab::Explorer, "📁 资源管理器");
                ui.selectable_value(&mut self.tab, Tab::Devices, "🖥 设备管理器");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let dt = ctx.input(|i| i.unstable_dt).max(0.001);
                    ui.label(
                        egui::RichText::new(format!("{:.0} fps", 1.0 / dt))
                            .small()
                            .weak(),
                    );
                });
            });
            ui.add_space(2.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| match self.tab {
            Tab::Explorer => self.explorer.ui(ui),
            Tab::Devices => self.devices.ui(ui),
        });
    }
}
