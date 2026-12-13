pub mod api;
pub mod audio;
pub mod catalog;
pub mod controller;
pub mod http;
pub(crate) mod media_file;
pub mod player;
pub mod search_rows;
pub mod storage;
pub mod types;
pub mod view_model;
mod ytdlp;

pub(crate) fn prefetch_ytdlp() {
    ytdlp::spawn_background_update();
}
