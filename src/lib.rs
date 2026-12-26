pub mod app;
pub mod assets;
pub mod config;
pub mod platform;
pub mod sim;
pub mod ui;

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
