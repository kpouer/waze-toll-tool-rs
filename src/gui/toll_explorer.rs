use egui::{Response, Ui, Widget};

#[derive(Default)]
pub(crate) struct TollExplorer {
    entry: String,
    exit: String,
    result: String,
}

impl Widget for &mut TollExplorer {
    fn ui(self, ui: &mut Ui) -> Response {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label("Entry : ");
                ui.text_edit_singleline(&mut self.entry);
                ui.label("Exit : ");
                ui.text_edit_singleline(&mut self.exit);
                if ui.button("Search").clicked() {
                    println!("Search button clicked");
                }
            });
            ui.label("Search results");
            ui.text_edit_multiline(&mut self.result);
        });
        ui.label("Hello world")
    }
}