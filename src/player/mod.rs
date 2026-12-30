mod camera;
mod child;
mod engine;
pub mod extra;
mod film;
mod gpu;
mod hub;
mod live;
mod mpv;
mod orders;
mod pane;
mod stage;
mod web;

pub use child::run;
pub use hub::{Heard, WM_PLAYER, gone, send, stop};
pub use orders::{News, Order, Place, Size, Start, What};
pub use stage::{Spot, Stage};

pub const ARG: &str = "--player";
pub const FOLDERS: [&str; 2] = [extra::FOLDER, web::FOLDER];

pub fn forget_web() {
    let folder = crate::store::root().join(web::FOLDER);
    if folder.is_dir() {
        std::thread::spawn(move || std::fs::remove_dir_all(folder));
    }
}
