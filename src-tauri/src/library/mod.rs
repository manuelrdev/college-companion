pub mod migration;
pub mod records;
pub mod write;

use crate::{
    error::{AppError, Result},
    records::RevisionRecord,
    storage::{read_json, safe_join},
};
use records::{Library, Semester, SemesterStatus};
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub fn load(root: &Path) -> Result<Option<Library>> {
    let path = safe_join(root, "library.json")?;
    if !path.try_exists()? {
        return Ok(None);
    }
    let library: Library = read_json(&path)?;
    library.validate()?;
    Ok(Some(library))
}
pub fn semesters(root: &Path, library: &Library) -> Result<Vec<(String, Semester)>> {
    let mut ids = std::collections::HashSet::new();
    let mut result = vec![];
    for path in &library.semesters {
        let semester: Semester = read_json(&safe_join(root, &format!("{path}/semester.json"))?)?;
        semester.validate()?;
        if !ids.insert(semester.id) {
            return Err(AppError::new(
                "invalid_library",
                "Two semesters share an identity. Neither has been changed.",
            ));
        }
        result.push((path.clone(), semester));
    }
    for class in &library.classes {
        if let Some(id) = class.semester_id {
            let (path, _) = result.iter().find(|(_, s)| s.id == id).ok_or_else(|| {
                AppError::new("invalid_library", "A class references a missing semester.")
            })?;
            if !class.path.starts_with(&format!("{path}/classes/")) {
                return Err(AppError::new(
                    "invalid_library",
                    "A class is outside its semester.",
                ));
            }
        }
    }
    Ok(result)
}
pub fn workspace_path(
    root: &Path,
    library: &Library,
    semester_id: Option<Uuid>,
) -> Result<PathBuf> {
    match semester_id {
        Some(id) => {
            let (path, semester) = semesters(root, library)?
                .into_iter()
                .find(|(_, s)| s.id == id)
                .ok_or_else(|| AppError::new("unknown_semester", "Choose a semester first."))?;
            if semester.status == SemesterStatus::Archived {
                return Err(archived());
            }
            safe_join(root, &format!("{path}/classes"))
        }
        None => safe_join(root, "self-study"),
    }
}
pub fn archived() -> AppError {
    AppError::new(
        "archived_semester",
        "This semester is read-only. Reopen it for editing in Past semesters first.",
    )
}
pub fn containing(root: &Path) -> Result<Option<PathBuf>> {
    // Only inspect ancestors, never search unrelated folders.
    for parent in root.ancestors() {
        if parent.join("library.json").try_exists()? {
            return Ok(Some(parent.to_path_buf()));
        }
    }
    Ok(None)
}
pub fn ensure_writable_class(class_root: &Path) -> Result<()> {
    if let Some(root) = containing(class_root)? {
        let library =
            load(&root)?.ok_or_else(|| AppError::new("invalid_library", "Reopen this library."))?;
        let relative = class_root
            .strip_prefix(&root)
            .map_err(|_| AppError::new("unsafe_path", "The class is outside this library."))?
            .to_string_lossy()
            .replace('\\', "/");
        let membership = library.classes.iter().find(|c| c.path == relative)
            .ok_or_else(|| AppError::new("class_not_managed", "This is an original or unregistered class folder. Open its migrated copy to study."))?;
        if let Some(id) = membership.semester_id {
            if semesters(&root, &library)?
                .iter()
                .any(|(_, s)| s.id == id && s.status == SemesterStatus::Archived)
            {
                return Err(archived());
            }
        }
    }
    Ok(())
}
