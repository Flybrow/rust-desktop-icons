mod capture;
mod host;

pub use capture::{Rect, capture_rect, paint_desktop_dc};
pub use host::{stamp, watch};
