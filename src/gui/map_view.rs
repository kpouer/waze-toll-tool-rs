use egui::{Color32, Context, Response, Sense, Stroke, Ui};
use std::collections::HashSet;
use walkers::sources::{Attribution, TileSource};
use walkers::{HttpTiles, MapMemory, Plugin, Position, Projector, TileId};
use waze_toll_model::Tolls;

pub(crate) struct MapView {
    tiles: HttpTiles,
    map_memory: MapMemory,
    position: Position,
    /// Bounding box (min lon, min lat, max lon, max lat) the view was last fitted to.
    fitted_bounds: Option<[f64; 4]>,
    /// Ids of the sections drawn in red (the view is fitted on them).
    highlighted: HashSet<String>,
}

impl MapView {
    pub(crate) fn new(egui_ctx: &Context) -> Self {
        let mut map_memory = MapMemory::default();
        map_memory.set_zoom(12.0).ok();
        Self {
            tiles: HttpTiles::new(Waze, egui_ctx.to_owned()),
            map_memory,
            position: Position::new(2.305749, 48.858904),
            fitted_bounds: None,
            highlighted: HashSet::new(),
        }
    }

    pub(crate) fn highlight(&mut self, section_ids: HashSet<String>) {
        self.highlighted = section_ids;
        // Force a new fit even if the bounds are unchanged.
        self.fitted_bounds = None;
    }

    pub(crate) fn has_highlight(&self) -> bool {
        !self.highlighted.is_empty()
    }

    pub(crate) fn clear_highlight(&mut self) {
        self.highlight(HashSet::new());
    }

    pub(crate) fn ui(&mut self, ui: &mut Ui, tolls: Option<&Tolls>) -> Response {
        let highlighted = &self.highlighted;
        let bounds = tolls.and_then(|t| {
            section_bounds(t, |s| highlighted.contains(&s.section_id))
                .or_else(|| section_bounds(t, |_| true))
        });
        if bounds != self.fitted_bounds {
            if let Some(bounds) = bounds {
                self.fit(bounds, ui.available_size());
            }
            self.fitted_bounds = bounds;
        }
        let map = walkers::Map::new(Some(&mut self.tiles), &mut self.map_memory, self.position)
            .with_plugin(SectionsPlugin {
                tolls,
                highlighted: &self.highlighted,
            })
            .zoom_gesture(true)
            .double_click_to_zoom(true)
            .zoom_with_ctrl(true)
            .zoom_with_ctrl(false);
        ui.add(map)
    }

    /// Center the map and pick the zoom so that `bounds` fills the `size` viewport.
    fn fit(&mut self, [min_lon, min_lat, max_lon, max_lat]: [f64; 4], size: egui::Vec2) {
        const TILE_SIZE: f64 = 256.0;
        const MARGIN: f64 = 0.9;
        let (x0, y1) = mercator(min_lon, min_lat);
        let (x1, y0) = mercator(max_lon, max_lat);
        let (dx, dy) = ((x1 - x0).max(1e-9), (y1 - y0).max(1e-9));
        let zoom_x = (f64::from(size.x) * MARGIN / (TILE_SIZE * dx)).log2();
        let zoom_y = (f64::from(size.y) * MARGIN / (TILE_SIZE * dy)).log2();
        let zoom = zoom_x.min(zoom_y).clamp(1.0, 16.0);
        self.map_memory.set_zoom(zoom).ok();
        let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let lon = mx * 360.0 - 180.0;
        let lat = (std::f64::consts::PI * (1.0 - 2.0 * my))
            .sinh()
            .atan()
            .to_degrees();
        self.map_memory.center_at(Position::new(lon, lat));
    }
}

/// Web mercator normalized coordinates (0..1) of a lon/lat in degrees.
fn mercator(lon: f64, lat: f64) -> (f64, f64) {
    let x = (lon + 180.0) / 360.0;
    let lat = lat.to_radians();
    let y = (1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / std::f64::consts::PI) / 2.0;
    (x, y)
}

