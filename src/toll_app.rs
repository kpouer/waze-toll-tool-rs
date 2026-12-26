use crate::gui::map_view::MapView;
use crate::gui::toll_explorer::TollExplorer;
use crate::gui::update_matrix::UpdateMatrix;
use crate::name_normalizer_service::NameNormalizerService;
use crate::price_catalogs::PriceCatalogs;
use crate::price_catalogs::price_source::PriceSource;
use crate::toll_parser::TollParser;
use eframe::Frame;
use egui::Context;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError, channel};
use waze_toll_model::Tolls;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Page {
    #[default]
    Explore,
    Map,
    UpdateMatrix,
}

struct Pages {
    update_matrix: UpdateMatrix,
    toll_explorer: TollExplorer,
    map: MapView,
}

type LoadReceiver = Receiver<Result<PriceCatalogs, String>>;

enum LoadState {
    Loading(LoadReceiver),
    Ready(Box<Pages>),
    Failed(String),
}

pub struct TollApp {
    tolls_rx: Receiver<Result<Tolls, String>>,
    json_tx: Sender<String>,
    /// No threads on the web: the parser runs on the UI thread.
    #[cfg(target_arch = "wasm32")]
    parser: TollParser,
    tolls: Option<Tolls>,
    parse_error: Option<String>,
    page: Page,
    source: PriceSource,
    state: LoadState,
    /// Pending refresh of the prices: the pages stay usable meanwhile.
    refresh_rx: Option<LoadReceiver>,
    refresh_error: Option<String>,
}

/// Loads the prices without blocking the UI, and wakes the UI up when done.
fn spawn_load(source: PriceSource, refresh: bool, ctx: egui::Context) -> LoadReceiver {
    let (tx, rx) = mpsc::channel();
    PriceCatalogs::load_async(&source, refresh, move |result| {
        let _ = tx.send(result.map_err(|e| e.to_string()));
        ctx.request_repaint();
    });
    rx
}

/// Non-blocking read of the loading thread's answer (`None` while it is still running).
fn try_receive(rx: &LoadReceiver) -> Option<Result<PriceCatalogs, String>> {
    match rx.try_recv() {
        Ok(result) => Some(result),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err("price loading thread stopped".to_string())),
    }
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
        let state = LoadState::Loading(spawn_load(source.clone(), false, cc.egui_ctx.clone()));
        let (tolls_tx, tolls_rx) = channel();
        let (json_tx, json_rx) = channel();
        let parser = TollParser::new(tolls_tx, json_rx, cc.egui_ctx.clone());
        #[cfg(not(target_arch = "wasm32"))]
        parser.start();
        Self {
            tolls_rx,
            json_tx,
            #[cfg(target_arch = "wasm32")]
            parser,
            tolls: None,
            parse_error: None,
            page: Page::default(),
            source,
            state,
            refresh_rx: None,
            refresh_error: None,
        }
    }

    fn build_pages(price_catalogs: PriceCatalogs, egui_ctx: &Context) -> Pages {
        let price_catalogs = Arc::new(price_catalogs);
        let name_normalizer_service = Arc::new(NameNormalizerService::default());
        Pages {
            update_matrix: UpdateMatrix::new(
                Arc::clone(&price_catalogs),
                Arc::clone(&name_normalizer_service),
            ),
            toll_explorer: TollExplorer::new(price_catalogs, name_normalizer_service),
            map: MapView::new(egui_ctx),
        }
    }

    /// Moves from `Loading` to `Ready`/`Failed` once the background thread has answered.
    fn poll_loading(&mut self, egui_ctx: &Context) {
        let LoadState::Loading(rx) = &self.state else {
            return;
        };
        match try_receive(rx) {
            Some(Ok(catalogs)) => {
                self.state = LoadState::Ready(Box::new(Self::build_pages(catalogs, egui_ctx)));
            }
            Some(Err(e)) => self.state = LoadState::Failed(e),
            None => {}
        }
    }

    /// Reloads the prices. Once the pages exist they are kept, with everything the user typed.
    fn refresh(&mut self, egui_ctx: &Context) {
        let rx = spawn_load(self.source.clone(), true, egui_ctx.clone());
        self.refresh_error = None;
        if matches!(self.state, LoadState::Ready(_)) {
            self.refresh_rx = Some(rx);
        } else {
            self.state = LoadState::Loading(rx);
        }
    }

    /// Gives the refreshed prices to the pages. On failure the previous prices are kept.
    fn poll_refresh(&mut self) {
        let Some(result) = self.refresh_rx.as_ref().and_then(try_receive) else {
            return;
        };
        self.refresh_rx = None;
        match result {
            Ok(catalogs) => {
                if let LoadState::Ready(pages) = &mut self.state {
                    let catalogs = Arc::new(catalogs);
                    pages
                        .update_matrix
                        .set_price_catalogs(Arc::clone(&catalogs));
                    pages.toll_explorer.set_price_catalogs(catalogs);
                }
            }
            Err(e) => self.refresh_error = Some(e),
        }
    }
}

