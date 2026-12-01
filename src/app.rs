use eframe::egui;

use crate::ui;

pub(crate) fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Scope")
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([480.0, 320.0]),
        ..Default::default()
    };
    eframe::run_native(
        "scope",
        options,
        Box::new(|_cc| Ok(Box::new(ScopeApp::default()))),
    )
}

#[derive(Default)]
struct ScopeApp {
    interface: ui::Interface,
}

impl eframe::App for ScopeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.interface.show(ui);
    }
}
