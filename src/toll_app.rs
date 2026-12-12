use crate::gui::toll_explorer::TollExplorer;
use crate::gui::update_matrix::UpdateMatrix;
use crate::name_normalizer_service::NameNormalizerService;
use crate::price_catalogs::PriceCatalogs;
use crate::price_catalogs::price_source::PriceSource;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Page {
    #[default]
    UpdateMatrix,
    Explore,
}

struct Pages {
    update_matrix: UpdateMatrix,
    toll_explorer: TollExplorer,
}

enum LoadState {
    Loading(Receiver<Result<PriceCatalogs, String>>),
    Ready(Pages),
    Failed(String),
}

pub struct TollApp {
    page: Page,
    source: PriceSource,
    state: LoadState,
}

/// Loads the prices in a background thread, and wakes the UI up when done.
fn spawn_load(source: PriceSource, refresh: bool, ctx: egui::Context) -> LoadState {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let result = PriceCatalogs::from_source_with(&source, refresh).map_err(|e| e.to_string());
        let _ = tx.send(result);
        ctx.request_repaint();
    });
    LoadState::Loading(rx)
}

impl TollApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let rs = cc
            .wgpu_render_state
            .as_ref()
            .expect("eframe must use the wgpu renderer");
        egui_glass::init(rs, 1);
        // A gradient makes refraction visible; a uniform colour looks almost flat.
        let mut wallpaper = egui::ColorImage::filled([256, 256], egui::Color32::WHITE);
        for y in 0..256 {
            for x in 0..256 {
                wallpaper[(x, y)] =
                    egui::Color32::from_rgb(70 + x as u8 / 2, 130, 180 + y as u8 / 4);
            }
        }
        egui_glass::set_backdrop(&cc.egui_ctx, rs, &wallpaper); // what the glass refracts
        let source = PriceSource::from_env();
        let state = spawn_load(source.clone(), false, cc.egui_ctx.clone());
        Self {
            page: Page::default(),
            source,
            state,
        }
    }

    fn build_pages(price_catalogs: PriceCatalogs) -> Pages {
        let price_catalogs = Arc::new(price_catalogs);
        let name_normalizer_service = Arc::new(NameNormalizerService::default());
        Pages {
            update_matrix: UpdateMatrix::new(
                Arc::clone(&price_catalogs),
                Arc::clone(&name_normalizer_service),
            ),
            toll_explorer: TollExplorer::new(price_catalogs, name_normalizer_service),
        }
    }

    /// Moves from `Loading` to `Ready`/`Failed` once the background thread has answered.
    fn poll_loading(&mut self) {
        let LoadState::Loading(rx) = &self.state else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(catalogs)) => self.state = LoadState::Ready(Self::build_pages(catalogs)),
            Ok(Err(e)) => self.state = LoadState::Failed(e),
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.state = LoadState::Failed("price loading thread stopped".to_string());
            }
        }
    }
}

impl eframe::App for TollApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mut refresh = false;
        egui::Panel::left("nav_panel")
            .resizable(false)
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.selectable_value(&mut self.page, Page::UpdateMatrix, "Update matrix");
                ui.selectable_value(&mut self.page, Page::Explore, "Explore");
                if self.source.is_remote() {
                    ui.separator();
                    let loading = matches!(self.state, LoadState::Loading(_));
                    refresh = ui
                        .add_enabled(!loading, egui::Button::new("Refresh prices"))
                        .clicked();
                }
            });
        if refresh {
            self.state = spawn_load(self.source.clone(), true, ui.ctx().clone());
        }

        self.poll_loading();
        match &mut self.state {
            LoadState::Loading(_) => {
                egui::CentralPanel::default().show(ui, |ui| {
                    ui.centered_and_justified(|ui| {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(format!("Loading prices from {:?}…", self.source));
                        });
                    });
                });
            }
            LoadState::Failed(error) => {
                let error = error.clone();
                let mut retry = false;
                egui::CentralPanel::default().show(ui, |ui| {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        format!("Unable to load prices from {:?}: {error}", self.source),
                    );
                    retry = ui.button("Retry").clicked();
                });
                if retry {
                    self.state = spawn_load(self.source.clone(), false, ui.ctx().clone());
                }
            }
            LoadState::Ready(pages) => match self.page {
                Page::UpdateMatrix => {
                    ui.add(&mut pages.update_matrix);
                }
                Page::Explore => {
                    egui::CentralPanel::default().show(ui, |ui| {
                        ui.centered_and_justified(|ui| {
                            ui.add(&mut pages.toll_explorer);
                        });
                    });
                }
            },
        }
    }
}