impl eframe::App for TollApp {
    fn logic(&mut self, _ctx: &Context, _frame: &mut Frame) {
        #[cfg(target_arch = "wasm32")]
        self.parser.pump();
        if let Some(result) = self.tolls_rx.try_iter().last() {
            // An invalid text invalidates the previous tolls: "Go" must not use stale data.
            match result {
                Ok(tolls) => {
                    self.tolls = Some(tolls);
                    self.parse_error = None;
                }
                Err(e) => {
                    self.tolls = None;
                    self.parse_error = Some(e);
                }
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mut refresh = false;
        egui::Panel::left("nav_panel")
            .resizable(false)
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.selectable_value(&mut self.page, Page::Explore, "Explore");
                ui.selectable_value(&mut self.page, Page::Map, "Map");
                ui.selectable_value(&mut self.page, Page::UpdateMatrix, "Update matrix");
                if self.source.is_remote() {
                    ui.separator();
                    let loading =
                        matches!(self.state, LoadState::Loading(_)) || self.refresh_rx.is_some();
                    refresh = ui
                        .add_enabled(!loading, egui::Button::new("Refresh prices"))
                        .clicked();
                    if self.refresh_rx.is_some() {
                        ui.spinner();
                    }
                }
            });
        if refresh {
            self.refresh(ui.ctx());
        }

        self.poll_loading(ui.ctx());
        self.poll_refresh();
        if let Some(error) = &self.refresh_error {
            let mut dismiss = false;
            egui::Panel::top("refresh_error_bar").show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        format!("Unable to refresh prices: {error}"),
                    );
                    dismiss = ui.button("Dismiss").clicked();
                });
            });
            if dismiss {
                self.refresh_error = None;
            }
        }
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
                    let rx = spawn_load(self.source.clone(), false, ui.ctx().clone());
                    self.state = LoadState::Loading(rx);
                }
            }
            LoadState::Ready(pages) => match self.page {
                Page::UpdateMatrix => {
                    pages.update_matrix.ui(
                        ui,
                        &self.json_tx,
                        self.tolls.as_mut(),
                        self.parse_error.as_deref(),
                    );
                    if let Some((entry, exit)) = pages.update_matrix.take_show_on_map()
                        && let Some(tolls) = &self.tolls
                    {
                        let ids = pages.update_matrix.matching_sections(tolls, &entry, &exit);
                        pages.map.highlight(ids);
                        self.page = Page::Map;
                    }
                }
                Page::Explore => {
                    egui::CentralPanel::default().show(ui, |ui| {
                        ui.centered_and_justified(|ui| {
                            ui.add(&mut pages.toll_explorer);
                        });
                    });
                }
                Page::Map => {
                    if pages.map.has_highlight() {
                        egui::Panel::top("map_highlight_bar").show(ui, |ui| {
                            if ui.button("Show all sections").clicked() {
                                pages.map.clear_highlight();
                            }
                        });
                    }
                    egui::CentralPanel::default().show(ui, |ui| {
                        ui.centered_and_justified(|ui| {
                            pages.map.ui(ui, self.tolls.as_ref());
                        });
                    });
                }
            },
        }
    }
}
