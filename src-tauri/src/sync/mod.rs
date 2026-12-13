pub mod engine;
pub mod lan;
pub mod resume;
pub mod runtime;
use std::sync::{Arc, OnceLock};
static WAKE: OnceLock<Arc<tokio::sync::Notify>> = OnceLock::new();
pub fn notifier() -> Arc<tokio::sync::Notify> {
    WAKE.get_or_init(|| Arc::new(tokio::sync::Notify::new()))
        .clone()
}
pub fn wake() {
    notifier().notify_one();
}