/// Valid `[lon, lat]` of a section, ignoring missing or zeroed locations.
fn section_position(section: &waze_toll_model::Section) -> Option<(f64, f64)> {
    let [lon, lat] = section.location.as_deref()? else {
        return None;
    };
    (*lon != 0.0 || *lat != 0.0).then_some((f64::from(*lon), f64::from(*lat)))
}

fn section_bounds(
    tolls: &Tolls,
    keep: impl Fn(&waze_toll_model::Section) -> bool,
) -> Option<[f64; 4]> {
    tolls
        .tolls
        .iter()
        .flat_map(|toll| &toll.sections)
        .filter(|s| keep(s))
        .filter_map(section_position)
        .fold(None, |acc, (lon, lat)| {
            Some(match acc {
                None => [lon, lat, lon, lat],
                Some([a, b, c, d]) => [a.min(lon), b.min(lat), c.max(lon), d.max(lat)],
            })
        })
}

/// Draws a blue circle at the location of every toll section.
const RADIUS: f32 = 5.0;

struct SectionsPlugin<'a> {
    tolls: Option<&'a Tolls>,
    highlighted: &'a HashSet<String>,
}

impl Plugin for SectionsPlugin<'_> {
    fn run(
        self: Box<Self>,
        ui: &mut Ui,
        response: &Response,
        projector: &Projector,
        _map_memory: &MapMemory,
    ) {
        let Some(tolls) = self.tolls else { return };
        let painter = ui.painter_at(projector.map_rect());
        let fill = Color32::from_rgba_unmultiplied(30, 100, 255, 160);
        let stroke = Stroke::new(1.5, Color32::from_rgb(10, 50, 200));
        let pointer = response.hover_pos();
        let mut hovered = None;
        let mut red = Vec::new();
        for (toll, section) in tolls
            .tolls
            .iter()
            .flat_map(|toll| toll.sections.iter().map(move |s| (toll, s)))
        {
            let Some((lon, lat)) = section_position(section) else {
                continue;
            };
            let center = projector.project(Position::new(lon, lat)).to_pos2();
            if self.highlighted.contains(&section.section_id) {
                red.push(center);
            } else {
                painter.circle(center, RADIUS, fill, stroke);
            }
            if pointer.is_some_and(|p| p.distance(center) <= RADIUS + 2.0) {
                hovered = Some((center, toll, section));
            }
        }
        // Drawn last, bigger, so they stay visible above the blue circles.
        for center in red {
            painter.circle(
                center,
                RADIUS + 2.0,
                Color32::from_rgba_unmultiplied(255, 0, 0, 220),
                Stroke::new(2.0, Color32::from_rgb(140, 0, 0)),
            );
        }
        if let Some((center, toll, section)) = hovered {
            painter.circle_stroke(center, RADIUS + 2.0, Stroke::new(2.0, Color32::WHITE));
            let rect = egui::Rect::from_center_size(center, egui::Vec2::splat(2.0 * RADIUS));
            let id = ui.scope_id().with(("section", &section.section_id));
            ui.interact(rect, id, Sense::hover()).on_hover_ui(|ui| {
                ui.strong(&section.section_id);
                if !section.section_local_name.is_empty() {
                    ui.label(&section.section_local_name);
                }
                let road = if section.road_local_name.is_empty() {
                    &toll.road_local_name
                } else {
                    &section.road_local_name
                };
                if !road.is_empty() {
                    ui.label(road);
                }
            });
        }
    }
}

pub struct Waze;

impl TileSource for Waze {
    fn tile_url(&self, tile_id: TileId) -> String {
        format!(
            "https://www.waze.com/row-tiles/live/base/{}/{}/{}/tile.png?highres=true",
            tile_id.zoom, tile_id.x, tile_id.y
        )
    }

    fn attribution(&self) -> Attribution {
        Attribution {
            text: "Waze",
            url: "https://www.waze.com/fr/live-map",
            logo_light: None,
            logo_dark: None,
        }
    }
}
