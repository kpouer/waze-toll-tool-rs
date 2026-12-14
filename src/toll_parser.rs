use egui::Context;
use log::{error, info};
use std::sync::mpsc::Receiver;
use std::sync::mpsc::Sender;
use waze_toll_model::Tolls;

pub(crate) struct TollParser {
    tolls_tx: Sender<Result<Tolls, String>>,
    json_rx: Receiver<String>,
    ctx: Context,
}

impl TollParser {
    pub fn new(
        tolls_tx: Sender<Result<Tolls, String>>,
        json_rx: Receiver<String>,
        ctx: Context,
    ) -> Self {
        Self {
            tolls_tx,
            json_rx,
            ctx,
        }
    }

    /// Natively, parses on a background thread.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn start(self) {
        std::thread::spawn(move || {
            while let Ok(json) = self.json_rx.recv() {
                if !self.handle(json) {
                    break;
                }
            }
        });
    }

    /// On the web there are no threads: parses the pending text (if any) on the calling thread.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn pump(&self) {
        if let Ok(json) = self.json_rx.try_recv() {
            self.handle(json);
        }
    }

    /// Parses the latest text and sends the result. Returns `false` when nobody listens anymore.
    fn handle(&self, mut json: String) -> bool {
        // Skip intermediate versions: only the latest text is worth parsing.
        while let Ok(newer) = self.json_rx.try_recv() {
            json = newer;
        }
        info!("Received json of length {}", json.len());
        let result = serde_json::from_str(&json).map_err(|e| {
            error!("Failed to parse json: {e}");
            e.to_string()
        });
        if self.tolls_tx.send(result).is_err() {
            return false;
        }
        // Wake the UI up, otherwise the result waits for the next input event.
        self.ctx.request_repaint();
        true
    }
}
