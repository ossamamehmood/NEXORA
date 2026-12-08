//! NEXORA core engine.
//!
//! Everything that touches the file system, processes, the registry or power
//! settings lives here, with no UI dependency, so it can be unit tested on any
//! platform and audited in one place. The Tauri shell only forwards calls.
//!
//! Safety principles enforced across modules:
//! 1. Nothing is deleted unless the current scan produced it and it is unchanged.
//! 2. Every system change is journaled before it is applied and can be undone.
//! 3. Protected locations are derived from Windows itself, not hard-coded drive letters.

pub mod cleaner;
pub mod fsutil;
pub mod gaming;
pub mod monitoring;
pub mod platform;
pub mod security;
pub mod storage;
pub mod system;
pub mod update;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Directory where NEXORA keeps its own data (settings, quarantine, journals).
pub fn data_dir() -> std::path::PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("NEXORA")
}
