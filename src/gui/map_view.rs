use egui::{Context, Response, Ui, Widget};
use walkers::sources::{Attribution, TileSource};
use walkers::{HttpTiles, MapMemory, Position, TileId};

pub(crate) struct MapView {
    tiles: HttpTiles,
    map_memory: MapMemory,
    position: Position,
}

impl MapView {
    pub(crate) fn new(egui_ctx: &Context) -> Self {
        let mut map_memory = MapMemory::default();
        map_memory.set_zoom(12.0).ok();
        Self {
            tiles: HttpTiles::new(Waze, egui_ctx.to_owned()),
            map_memory,
            position: Position::new(2.305749, 48.858904),
        }
    }
}

impl Widget for &mut MapView {
    fn ui(self, ui: &mut Ui) -> Response {
        ui.add(
            walkers::Map::new(Some(&mut self.tiles), &mut self.map_memory, self.position)
                .zoom_gesture(true)
                .double_click_to_zoom(true)
                .zoom_with_ctrl(true)
                .zoom_with_ctrl(false),
        )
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
