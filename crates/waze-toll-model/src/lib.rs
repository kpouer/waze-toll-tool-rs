//! Waze toll data model, mirroring the JSON format used by Waze.

mod entry_exit_matrix;
mod section;
mod segment;
mod toll;

pub use entry_exit_matrix::EntryExitMatrix;
pub use section::{Section, Sections};
pub use segment::Segment;
pub use toll::{Toll, Tolls};
