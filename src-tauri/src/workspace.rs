use crate::{
    error::{AppError, Result},
    library::records::AppSettings,
    storage::{atomic_json, read_json, safe_join},
};
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Clone)]
pub struct Context {
    pub root: PathBuf,
    pub device: Uuid,
    pub support: PathBuf,
    pub cache: PathBuf,
}
impl Context {
    pub fn settings(&self) -> Result<AppSettings> {
        let path = safe_join(&self.root, "settings.json")?;
        if path.try_exists()? {
            read_json(&path)
        } else {
            Ok(AppSettings::default())
        }
    }
    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        crate::library::write::coordinated(&self.root, self.device, || {
            atomic_json(&safe_join(&self.root, "settings.json")?, settings, true)
        })
    }
    pub fn library(&self) -> Result<crate::library::records::Library> {
        crate::library::load(&self.root)?.ok_or_else(||AppError::new("migration_required","Choose Organize library to review semester migration first. Your original files will be kept."))
    }
}
