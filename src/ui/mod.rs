// =============================================================================
//  CODE BY CLAUDE
//  Vibe-coded UI, isolated from the rest of the app and replaceable.
// =============================================================================

mod document;
mod layout;
mod render;
mod view;

use std::path::Path;

use eframe::egui::{self, Align2, FontId, Key, Modifiers, Sense};

use crate::import;
use document::Document;
use render::{Palette, Renderer};
use view::{Reframe, View};

const EMPTY_HINT_FONT: f32 = 16.0;

#[derive(Default)]
pub(crate) struct Interface {
    document: Option<Document>,
    error: Option<String>,
    view: View,
}

#[derive(Default)]
struct Commands {
    open: bool,
    reframe: Option<Reframe>,
}

impl Interface {
    pub(crate) fn show(&mut self, ui: &mut egui::Ui) {
        let mut commands = keyboard_commands(ui);
        self.toolbar(ui, &mut commands);
        self.error_banner(ui);

        if let Some(how) = commands.reframe {
            self.view.pending = Some(how);
        }
        let palette = Palette::for_theme(ui.visuals().dark_mode);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(palette.background))
            .show(ui, |ui| self.canvas(ui, palette));

        if commands.open {
            self.open_dialog(ui.ctx());
        }
    }
}

fn keyboard_commands(ui: &mut egui::Ui) -> Commands {
    ui.input_mut(|i| {
        let open = i.consume_key(Modifiers::COMMAND, Key::O);
        let fit = i.consume_key(Modifiers::NONE, Key::F);
        let actual = i.consume_key(Modifiers::NONE, Key::Num0);
        let reframe = if actual {
            Some(Reframe::Actual)
        } else if fit {
            Some(Reframe::Fit)
        } else {
            None
        };
        Commands { open, reframe }
    })
}

impl Interface {
    fn toolbar(&self, ui: &mut egui::Ui, commands: &mut Commands) {
        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.horizontal(|ui| {
                commands.open |=
                    ui.button("Open…").on_hover_text("Load a .json flowchart (Ctrl+O)").clicked();
                ui.add_enabled_ui(self.document.is_some(), |ui| {
                    if ui.button("Fit").on_hover_text("Show the whole flowchart (F)").clicked() {
                        commands.reframe = Some(Reframe::Fit);
                    }
                    if ui.button("100%").on_hover_text("Actual size, from the start block (0)").clicked() {
                        commands.reframe = Some(Reframe::Actual);
                    }
                });
                if let Some(doc) = &self.document {
                    ui.separator();
                    ui.strong(&doc.name);
                    ui.weak(format!(
                        "{} blocks · {} arrows",
                        doc.diagram.blocks.len(),
                        doc.diagram.arrows.len()
                    ));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(zoom_label(self.view.zoom));
                    });
                }
            });
        });
    }

    fn error_banner(&mut self, ui: &mut egui::Ui) {
        let Some(error) = &self.error else { return };
        let mut close = false;
        egui::Panel::top("error").show(ui, |ui| {
            ui.horizontal(|ui| {
                close = ui.small_button("✕").on_hover_text("Close").clicked();
                ui.colored_label(ui.visuals().error_fg_color, error);
            });
        });
        if close {
            self.error = None;
        }
    }

    fn open_dialog(&mut self, ctx: &egui::Context) {
        let picked = rfd::FileDialog::new()
            .set_title("Open a flowchart")
            .add_filter("Flowchart", &["json"])
            .pick_file();
        if let Some(path) = picked {
            self.load(ctx, &path);
        }
    }

    fn load(&mut self, ctx: &egui::Context, path: &Path) {
        match import::load(path) {
            Ok(diagram) => {
                let name = path.file_name().map_or_else(
                    || path.display().to_string(),
                    |n| n.to_string_lossy().into_owned(),
                );
                self.document = Some(Document::new(ctx, name, diagram));
                self.error = None;
                self.view.pending = Some(Reframe::Initial);
            }
            Err(err) => self.error = Some(format!("{err:#}")),
        }
    }

    fn canvas(&mut self, ui: &mut egui::Ui, palette: &Palette) {
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let canvas = response.rect;

        let Some(doc) = &self.document else {
            painter.text(
                canvas.center(),
                Align2::CENTER_CENTER,
                "No flowchart loaded: click \"Open…\" (Ctrl+O)",
                FontId::proportional(EMPTY_HINT_FONT),
                palette.muted,
            );
            return;
        };

        self.view.handle_input(ui, &response, doc.layout.bounds, doc.start);
        let view = &self.view;
        let hovered = response.hover_pos().and_then(|p| doc.node_at(view.to_world(canvas, p)));

        Renderer { painter: &painter, view, canvas, palette, doc }.draw(hovered);

        if let Some(h) = hovered {
            response.on_hover_text_at_pointer(&doc.diagram.blocks[h].id);
        }
    }
}

fn zoom_label(zoom: f32) -> String {
    let pct = zoom * 100.0;
    let text = if pct >= 10.0 {
        format!("{pct:.0}")
    } else if pct >= 1.0 {
        format!("{pct:.1}")
    } else {
        format!("{pct:.2}")
    };
    format!("{text}%")
}
