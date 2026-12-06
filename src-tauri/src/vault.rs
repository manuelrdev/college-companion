use crate::{
    error::{AppError, Result},
    records::*,
    storage::{atomic_json, read_json, safe_join, write_revision},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ClassLocation {
    id: Uuid,
    path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Settings {
    schema_version: u32,
    device_id: Uuid,
    root: Option<PathBuf>,
    classes: Vec<ClassLocation>,
    active_class_id: Option<Uuid>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            device_id: Uuid::new_v4(),
            root: None,
            classes: vec![],
            active_class_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RootSelection {
    pub handle: String,
    pub display_path: String,
    pub existing_profile: Option<Profile>,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderSelection {
    pub handle: String,
    pub display_path: String,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassSummary {
    pub id: Uuid,
    pub title: String,
    pub course_code: String,
    pub description: String,
    pub accent: Accent,
    pub display_path: String,
    pub chapter_count: usize,
    pub proposition_count: usize,
    pub chain_count: usize,
    pub session_count: usize,
    pub index_ready: bool,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    pub profile: Option<Profile>,
    pub root_path: Option<String>,
    pub classes: Vec<ClassSummary>,
    pub active_class_id: Option<Uuid>,
    pub warnings: Vec<String>,
    pub app_version: String,
}

pub struct VaultService {
    support: PathBuf,
    cache: PathBuf,
    settings: Settings,
    pending_roots: HashMap<String, PathBuf>,
    pending_class_parents: HashMap<String, PathBuf>,
    recovery_warning: Option<String>,
}

impl VaultService {
    pub fn chat_context(&self, class_id: Uuid) -> Result<(PathBuf, Profile, ClassRecord, Uuid)> {
        let path = self.class_path(class_id)?;
        let root = self.require_root()?;
        let profile = self.read_profile(&root)?.ok_or_else(|| {
            AppError::new(
                "missing_profile",
                "Reopen your learner profile before chatting.",
            )
        })?;
        Ok((
            path.clone(),
            profile,
            Self::load_class(&path)?,
            self.settings.device_id,
        ))
    }
    pub fn new(support: PathBuf, cache: PathBuf) -> Result<Self> {
        fs::create_dir_all(&support)?;
        fs::create_dir_all(&cache)?;
        let settings_path = support.join("settings.json");
        let mut recovery_warning = None;
        let settings = if settings_path.try_exists()? {
            match read_json::<Settings>(&settings_path).and_then(|settings| {
                validate_version(settings.schema_version)?;
                Ok(settings)
            }) {
                Ok(settings) => settings,
                Err(_) => {
                    // Preserve the exact invalid file before allowing local settings to be recreated.
                    fs::copy(
                        &settings_path,
                        support.join(format!("settings-recovery-{}.json", Uuid::new_v4())),
                    )?;
                    recovery_warning = Some("Local settings could not be loaded. A recovery copy was kept. Choose your library folder to reopen your data.".into());
                    Settings::default()
                }
            }
        } else {
            Settings::default()
        };
        Ok(Self {
            support,
            cache,
            settings,
            pending_roots: HashMap::new(),
            pending_class_parents: HashMap::new(),
            recovery_warning,
        })
    }

    fn save_settings(&self) -> Result<()> {
        atomic_json(&self.support.join("settings.json"), &self.settings, true)
    }

    pub fn choose_root(&mut self, selected: &Path) -> Result<RootSelection> {
        let selected = fs::canonicalize(selected)?;
        if !selected.is_dir() {
            return Err(AppError::new(
                "invalid_folder",
                "Choose a folder for your library.",
            ));
        }
        let root = if selected
            .file_name()
            .is_some_and(|name| name == "College Companion")
            || selected.join("profile.json").try_exists()?
        {
            selected
        } else {
            safe_join(&selected, "College Companion")?
        };
        let existing_profile = if root.try_exists()? {
            self.read_profile(&root)?
        } else {
            None
        };
        let handle = Uuid::new_v4().to_string();
        // A small bounded set lets a canceled wizard choose again without retaining unlimited paths.
        if self.pending_roots.len() >= 8 {
            self.pending_roots.clear();
        }
        self.pending_roots.insert(handle.clone(), root.clone());
        Ok(RootSelection {
            handle,
            display_path: root.display().to_string(),
            existing_profile,
        })
    }

    fn selected_root(&self, handle: &str) -> Result<PathBuf> {
        self.pending_roots.get(handle).cloned().ok_or_else(|| {
            AppError::new(
                "selection_expired",
                "Choose the library folder again to continue.",
            )
        })
    }

    fn read_profile(&self, root: &Path) -> Result<Option<Profile>> {
        let path = safe_join(root, "profile.json")?;
        if !path.try_exists()? {
            return Ok(None);
        }
        let profile: Profile = read_json(&path)?;
        profile.validate()?;
        Ok(Some(profile))
    }

    pub fn finish_onboarding(&mut self, handle: &str, input: ProfileInput) -> Result<Bootstrap> {
        input.validate()?;
        let root = self.selected_root(handle)?;
        if root.try_exists()? {
            if fs::symlink_metadata(&root)?.file_type().is_symlink() {
                return Err(AppError::new(
                    "unsafe_path",
                    "Choose the original library folder instead of a link.",
                ));
            }
            if self.read_profile(&root)?.is_some() {
                return Err(AppError::new("profile_exists", "This library already has a profile. Choose the folder again and use Open existing library."));
            }
        }
        fs::create_dir_all(&root)?;
        let profile = Profile::new(input, self.settings.device_id)?;
        write_revision(&root, "profile.json", &profile, None)?;
        self.adopt_root(root)?;
        self.pending_roots.remove(handle);
        self.bootstrap()
    }

    pub fn open_library(&mut self, handle: &str) -> Result<Bootstrap> {
        let root = self.selected_root(handle)?;
        self.read_profile(&root)?.ok_or_else(|| {
            AppError::new(
                "missing_profile",
                "This folder does not contain a learner profile.",
            )
        })?;
        self.adopt_root(root)?;
        self.pending_roots.remove(handle);
        self.bootstrap()
    }

    fn adopt_root(&mut self, root: PathBuf) -> Result<()> {
        if self.settings.root.as_ref() != Some(&root) {
            self.settings.classes.clear();
            self.settings.active_class_id = None;
        }
        self.settings.root = Some(root);
        self.recovery_warning = None;
        self.save_settings()
    }

    fn require_root(&self) -> Result<PathBuf> {
        let root =
            self.settings.root.clone().ok_or_else(|| {
                AppError::new("setup_required", "Create or open your library first.")
            })?;
        self.read_profile(&root)?.ok_or_else(|| {
            AppError::new(
                "missing_profile",
                "Your library profile is unavailable. Choose the library folder to recover it.",
            )
        })?;
        Ok(root)
    }

    fn load_class(path: &Path) -> Result<ClassRecord> {
        let file = safe_join(path, "class.json")?;
        let record: ClassRecord = read_json(&file)?;
        record.validate()?;
        // Validate the storage subtrees, even if they are not used until a later batch.
        for child in [
            "syllabus",
            "chapters",
            "sessions",
            "memory",
            "memory/propositions",
            "memory/chains",
            ".history",
            "conflicts",
        ] {
            let candidate = safe_join(path, child)?;
            if candidate.try_exists()? && !candidate.is_dir() {
                return Err(AppError::new(
                    "invalid_folder",
                    format!("The class's {child} path must be a folder."),
                ));
            }
        }
        Ok(record)
    }

    pub fn bootstrap(&mut self) -> Result<Bootstrap> {
        let mut warnings: Vec<String> = self.recovery_warning.iter().cloned().collect();
        let profile = match self.settings.root.as_ref() {
            Some(root) => match self.read_profile(root) {
                Ok(Some(profile)) => Some(profile),
                Ok(None) => {
                    warnings.push("Your library profile is missing. Choose an existing library or create a new one.".into());
                    None
                }
                Err(error) => {
                    warnings.push(format!("Your library is unavailable: {}", error.message));
                    None
                }
            },
            None => None,
        };
        let mut candidates = self.settings.classes.clone();
        if profile.is_some() {
            if let Some(root) = &self.settings.root {
                for entry in fs::read_dir(root)? {
                    let entry = entry?;
                    if entry.file_type()?.is_dir()
                        && !entry.file_name().to_string_lossy().starts_with('.')
                        && entry.path().join("class.json").try_exists()?
                        && !candidates.iter().any(|c| c.path == entry.path())
                    {
                        match Self::load_class(&entry.path()) {
                            Ok(record) => candidates.push(ClassLocation {
                                id: record.id,
                                path: entry.path(),
                            }),
                            Err(error) => warnings.push(format!(
                                "{}: {}",
                                entry.file_name().to_string_lossy(),
                                error.message
                            )),
                        }
                    }
                }
            }
        }
        let mut classes = vec![];
        let mut ids = HashSet::new();
        if profile.is_some() {
            for location in &candidates {
                match Self::load_class(&location.path) {
                    Ok(record) if record.id == location.id => {
                        if !ids.insert(record.id) {
                            warnings.push(format!("Two folders have the same class ID for {}. Only one is shown; neither was changed.", record.title));
                            continue;
                        }
                        let index_ready = match crate::index::initialize(&self.cache, &record) {
                            Ok(()) => true,
                            Err(error) => {
                                warnings.push(error.message);
                                false
                            }
                        };
                        classes.push(ClassSummary {
                            id: record.id,
                            title: record.title,
                            course_code: record.course_code,
                            description: record.description,
                            accent: record.accent,
                            display_path: location.path.display().to_string(),
                            chapter_count: record.chapters.len(),
                            proposition_count: count_files(
                                &location.path,
                                "memory/propositions",
                                "md",
                            )?,
                            chain_count: count_files(&location.path, "memory/chains", "md")?,
                            session_count: count_files(&location.path, "sessions", "json")?,
                            index_ready,
                        });
                    }
                    Ok(_) => warnings.push(
                        "A registered class ID changed. Open that class folder again to review it."
                            .into(),
                    ),
                    Err(error) => {
                        warnings.push(format!("A class folder is unavailable: {}", error.message))
                    }
                }
            }
        }
        classes.sort_by_key(|class| class.title.to_lowercase());
        self.settings.classes = candidates;
        let active = self
            .settings
            .active_class_id
            .filter(|id| classes.iter().any(|class| class.id == *id))
            .or_else(|| classes.first().map(|class| class.id));
        Ok(Bootstrap {
            profile,
            root_path: self.settings.root.as_ref().map(|p| p.display().to_string()),
            classes,
            active_class_id: active,
            warnings,
            app_version: env!("CARGO_PKG_VERSION").into(),
        })
    }

    pub fn choose_class_parent(&mut self, selected: &Path) -> Result<FolderSelection> {
        self.require_root()?;
        let path = fs::canonicalize(selected)?;
        if !path.is_dir() {
            return Err(AppError::new(
                "invalid_folder",
                "Choose a folder for this class.",
            ));
        }
        let handle = Uuid::new_v4().to_string();
        if self.pending_class_parents.len() >= 8 {
            self.pending_class_parents.clear();
        }
        self.pending_class_parents
            .insert(handle.clone(), path.clone());
        Ok(FolderSelection {
            handle,
            display_path: path.display().to_string(),
        })
    }

    pub fn create_class(
        &mut self,
        input: ClassInput,
        parent_handle: Option<&str>,
    ) -> Result<Bootstrap> {
        let default_root = self.require_root()?;
        let root = match parent_handle {
            Some(handle) => self
                .pending_class_parents
                .get(handle)
                .cloned()
                .ok_or_else(|| {
                    AppError::new("selection_expired", "Choose the class folder again.")
                })?,
            None => default_root,
        };
        let record = ClassRecord::new(input, self.settings.device_id)?;
        let slug = slug(&record.title);
        let folder = format!("{}--{}", slug, &record.id.to_string()[..8]);
        let destination = safe_join(&root, &folder)?;
        let staging = safe_join(&root, &format!(".cc-new-{}", record.id))?;
        fs::create_dir(&staging)?;
        let prepare = || -> Result<()> {
            for relative in [
                "syllabus",
                "chapters",
                "sessions",
                "memory/propositions",
                "memory/chains",
                "conflicts",
            ] {
                fs::create_dir_all(safe_join(&staging, relative)?)?;
            }
            write_revision(&staging, "class.json", &record, None)?;
            atomic_json(
                &safe_join(&staging, "memory/graph-layout.json")?,
                &serde_json::json!({"schemaVersion":1,"clusters":[],"positions":{},"preferences":{}}),
                false,
            )?;
            if destination.try_exists()? {
                return Err(AppError::new(
                    "folder_exists",
                    "This class folder already exists. Open it instead.",
                ));
            }
            fs::rename(&staging, &destination)?;
            Ok(())
        };
        if let Err(error) = prepare() {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }
        self.settings.classes.push(ClassLocation {
            id: record.id,
            path: destination,
        });
        self.settings.active_class_id = Some(record.id);
        if let Some(handle) = parent_handle {
            self.pending_class_parents.remove(handle);
        }
        self.save_settings()?;
        self.bootstrap()
    }

    pub fn open_class(&mut self, path: &Path) -> Result<Bootstrap> {
        self.require_root()?;
        let path = fs::canonicalize(path)?;
        let record = Self::load_class(&path)?;
        if let Some(known) = self.settings.classes.iter().find(|c| c.id == record.id) {
            if known.path != path && known.path.try_exists()? {
                return Err(AppError::new("duplicate_class", "Another folder with this class ID is already registered. Its files have not been changed."));
            }
        }
        self.settings.classes.retain(|c| c.id != record.id);
        self.settings.classes.push(ClassLocation {
            id: record.id,
            path,
        });
        self.settings.active_class_id = Some(record.id);
        self.save_settings()?;
        self.bootstrap()
    }

    pub fn select_class(&mut self, id: Uuid) -> Result<Bootstrap> {
        self.class_path(id)?;
        self.settings.active_class_id = Some(id);
        self.save_settings()?;
        self.bootstrap()
    }

    pub fn class_path(&self, id: Uuid) -> Result<PathBuf> {
        self.require_root()?;
        let location = self
            .settings
            .classes
            .iter()
            .find(|c| c.id == id)
            .ok_or_else(|| {
                AppError::new("unknown_class", "Open the class folder before using it.")
            })?;
        let record = Self::load_class(&location.path)?;
        if record.id != id {
            return Err(AppError::new(
                "unknown_class",
                "The class identity changed. Open its folder again.",
            ));
        }
        Ok(location.path.clone())
    }

    pub fn reveal_path(&self, id: Option<Uuid>) -> Result<PathBuf> {
        match id {
            Some(id) => self.class_path(id),
            None => self.require_root(),
        }
    }

    pub fn update_profile(&mut self, input: ProfileInput, expected: Uuid) -> Result<Bootstrap> {
        input.validate()?;
        let root = self.require_root()?;
        let previous = self
            .read_profile(&root)?
            .ok_or_else(|| AppError::new("missing_profile", "The learner profile is missing."))?;
        let mut next = Profile::new(input, self.settings.device_id)?;
        next.id = previous.id;
        next.created_at = previous.created_at;
        next.parent_revision_ids = vec![expected];
        write_revision(&root, "profile.json", &next, Some(expected))?;
        self.bootstrap()
    }
}

fn slug(title: &str) -> String {
    let text: String = title
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let result = text
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if result.is_empty() {
        "class".into()
    } else {
        result
            .chars()
            .take(60)
            .collect::<String>()
            .trim_end_matches('-')
            .into()
    }
}
fn count_files(root: &Path, relative: &str, extension: &str) -> Result<usize> {
    let path = safe_join(root, relative)?;
    if !path.try_exists()? {
        return Ok(0);
    }
    let mut count = 0;
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        if entry.file_type()?.is_file()
            && entry.path().extension().is_some_and(|ext| ext == extension)
        {
            count += 1;
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::tests::input;

    #[test]
    fn onboarding_class_creation_restart_and_cache_rebuild() {
        let env = tempfile::tempdir().unwrap();
        let support = env.path().join("support");
        let cache = env.path().join("cache");
        let parent = env.path().join("chosen");
        fs::create_dir(&parent).unwrap();
        let mut service = VaultService::new(support.clone(), cache.clone()).unwrap();
        let chosen = service.choose_root(&parent).unwrap();
        let bootstrap = service.finish_onboarding(&chosen.handle, input()).unwrap();
        assert_eq!(bootstrap.profile.unwrap().name, "Test Learner");
        let created = service
            .create_class(
                ClassInput {
                    title: "Physics / 101".into(),
                    course_code: "PHY 101".into(),
                    description: "Synthetic test class".into(),
                    accent: Accent::Indigo,
                },
                None,
            )
            .unwrap();
        let class = &created.classes[0];
        assert!(class.index_ready);
        let class_id = class.id;
        let class_root = PathBuf::from(&class.display_path);
        assert!(class_root.join("memory/propositions").is_dir());
        assert!(!class_root.join("search.sqlite").exists());
        assert!(class_root.starts_with(fs::canonicalize(parent.join("College Companion")).unwrap()));
        let index =
            rusqlite::Connection::open(cache.join(format!("indexes/{class_id}/search.sqlite")))
                .unwrap();
        let count: i64 = index
            .query_row(
                "SELECT count(*) FROM content_fts WHERE content_fts MATCH 'Physics'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);
        drop(index);
        drop(service);
        fs::remove_dir_all(&cache).unwrap();
        let mut reopened = VaultService::new(support, cache).unwrap();
        let bootstrap = reopened.bootstrap().unwrap();
        assert_eq!(bootstrap.active_class_id, Some(class_id));
        assert!(bootstrap.classes[0].index_ready);
        assert_eq!(bootstrap.profile.unwrap().major_or_course, "Physics");
        let mut changed = input();
        changed.name = "Changed".into();
        let previous = reopened.bootstrap().unwrap().profile.unwrap();
        reopened
            .update_profile(changed.clone(), previous.revision_id)
            .unwrap();
        assert_eq!(
            reopened
                .update_profile(changed, previous.revision_id)
                .unwrap_err()
                .code,
            "revision_conflict"
        );
        let cache_path = reopened
            .cache
            .join(format!("indexes/{class_id}/search.sqlite"));
        fs::write(&cache_path, "synthetic corrupt database").unwrap();
        assert!(reopened.bootstrap().unwrap().classes[0].index_ready);
    }

    #[test]
    fn existing_library_can_be_recovered_without_overwriting_profile() {
        let env = tempfile::tempdir().unwrap();
        let mut first =
            VaultService::new(env.path().join("a"), env.path().join("cache-a")).unwrap();
        let chosen = first.choose_root(env.path()).unwrap();
        let before = first
            .finish_onboarding(&chosen.handle, input())
            .unwrap()
            .profile
            .unwrap();
        let mut second =
            VaultService::new(env.path().join("b"), env.path().join("cache-b")).unwrap();
        let selection = second
            .choose_root(&env.path().join("College Companion"))
            .unwrap();
        assert!(selection.existing_profile.is_some());
        assert_eq!(
            second
                .finish_onboarding(&selection.handle, input())
                .unwrap_err()
                .code,
            "profile_exists"
        );
        assert_eq!(
            second
                .open_library(&selection.handle)
                .unwrap()
                .profile
                .unwrap()
                .revision_id,
            before.revision_id
        );
    }

    #[test]
    fn invalid_settings_and_invalid_classes_are_preserved() {
        let env = tempfile::tempdir().unwrap();
        let support = env.path().join("support");
        fs::create_dir(&support).unwrap();
        fs::write(support.join("settings.json"), "broken settings").unwrap();
        let mut service = VaultService::new(support.clone(), env.path().join("cache")).unwrap();
        assert!(!service.bootstrap().unwrap().warnings.is_empty());
        assert_eq!(
            fs::read_to_string(support.join("settings.json")).unwrap(),
            "broken settings"
        );
        assert!(fs::read_dir(support).unwrap().count() >= 2);
        let selected = service.choose_root(env.path()).unwrap();
        service
            .finish_onboarding(&selected.handle, input())
            .unwrap();
        let invalid = env.path().join("College Companion/broken-class");
        fs::create_dir(&invalid).unwrap();
        fs::write(invalid.join("class.json"), "{bad}").unwrap();
        let boot = service.bootstrap().unwrap();
        assert!(!boot.warnings.is_empty());
        assert!(boot.classes.is_empty());
        assert_eq!(
            fs::read_to_string(invalid.join("class.json")).unwrap(),
            "{bad}"
        );
        assert!(service.class_path(Uuid::new_v4()).is_err());
    }
}
