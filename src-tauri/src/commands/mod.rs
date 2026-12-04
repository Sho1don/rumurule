//! Tauri command handlers. Each module is a thin bridge over `rumurule-core`.

pub mod about;
pub mod apps;
pub mod links;
pub mod ping;
pub mod profiles;
pub mod settings;
#[cfg(target_os = "android")]
pub mod tile;
pub mod tunnel;
pub mod update;
