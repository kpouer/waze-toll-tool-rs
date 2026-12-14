use log::{error, info};
use std::sync::mpsc::Receiver;
use std::sync::mpsc::Sender;
use waze_toll_model::Tolls;

pub(crate) struct TollParser {
    tolls_tx: Sender<Tolls>,
    json_rx: Receiver<String>,
}

impl TollParser {
    pub fn new(tolls_tx: Sender<Tolls>, json_rx: Receiver<String>) -> Self {
        Self { tolls_tx, json_rx }
    }

    pub(crate) fn start(self) {
        std::thread::spawn(move || {
            while let Ok(mut json) = self.json_rx.recv() {
                // Skip intermediate versions: only the latest text is worth parsing.
                while let Ok(newer) = self.json_rx.try_recv() {
                    json = newer;
                }
                info!("Received json of length {}", json.len());
                match serde_json::from_str(&json) {
                    Ok(tolls) => self.tolls_tx.send(tolls).unwrap(),
                    Err(e) => error!("Failed to parse json: {e}"),
                }
            }
        });
    }
}
