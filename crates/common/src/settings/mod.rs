//! Native Windows Settings. This edition keeps Explorer running throughout the session.
mod explorer;
pub use explorer::{explorer_comes, explorer_shell, mark_autostart_done};

/// Dispatch directly through the normal shell association. Never start a desktop,
/// finish another process or change how Explorer starts when a Settings page opens.
pub fn open(uri: &str) {
    if uri.starts_with("ms-settings:") {
        crate::launch::program(uri);
    }
}
