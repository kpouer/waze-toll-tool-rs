use eframe::egui;

#[derive(Default)]
struct TollApp {
    top_left: String,
    bottom_left: String,
    right: String,
}

impl TollApp {
    fn on_go(&mut self) {
        // updateMatrix/France
        // TODO: traitement à brancher ici
    }
}

impl eframe::App for TollApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::left("left_panel")
            .resizable(true)
            .default_size(ui.available_width() / 2.0)
            .show(ui, |ui| {
                let half = ui.available_height() / 2.0;
                egui::Panel::top("top_left_panel")
                    .resizable(true)
                    .default_size(half)
                    .show(ui, |ui| {
                        text_area(ui, "top_left", &mut self.top_left);
                    });
                egui::Panel::top("go_panel")
                    .resizable(false)
                    .show_separator_line(false)
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            if ui.button("Go").clicked() {
                                self.on_go();
                            }
                        });
                    });
                egui::CentralPanel::default().show(ui, |ui| {
                    text_area(ui, "bottom_left", &mut self.bottom_left);
                });
            });

        egui::CentralPanel::default().show(ui, |ui| {
            text_area(ui, "right", &mut self.right);
        });
    }
}

/// Zone de texte multi-lignes qui remplit tout l'espace disponible.
fn text_area(ui: &mut egui::Ui, id: &str, text: &mut String) {
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_sized(
                ui.available_size(),
                egui::TextEdit::multiline(text).id_salt(id),
            );
        });
}

fn main() -> eframe::Result {
    env_logger::init();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1000.0, 700.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Waze Toll Tool",
        options,
        Box::new(|_cc| Ok(Box::<TollApp>::default())),
    )
}
