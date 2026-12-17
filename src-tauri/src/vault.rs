use crate::{
    error::{AppError, Result},
    library::{
        self,
        records::{Membership, Semester, SemesterInput, SemesterStatus},
    },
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

// Forward compatible: a newer build may add fields. They are kept on save rather
// than rejected, so moving between versions never resets local settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    schema_version: u32,
    device_id: Uuid,
    root: Option<PathBuf>,
    classes: Vec<ClassLocation>,
    active_class_id: Option<Uuid>,
    #[serde(default)]
    active_semester_id: Option<Uuid>,
    #[serde(default)]
    self_study: bool,
    /// Device-only permission for the Coding questions plugin to run code.
    #[serde(default)]
    local_code_runs: bool,
    #[serde(flatten)]
    extra: serde_json::Map<String, serde_json::Value>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            device_id: Uuid::new_v4(),
            root: None,
            classes: vec![],
            active_class_id: None,
            active_semester_id: None,
            self_study: false,
            local_code_runs: false,
            extra: Default::default(),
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
    pub semester_id: Option<Uuid>,
    pub read_only: bool,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SemesterSummary {
    #[serde(flatten)]
    pub record: Semester,
    pub class_count: usize,
    pub display_path: String,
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
    pub library_id: Option<Uuid>,
    pub semesters: Vec<SemesterSummary>,
    pub active_semester_id: Option<Uuid>,
    pub self_study: bool,
    pub migration_required: bool,
    pub workspace_path: Option<String>,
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
    /// A first-run transfer has a device identity, but must not create a learner
    /// profile or replace any previously selected library before verification.
    pub fn setup_destination(&self, handle: &str) -> Result<(crate::workspace::Context, PathBuf)> {
        if self.settings.root.is_some() {
            return Err(AppError::new("library_exists", "This computer already has a library. Use Settings → Sync to pair it, or import a library separately."));
        }
        let destination = self.selected_root(handle)?;
        if destination.try_exists()? {
            return Err(AppError::new("destination_exists", "Choose a folder without an existing College Companion library. Sync setup never replaces existing files."));
        }
        Ok((
            crate::workspace::Context {
                root: self.support.join("unconfigured-library"),
                device: self.settings.device_id,
                support: self.support.clone(),
                cache: self.cache.clone(),
            },
            destination,
        ))
    }

    pub fn local_code_runs(&self) -> bool {
        self.settings.local_code_runs
    }
    pub fn set_local_code_runs(&mut self, enabled: bool) -> Result<()> {
        self.settings.local_code_runs = enabled;
        self.save_settings()
    }
    pub fn local_context(&self) -> Result<crate::workspace::Context> {
        Ok(crate::workspace::Context {
            root: self.require_root()?,
            device: self.settings.device_id,
            support: self.support.clone(),
            cache: self.cache.clone(),
        })
    }
    pub fn class_members(&mut self) -> Result<Vec<ClassSummary>> {
        Ok(self.bootstrap()?.classes)
    }
    pub fn scoped_classes(
        &mut self,
        scope: crate::index::SearchScope,
        class_id: Option<Uuid>,
    ) -> Result<Vec<(ClassSummary, PathBuf)>> {
        let data = self.bootstrap()?;
        if let Some(id) = class_id {
            if !data.classes.iter().any(|c| c.id == id) {
                return Err(AppError::new(
                    "unknown_class",
                    "Choose a class in this library.",
                ));
            }
        }
        let selected = data.active_semester_id;
        data.classes
            .into_iter()
            .filter(|c| match scope {
                crate::index::SearchScope::Class => Some(c.id) == class_id,
                crate::index::SearchScope::Semester => {
                    data.migration_required || c.semester_id == selected
                }
                crate::index::SearchScope::IncludePast => true,
            })
            .map(|c| Ok((c.clone(), self.class_path(c.id)?)))
            .collect()
    }
    pub fn adopt_import(&mut self, root: PathBuf) -> Result<Bootstrap> {
        self.adopt_root(root)?;
        self.bootstrap()
    }

    pub fn chat_context(&self, class_id: Uuid) -> Result<(PathBuf, Profile, ClassRecord, Uuid)> {
        let path = self.class_path(class_id)?;
        library::ensure_writable_class(&path)?;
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
        if !settings_path.try_exists()? {
            let restored = crate::backup::recover_missing(&support)?;
            if restored.iter().any(|p| p == "settings.json") {
                recovery_warning = Some("Local settings were missing after an update and were restored from the pre-update backup. Your library is unchanged.".into());
            }
        }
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
        let device_path = support.join("device.json");
        #[derive(serde::Serialize, serde::Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct Device {
            schema_version: u32,
            id: Uuid,
            name: String,
        }
        let mut settings = settings;
        if device_path.try_exists()? {
            let device: Device = read_json(&device_path)?;
            settings.device_id = device.id;
        } else {
            atomic_json(
                &device_path,
                &Device {
                    schema_version: 1,
                    id: settings.device_id,
                    name: if cfg!(target_os = "windows") {
                        "My PC".into()
                    } else {
                        "My Mac".into()
                    },
                },
                false,
            )?;
        }
        if let Some(root) = settings.root.as_mut() {
            if let Ok(canonical) = fs::canonicalize(&root) {
                *root = canonical;
            }
        }
        for class in &mut settings.classes {
            if let Ok(canonical) = fs::canonicalize(&class.path) {
                class.path = canonical;
            }
        }
        if let Some(root) = &settings.root {
            library::write::register(root, &support)?;
            if library::load(root)?.is_some() {
                let context = crate::workspace::Context {
                    root: root.clone(),
                    device: settings.device_id,
                    support: support.clone(),
                    cache: cache.clone(),
                };
                if let Err(error) = crate::sync::engine::recover_pending(&context) {
                    recovery_warning = Some(error.message);
                }
            }
        }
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
        let profile: Profile = crate::storage::read_json_versions(&path, &[1, 2])?;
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
        self.adopt_root(root.clone())?;
        self.initialize_library(&root)?;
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
        library::write::register(&root, &self.support)?;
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
        let mut library_record = None;
        let mut semester_records = vec![];
        if let (Some(root), Some(_)) = (&self.settings.root, &profile) {
            library_record = library::load(root)?;
            if let Some(library) = &library_record {
                semester_records = library::semesters(root, library)?;
                if let Err(error) =
                    library::write::reconcile(root, library, self.settings.device_id)
                {
                    warnings.push(format!(
                        "Change tracking will retry when all library files are available: {}",
                        error.message
                    ));
                }
            }
        }
        let candidates = if let (Some(root), Some(library)) = (&self.settings.root, &library_record)
        {
            library
                .classes
                .iter()
                .map(|c| {
                    Ok(ClassLocation {
                        id: c.id,
                        path: safe_join(root, &c.path)?,
                    })
                })
                .collect::<Result<Vec<_>>>()?
        } else {
            self.legacy_candidates(&mut warnings)?
        };
        let mut semesters: Vec<_> = semester_records
            .iter()
            .map(|(path, record)| SemesterSummary {
                record: record.clone(),
                class_count: library_record.as_ref().map_or(0, |l| {
                    l.classes
                        .iter()
                        .filter(|c| c.semester_id == Some(record.id))
                        .count()
                }),
                display_path: self
                    .settings
                    .root
                    .as_ref()
                    .unwrap()
                    .join(path)
                    .display()
                    .to_string(),
            })
            .collect();
        semesters.sort_by(|a, b| {
            b.record
                .start_date
                .cmp(&a.record.start_date)
                .then_with(|| b.record.created_at.cmp(&a.record.created_at))
        });
        if library_record.is_some()
            && !self.settings.self_study
            && !semesters
                .iter()
                .any(|s| Some(s.record.id) == self.settings.active_semester_id)
        {
            self.settings.active_semester_id = semesters
                .iter()
                .find(|s| s.record.status == SemesterStatus::Active)
                .or_else(|| semesters.first())
                .map(|s| s.record.id);
            if self.settings.active_semester_id.is_none() {
                self.settings.self_study = true;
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
                        let index_ready =
                            match crate::index::initialize(&self.cache, &record, &location.path) {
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
                            )? + count_files(
                                &location.path,
                                "memory/propositions",
                                "json",
                            )?,
                            chain_count: count_files(&location.path, "memory/chains", "md")?
                                + count_files(&location.path, "memory/chains", "json")?,
                            session_count: count_files(&location.path, "sessions", "json")?,
                            index_ready,
                            semester_id: library_record
                                .as_ref()
                                .and_then(|l| l.classes.iter().find(|c| c.id == record.id))
                                .and_then(|c| c.semester_id),
                            read_only: library_record
                                .as_ref()
                                .and_then(|l| l.classes.iter().find(|c| c.id == record.id))
                                .and_then(|c| c.semester_id)
                                .is_some_and(|id| {
                                    semester_records.iter().any(|(_, s)| {
                                        s.id == id && s.status == SemesterStatus::Archived
                                    })
                                }),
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
            .filter(|id| {
                classes.iter().any(|class| {
                    class.id == *id
                        && (library_record.is_none()
                            || class.semester_id
                                == self
                                    .settings
                                    .active_semester_id
                                    .filter(|_| !self.settings.self_study))
                })
            })
            .or_else(|| {
                classes
                    .iter()
                    .find(|c| {
                        library_record.is_none()
                            || c.semester_id
                                == self
                                    .settings
                                    .active_semester_id
                                    .filter(|_| !self.settings.self_study)
                    })
                    .map(|class| class.id)
            });
        self.settings.active_class_id = active;
        if profile.is_some() {
            self.save_settings()?;
        }
        Ok(Bootstrap {
            profile: profile.clone(),
            root_path: self.settings.root.as_ref().map(|p| p.display().to_string()),
            classes,
            active_class_id: active,
            warnings,
            app_version: env!("CARGO_PKG_VERSION").into(),
            library_id: library_record.as_ref().map(|l| l.id),
            semesters,
            active_semester_id: self
                .settings
                .active_semester_id
                .filter(|_| !self.settings.self_study),
            self_study: self.settings.self_study,
            migration_required: profile.is_some() && library_record.is_none(),
            workspace_path: if let (Some(root), Some(l)) = (&self.settings.root, &library_record) {
                // Archived workspace paths are valid for revealing, even though writing is gated.
                let relative = self
                    .settings
                    .active_semester_id
                    .filter(|_| !self.settings.self_study)
                    .and_then(|id| {
                        semester_records
                            .iter()
                            .find(|(_, s)| s.id == id)
                            .map(|(p, _)| format!("{p}/classes"))
                    })
                    .unwrap_or_else(|| "self-study".into());
                let _ = l;
                Some(safe_join(root, &relative)?.display().to_string())
            } else {
                self.settings.root.as_ref().map(|p| p.display().to_string())
            },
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

    fn legacy_candidates(&self, warnings: &mut Vec<String>) -> Result<Vec<ClassLocation>> {
        let mut candidates = self.settings.classes.clone();
        if let Some(root) = &self.settings.root {
            for parent in [root.clone(), root.join("classes")] {
                if !parent.try_exists()? {
                    continue;
                }
                if fs::symlink_metadata(&parent)?.file_type().is_symlink() {
                    return Err(AppError::new(
                        "unsafe_path",
                        "Choose the original library folders, not linked folders.",
                    ));
                }
                for entry in fs::read_dir(parent)? {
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
        Ok(candidates)
    }

    fn initialize_library(&mut self, root: &Path) -> Result<()> {
        use chrono::Datelike;
        if library::load(root)?.is_some() {
            return Ok(());
        }
        let now = chrono::Utc::now();
        let input = SemesterInput {
            label: format!(
                "{} {}",
                if now.month() < 7 { "Spring" } else { "Fall" },
                now.year()
            ),
            start_date: None,
            end_date: None,
        };
        let preview = library::migration::preview(
            root,
            root,
            &self.support,
            self.settings.device_id,
            input,
            vec![],
        )?;
        let (_, record) = library::migration::apply(root, &self.support, preview.token)?;
        self.settings.active_semester_id = library::semesters(root, &record)?
            .first()
            .map(|(_, s)| s.id);
        self.settings.self_study = false;
        self.save_settings()
    }

    pub fn migration_preview(
        &mut self,
        input: SemesterInput,
        restart: bool,
        destination_handle: Option<String>,
    ) -> Result<library::migration::MigrationPreview> {
        let root = self.require_root()?;
        if restart {
            library::migration::discard_stale_preview(&root, &self.support)?;
        }
        let mut warnings = vec![];
        let candidates = self.legacy_candidates(&mut warnings)?;
        if !warnings.is_empty() {
            return Err(AppError::new("migration_review", warnings.join(" ")));
        }
        let classes = candidates
            .into_iter()
            .map(|c| Ok((c.path.clone(), Self::load_class(&c.path)?)))
            .collect::<Result<Vec<_>>>()?;
        let destination = match destination_handle {
            Some(handle) => self.selected_root(&handle)?,
            None => root.clone(),
        };
        library::migration::preview(
            &root,
            &destination,
            &self.support,
            self.settings.device_id,
            input,
            classes,
        )
    }
    pub fn migrate(&mut self, token: Uuid) -> Result<Bootstrap> {
        let root = self.require_root()?;
        let (destination, record) = library::migration::apply(&root, &self.support, token)?;
        let active = self.settings.active_class_id;
        self.adopt_root(destination.clone())?;
        self.settings.active_class_id = active;
        self.settings.active_semester_id = library::semesters(&destination, &record)?
            .first()
            .map(|(_, s)| s.id);
        self.settings.self_study = false;
        self.save_settings()?;
        self.bootstrap()
    }
    pub fn semester_list(&mut self) -> Result<Vec<SemesterSummary>> {
        Ok(self.bootstrap()?.semesters)
    }
    pub fn semester_create(&mut self, input: SemesterInput) -> Result<Bootstrap> {
        let root = self.require_root()?;
        let mut record = library::load(&root)?.ok_or_else(|| {
            AppError::new(
                "migration_required",
                "Organize your existing library into semesters first.",
            )
        })?;
        let semester = Semester::new(input, self.settings.device_id)?;
        let folder = format!(
            "semesters/{}--{}",
            library::migration::slug(&semester.label),
            &semester.id.to_string()[..8]
        );
        let stage = safe_join(&root, &format!(".cc-new-semester-{}", semester.id))?;
        fs::create_dir(&stage)?;
        fs::create_dir(stage.join("classes"))?;
        write_revision(&stage, "semester.json", &semester, None)?;
        fs::rename(&stage, safe_join(&root, &folder)?)?;
        let expected = record.next(self.settings.device_id);
        record.semesters.push(folder);
        write_revision(&root, "library.json", &record, Some(expected))?;
        self.settings.active_semester_id = Some(semester.id);
        self.settings.self_study = false;
        self.settings.active_class_id = None;
        self.save_settings()?;
        self.bootstrap()
    }
    pub fn workspace_select(&mut self, id: Option<Uuid>) -> Result<Bootstrap> {
        let root = self.require_root()?;
        let record = library::load(&root)?
            .ok_or_else(|| AppError::new("migration_required", "Organize the library first."))?;
        if let Some(id) = id {
            if !library::semesters(&root, &record)?
                .iter()
                .any(|(_, s)| s.id == id)
            {
                return Err(AppError::new(
                    "unknown_semester",
                    "This semester is unavailable.",
                ));
            }
        }
        self.settings.active_semester_id = id;
        self.settings.self_study = id.is_none();
        self.settings.active_class_id = None;
        self.save_settings()?;
        self.bootstrap()
    }
    pub fn semester_set_status(
        &mut self,
        id: Uuid,
        status: SemesterStatus,
        expected: Uuid,
    ) -> Result<Bootstrap> {
        let root = self.require_root()?;
        let record = library::load(&root)?
            .ok_or_else(|| AppError::new("migration_required", "Organize the library first."))?;
        let (path, mut semester) = library::semesters(&root, &record)?
            .into_iter()
            .find(|(_, s)| s.id == id)
            .ok_or_else(|| AppError::new("unknown_semester", "This semester is unavailable."))?;
        semester.parent_revision_ids = vec![expected];
        semester.revision_id = Uuid::new_v4();
        semester.writer_device_id = self.settings.device_id;
        semester.updated_at = chrono::Utc::now();
        semester.status = status;
        write_revision(
            &safe_join(&root, &path)?,
            "semester.json",
            &semester,
            Some(expected),
        )?;
        self.bootstrap()
    }
    pub fn semester_path(&self, id: Uuid) -> Result<PathBuf> {
        let root = self.require_root()?;
        let record = library::load(&root)?
            .ok_or_else(|| AppError::new("migration_required", "Organize the library first."))?;
        let (path, _) = library::semesters(&root, &record)?
            .into_iter()
            .find(|(_, s)| s.id == id)
            .ok_or_else(|| AppError::new("unknown_semester", "This semester is unavailable."))?;
        safe_join(&root, &path)
    }
    pub fn search_library(
        &mut self,
        query: String,
        scope: crate::index::SearchScope,
        class_id: Option<Uuid>,
    ) -> Result<Vec<crate::index::SearchHit>> {
        let data = self.bootstrap()?;
        if query.trim().is_empty() {
            return Ok(vec![]);
        }
        if query.len() > 500 {
            return Err(AppError::new(
                "invalid_query",
                "Search for up to 500 characters.",
            ));
        }
        let classes: Vec<_> = data
            .classes
            .iter()
            .filter(|c| match scope {
                crate::index::SearchScope::Class => Some(c.id) == class_id,
                crate::index::SearchScope::Semester => {
                    data.migration_required || c.semester_id == data.active_semester_id
                }
                crate::index::SearchScope::IncludePast => true,
            })
            .collect();
        // A caller cannot query an arbitrary class ID outside this library.
        if scope == crate::index::SearchScope::Class
            && !data.classes.iter().any(|c| Some(c.id) == class_id)
        {
            return Err(AppError::new(
                "unknown_class",
                "Select a class to search it.",
            ));
        }
        let mut hits = vec![];
        for class in classes {
            hits.extend(crate::index::search(&self.cache, class, &query)?);
            if hits.len() >= 80 {
                break;
            }
        }
        hits.truncate(80);
        Ok(hits)
    }

    pub fn create_class(
        &mut self,
        input: ClassInput,
        parent_handle: Option<&str>,
    ) -> Result<Bootstrap> {
        let default_root = self.require_root()?;
        let managed = library::load(&default_root)?;
        let root = if let Some(library) = &managed {
            if parent_handle.is_some() {
                return Err(AppError::new(
                    "managed_workspace",
                    "New classes belong inside the selected semester or Self-Study workspace.",
                ));
            }
            library::workspace_path(
                &default_root,
                library,
                self.settings
                    .active_semester_id
                    .filter(|_| !self.settings.self_study),
            )?
        } else {
            match parent_handle {
                Some(handle) => {
                    self.pending_class_parents
                        .get(handle)
                        .cloned()
                        .ok_or_else(|| {
                            AppError::new("selection_expired", "Choose the class folder again.")
                        })?
                }
                None => default_root.clone(),
            }
        };
        fs::create_dir_all(&root)?;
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
        if let Some(mut library) = managed {
            let expected = library.next(self.settings.device_id);
            library.classes.push(Membership {
                id: record.id,
                semester_id: self
                    .settings
                    .active_semester_id
                    .filter(|_| !self.settings.self_study),
                path: destination
                    .strip_prefix(&default_root)
                    .map_err(|_| AppError::new("unsafe_path", "Class escaped the library."))?
                    .to_string_lossy()
                    .replace('\\', "/"),
            });
            write_revision(&default_root, "library.json", &library, Some(expected))?;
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

    /// Removes a class from the library. Its folder is moved, not erased, into
    /// `.history/deleted-classes/` inside the library so it can be recovered by hand.
    pub fn delete_class(&mut self, id: Uuid) -> Result<Bootstrap> {
        let root = self.require_root()?;
        let mut library = library::load(&root)?.ok_or_else(|| {
            AppError::new(
                "migration_required",
                "Organize the library before deleting classes.",
            )
        })?;
        let device = self.settings.device_id;
        let index = library
            .classes
            .iter()
            .position(|c| c.id == id)
            .ok_or_else(|| {
                AppError::new("unknown_class", "This class is no longer in the library.")
            })?;
        let relative = library.classes[index].path.clone();
        let source = safe_join(&root, &relative)?;
        if let Some(semester) = library.classes[index].semester_id {
            if library::semesters(&root, &library)?
                .iter()
                .any(|(_, s)| s.id == semester && s.status == SemesterStatus::Archived)
            {
                return Err(library::archived());
            }
        }
        let folder = relative.rsplit('/').next().unwrap_or("class").to_string();
        let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%S%.3fZ");
        fs::create_dir_all(safe_join(&root, ".history/deleted-classes")?)?;
        let destination = safe_join(
            &root,
            &format!(".history/deleted-classes/{stamp}--{folder}"),
        )?;
        let moved = source.try_exists()?;
        if moved {
            fs::rename(&source, &destination)?;
        }
        // write_revision takes the library write lock and reconciles the sync manifest.
        let expected = library.next(device);
        library.classes.remove(index);
        if let Err(error) = write_revision(&root, "library.json", &library, Some(expected)) {
            if moved {
                let _ = fs::rename(&destination, &source);
            }
            return Err(error);
        }
        self.settings.classes.retain(|c| c.id != id);
        if self.settings.active_class_id == Some(id) {
            self.settings.active_class_id = None;
        }
        self.save_settings()?;
        self.bootstrap()
    }

    pub fn open_class(&mut self, path: &Path) -> Result<Bootstrap> {
        let root = self.require_root()?;
        let path = fs::canonicalize(path)?;
        let record = Self::load_class(&path)?;
        if let Some(mut library) = library::load(&root)? {
            if let Some(member) = library.classes.iter().find(|c| c.id == record.id) {
                if safe_join(&root, &member.path)? != path {
                    return Err(AppError::new("duplicate_class","This class already has a managed copy in your library. Open that copy instead; both folders are preserved."));
                }
                return self.select_class(record.id);
            }
            if root.starts_with(&path) {
                return Err(AppError::new(
                    "nested_library",
                    "A class folder cannot contain the library itself.",
                ));
            }
            let parent = library::workspace_path(
                &root,
                &library,
                self.settings
                    .active_semester_id
                    .filter(|_| !self.settings.self_study),
            )?;
            fs::create_dir_all(&parent)?;
            let destination = parent.join(format!(
                "{}--{}",
                library::migration::slug(&record.title),
                &record.id.to_string()[..8]
            ));
            let staging = parent.join(format!(".cc-import-{}", Uuid::new_v4()));
            fs::create_dir(&staging)?;
            library::write::copy_directories(&path, &staging)?;
            let mut files = vec![];
            for entry in fs::read_dir(&path)? {
                let entry = entry?;
                let name = entry.file_name().to_string_lossy().to_string();
                if name == ".DS_Store"
                    || name.starts_with(".cc-")
                    || name == "cache"
                    || name == "search.sqlite"
                {
                    continue;
                }
                library::write::tree(&path, &name, &mut files)?;
            }
            for file in files {
                let target = safe_join(&staging, &file.path)?;
                fs::create_dir_all(target.parent().unwrap())?;
                fs::copy(safe_join(&path, &file.path)?, &target)?;
                crate::storage::sync_file(&target)?;
                if library::write::hash(&target)? != (file.sha256, file.size) {
                    return Err(AppError::new(
                        "import_changed",
                        "The source changed during import. Its original files are preserved.",
                    ));
                }
            }
            if destination.try_exists()? {
                return Err(AppError::new(
                    "folder_exists",
                    "A class copy already exists here. Its files were preserved.",
                ));
            }
            fs::rename(&staging, &destination)?;
            let expected = library.next(self.settings.device_id);
            library.classes.push(Membership {
                id: record.id,
                semester_id: self
                    .settings
                    .active_semester_id
                    .filter(|_| !self.settings.self_study),
                path: destination
                    .strip_prefix(&root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/"),
            });
            write_revision(&root, "library.json", &library, Some(expected))?;
            self.settings.classes.push(ClassLocation {
                id: record.id,
                path: destination,
            });
            self.settings.active_class_id = Some(record.id);
            self.save_settings()?;
            return self.bootstrap();
        }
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
        if let Some(library) = library::load(&self.require_root()?)? {
            if let Some(member) = library.classes.iter().find(|c| c.id == id) {
                self.settings.active_semester_id = member.semester_id;
                self.settings.self_study = member.semester_id.is_none();
            }
        }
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
        let website_provided = input.school_website_url.is_some();
        let avatar_provided = input.avatar_data_url.is_some();
        let mut next = Profile::new(input, self.settings.device_id)?;
        if !avatar_provided {
            next.avatar_data_url = previous.avatar_data_url.clone();
        }
        next.schema_version = previous.schema_version;
        if !website_provided {
            next.school_website_url = previous.school_website_url;
        }
        next.active_theme_id = previous.active_theme_id;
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

    fn class_input(title: &str) -> ClassInput {
        ClassInput {
            title: title.into(),
            course_code: String::new(),
            description: String::new(),
            accent: Accent::Indigo,
        }
    }
    fn legacy() -> (tempfile::TempDir, VaultService, Vec<PathBuf>) {
        let env = tempfile::tempdir().unwrap();
        let root = env.path().join("College Companion");
        let support = env.path().join("support");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&support).unwrap();
        let device = Uuid::new_v4();
        let profile = Profile::new(input(), device).unwrap();
        write_revision(&root, "profile.json", &profile, None).unwrap();
        let paths = vec![root.join("classes/logic"), env.path().join("external-math")];
        let mut registered = vec![];
        for (i, path) in paths.iter().enumerate() {
            fs::create_dir_all(path.join("notes")).unwrap();
            fs::create_dir_all(path.join("sessions")).unwrap();
            let class = ClassRecord::new(
                class_input(if i == 0 { "Logic Circuits" } else { "Calculus" }),
                device,
            )
            .unwrap();
            write_revision(path, "class.json", &class, None).unwrap();
            fs::write(
                path.join("notes/source.md"),
                format!("Original learner note {i}: truth tables"),
            )
            .unwrap();
            let now = chrono::Utc::now();
            let session = crate::ai::Session {
                schema_version: 1,
                id: Uuid::new_v4(),
                revision_id: Uuid::new_v4(),
                parent_revision_ids: vec![],
                writer_device_id: device,
                created_at: now,
                updated_at: now,
                class_id: class.id,
                title: "Saved truth tables session".into(),
                intent: None,
                messages: vec![],
                chapter_id: None,
                phase: Default::default(),
                citation_map: Default::default(),
                trajectory: None,
                summary: None,
            };
            write_revision(
                path,
                &format!("sessions/{}.json", session.id),
                &session,
                None,
            )
            .unwrap();
            registered.push(ClassLocation {
                id: class.id,
                path: path.clone(),
            });
        }
        let settings = Settings {
            root: Some(root),
            classes: registered,
            device_id: device,
            ..Settings::default()
        };
        atomic_json(&support.join("settings.json"), &settings, false).unwrap();
        let service = VaultService::new(support, env.path().join("cache")).unwrap();
        (env, service, paths)
    }
    #[test]
    fn legacy_migration_copies_external_classes_and_preserves_ids_history_and_originals() {
        let (env, mut service, originals) = legacy();
        let before = service.bootstrap().unwrap();
        assert!(before.migration_required);
        let plan = service
            .migration_preview(
                SemesterInput {
                    label: "Spring 2027".into(),
                    start_date: None,
                    end_date: None,
                },
                false,
                None,
            )
            .unwrap();
        assert_eq!(plan.classes.len(), 2);
        let after = service.migrate(plan.token).unwrap();
        assert!(!after.migration_required);
        assert_eq!(
            before.profile.as_ref().unwrap().id,
            after.profile.as_ref().unwrap().id
        );
        assert_eq!(after.profile.as_ref().unwrap().schema_version, 2);
        assert_eq!(after.semesters[0].record.label, "Spring 2027");
        for original in originals {
            let class = VaultService::load_class(&original).unwrap();
            let copied = after.classes.iter().find(|c| c.id == class.id).unwrap();
            let mut files = vec![];
            for entry in fs::read_dir(&original).unwrap() {
                let entry = entry.unwrap();
                library::write::tree(&original, &entry.file_name().to_string_lossy(), &mut files)
                    .unwrap();
            }
            for file in files {
                assert_eq!(
                    fs::read(original.join(&file.path)).unwrap(),
                    fs::read(PathBuf::from(&copied.display_path).join(&file.path)).unwrap()
                );
            }
            assert_eq!(copied.session_count, 1);
        }
        let root = PathBuf::from(after.root_path.unwrap());
        let manifest: library::write::Manifest =
            crate::storage::read_json_versions(&root.join("sync/manifest.json"), &[1, 2]).unwrap();
        assert!(manifest.files.keys().all(|p| !p.contains("device.json")
            && !p.contains("search.sqlite")
            && !p.contains("external-math")));
        assert!(env.path().join("support/device.json").is_file());
        assert!(!root.join("sync/device.json").exists());
        // A different device discovers membership from portable relative paths.
        let mut other = VaultService::new(
            env.path().join("other-support"),
            env.path().join("other-cache"),
        )
        .unwrap();
        let selection = other.choose_root(&root).unwrap();
        let opened = other.open_library(&selection.handle).unwrap();
        assert_eq!(opened.classes.len(), 2);
        assert_eq!(opened.library_id, after.library_id);
    }
    #[test]
    fn migration_can_relocate_a_library_outside_a_semester_folder_without_changing_originals() {
        let (env, mut service, originals) = legacy();
        let source = service.require_root().unwrap();
        let original_profile = fs::read(source.join("profile.json")).unwrap();
        let parent = env.path().join("new-local-home");
        fs::create_dir(&parent).unwrap();
        let target = service.choose_root(&parent).unwrap();
        let plan = service
            .migration_preview(
                SemesterInput {
                    label: "Spring 2027".into(),
                    start_date: None,
                    end_date: None,
                },
                false,
                Some(target.handle),
            )
            .unwrap();
        assert!(Path::new(&plan.destination_path)
            .ends_with(Path::new("new-local-home").join("College Companion")));
        let result = service.migrate(plan.token).unwrap();
        assert_ne!(
            result.root_path.as_ref().unwrap(),
            &source.display().to_string()
        );
        assert_eq!(
            fs::read(source.join("profile.json")).unwrap(),
            original_profile
        );
        assert!(originals.iter().all(|p| p.join("class.json").is_file()));
        assert_eq!(result.classes.len(), 2);
        assert!(service.chat_context(result.classes[0].id).is_ok());
    }
    #[test]
    fn migration_rejects_stale_sources_and_resumes_after_semester_publication() {
        let (_env, mut service, originals) = legacy();
        let input = SemesterInput {
            label: "Fall 2026".into(),
            start_date: None,
            end_date: None,
        };
        let plan = service
            .migration_preview(input.clone(), false, None)
            .unwrap();
        fs::write(
            originals[0].join("notes/source.md"),
            "Changed after preview",
        )
        .unwrap();
        assert_eq!(
            service.migrate(plan.token).unwrap_err().code,
            "migration_stale"
        );
        let plan = service.migration_preview(input, true, None).unwrap();
        // Simulate a process exit after publishing the verified semester shell.
        let root = service.require_root().unwrap();
        let receipt = fs::read_dir(service.support.join("migrations"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| {
                p.extension().is_some_and(|e| e == "json")
                    && !p.to_string_lossy().contains("recovery-")
            })
            .unwrap();
        let value: serde_json::Value = read_json(&receipt).unwrap();
        let relative = value["library"]["semesters"][0].as_str().unwrap();
        fs::create_dir_all(root.join(relative).join("classes")).unwrap();
        atomic_json(
            &root.join(relative).join("semester.json"),
            &value["semester"],
            false,
        )
        .unwrap();
        let result = service.migrate(plan.token).unwrap();
        assert_eq!(result.classes.len(), 2);
        let repeated = service.migrate(plan.token).unwrap();
        assert_eq!(repeated.library_id, result.library_id);
        assert_eq!(
            fs::read_to_string(originals[0].join("notes/source.md")).unwrap(),
            "Changed after preview"
        );
    }
    #[test]
    fn scopes_isolate_semesters_and_self_study_and_archives_block_writes() {
        let (_env, mut service, _) = legacy();
        let plan = service
            .migration_preview(
                SemesterInput {
                    label: "Old term".into(),
                    start_date: None,
                    end_date: None,
                },
                false,
                None,
            )
            .unwrap();
        let old = service.migrate(plan.token).unwrap();
        let old_sem = old.semesters[0].record.clone();
        let old_class = old.classes[0].id;
        service
            .semester_create(SemesterInput {
                label: "New term".into(),
                start_date: None,
                end_date: None,
            })
            .unwrap();
        let current = service
            .create_class(class_input("Current term"), None)
            .unwrap();
        let id = current.active_class_id.unwrap();
        let path = service.class_path(id).unwrap();
        fs::create_dir(path.join("notes")).unwrap();
        fs::write(
            path.join("notes/current.md"),
            "Truth tables belong in current search",
        )
        .unwrap();
        assert_eq!(
            service
                .search_library("truth".into(), crate::index::SearchScope::Semester, None)
                .unwrap()
                .len(),
            1
        );
        assert!(service
            .search_library("truth".into(), crate::index::SearchScope::IncludePast, None)
            .unwrap()
            .iter()
            .any(|h| h.class_id == old_class));
        assert!(service
            .search_library(
                "truth".into(),
                crate::index::SearchScope::Class,
                Some(old_class)
            )
            .unwrap()
            .iter()
            .all(|h| h.class_id == old_class));
        assert!(service
            .search_library(
                "truth".into(),
                crate::index::SearchScope::Class,
                Some(Uuid::new_v4())
            )
            .is_err());
        assert!(service
            .search_library(
                "\" OR *".into(),
                crate::index::SearchScope::IncludePast,
                None
            )
            .is_ok());
        service.workspace_select(None).unwrap();
        assert!(service
            .search_library("truth".into(), crate::index::SearchScope::Semester, None)
            .unwrap()
            .is_empty());
        service
            .semester_set_status(old_sem.id, SemesterStatus::Archived, old_sem.revision_id)
            .unwrap();
        let selected = service.select_class(old_class).unwrap();
        assert!(
            selected
                .classes
                .iter()
                .find(|c| c.id == old_class)
                .unwrap()
                .read_only
        );
        assert_eq!(
            service.chat_context(old_class).unwrap_err().code,
            "archived_semester"
        );
        assert_eq!(
            service
                .create_class(class_input("Blocked"), None)
                .unwrap_err()
                .code,
            "archived_semester"
        );
        let archived = selected
            .semesters
            .iter()
            .find(|s| s.record.id == old_sem.id)
            .unwrap();
        assert!(service
            .semester_set_status(old_sem.id, SemesterStatus::Active, old_sem.revision_id)
            .is_err());
        service
            .semester_set_status(
                old_sem.id,
                SemesterStatus::Active,
                archived.record.revision_id,
            )
            .unwrap();
        assert!(service.chat_context(old_class).is_ok());
    }
    #[test]
    fn manifest_reconciles_changes_and_deletions_but_not_incomplete_scans() {
        let (_env, mut service, _) = legacy();
        let plan = service
            .migration_preview(
                SemesterInput {
                    label: "Term".into(),
                    start_date: None,
                    end_date: None,
                },
                false,
                None,
            )
            .unwrap();
        let data = service.migrate(plan.token).unwrap();
        let root = PathBuf::from(data.root_path.unwrap());
        let class = &data.classes[0];
        let path = PathBuf::from(&class.display_path).join("notes/source.md");
        let relative = path
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let first: library::write::Manifest =
            crate::storage::read_json_versions(&root.join("sync/manifest.json"), &[1, 2]).unwrap();
        fs::write(&path, "Updated learner note").unwrap();
        service.bootstrap().unwrap();
        let second: library::write::Manifest =
            crate::storage::read_json_versions(&root.join("sync/manifest.json"), &[1, 2]).unwrap();
        assert_eq!(
            second.files[&relative].parent_revision_ids,
            vec![first.files[&relative].revision_id]
        );
        fs::remove_file(&path).unwrap();
        service.bootstrap().unwrap();
        let third: library::write::Manifest =
            crate::storage::read_json_versions(&root.join("sync/manifest.json"), &[1, 2]).unwrap();
        assert!(third.files[&relative].tombstone);
        let folder = PathBuf::from(&data.classes[1].display_path);
        fs::rename(&folder, folder.with_extension("temporarily-unavailable")).unwrap();
        let bytes = fs::read(root.join("sync/manifest.json")).unwrap();
        assert!(!service.bootstrap().unwrap().warnings.is_empty());
        assert_eq!(bytes, fs::read(root.join("sync/manifest.json")).unwrap());
    }

    #[test]
    fn deleting_a_class_moves_it_to_history_and_respects_archived_semesters() {
        let (_env, mut service, _) = legacy();
        let plan = service
            .migration_preview(
                SemesterInput {
                    label: "Term".into(),
                    start_date: None,
                    end_date: None,
                },
                false,
                None,
            )
            .unwrap();
        let data = service.migrate(plan.token).unwrap();
        let root = PathBuf::from(data.root_path.clone().unwrap());
        let doomed = data.classes[0].clone();
        let kept = data.classes[1].id;
        service.select_class(doomed.id).unwrap();
        let after = service.delete_class(doomed.id).unwrap();
        assert!(after.classes.iter().all(|c| c.id != doomed.id));
        assert!(after.classes.iter().any(|c| c.id == kept));
        assert_ne!(after.active_class_id, Some(doomed.id));
        assert!(!PathBuf::from(&doomed.display_path).exists());
        let preserved: Vec<_> = fs::read_dir(root.join(".history/deleted-classes"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(preserved.len(), 1);
        assert!(preserved[0].join("class.json").exists());
        assert_eq!(
            service.delete_class(doomed.id).unwrap_err().code,
            "unknown_class"
        );
        let semester = after.semesters[0].record.clone();
        service
            .semester_set_status(semester.id, SemesterStatus::Archived, semester.revision_id)
            .unwrap();
        assert_eq!(
            service.delete_class(kept).unwrap_err().code,
            "archived_semester"
        );
    }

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
        let root = env.path().join("College Companion");
        let mut library = library::load(&root).unwrap().unwrap();
        let relative = format!("{}/classes/broken-class", library.semesters[0]);
        let invalid = root.join(&relative);
        fs::create_dir(&invalid).unwrap();
        fs::write(invalid.join("class.json"), "{bad}").unwrap();
        let expected = library.next(service.settings.device_id);
        let semester = library::semesters(&root, &library).unwrap()[0].1.id;
        library.classes.push(Membership {
            id: Uuid::new_v4(),
            semester_id: Some(semester),
            path: relative,
        });
        write_revision(&root, "library.json", &library, Some(expected)).unwrap();
        let boot = service.bootstrap().unwrap();
        assert!(!boot.warnings.is_empty());
        assert!(boot.classes.is_empty());
        assert_eq!(
            fs::read_to_string(invalid.join("class.json")).unwrap(),
            "{bad}"
        );
        assert!(service.class_path(Uuid::new_v4()).is_err());
    }

    #[test]
    fn newer_settings_fields_load_and_survive_a_save() {
        let env = tempfile::tempdir().unwrap();
        let support = env.path().join("support");
        fs::create_dir(&support).unwrap();
        let device = Uuid::new_v4();
        fs::write(
            support.join("settings.json"),
            serde_json::json!({"schemaVersion":1,"deviceId":device,"root":null,"classes":[],"activeClassId":null,"futureFeature":{"enabled":true}}).to_string(),
        )
        .unwrap();
        let mut service = VaultService::new(support.clone(), env.path().join("cache")).unwrap();
        assert!(service.bootstrap().unwrap().warnings.is_empty());
        service.save_settings().unwrap();
        let saved: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(support.join("settings.json")).unwrap())
                .unwrap();
        assert_eq!(saved["futureFeature"]["enabled"], true);
        // A newer schema version is still refused rather than silently reinterpreted.
        fs::write(
            support.join("settings.json"),
            serde_json::json!({"schemaVersion":2,"deviceId":device,"root":null,"classes":[],"activeClassId":null}).to_string(),
        )
        .unwrap();
        let mut newer = VaultService::new(support, env.path().join("cache")).unwrap();
        assert!(!newer.bootstrap().unwrap().warnings.is_empty());
    }

    #[test]
    fn missing_settings_after_an_update_are_restored_from_the_pre_update_backup() {
        let env = tempfile::tempdir().unwrap();
        let support = env.path().join("support");
        let cache = env.path().join("cache");
        let parent = env.path().join("chosen");
        fs::create_dir(&parent).unwrap();
        let mut service = VaultService::new(support.clone(), cache.clone()).unwrap();
        let chosen = service.choose_root(&parent).unwrap();
        service.finish_onboarding(&chosen.handle, input()).unwrap();
        drop(service);
        crate::backup::snapshot(&support, "0.9.0").unwrap();
        fs::remove_file(support.join("settings.json")).unwrap();
        let mut reopened = VaultService::new(support.clone(), cache).unwrap();
        let bootstrap = reopened.bootstrap().unwrap();
        assert_eq!(bootstrap.profile.unwrap().name, "Test Learner");
        assert!(bootstrap
            .warnings
            .iter()
            .any(|w| w.contains("pre-update backup")));
        assert!(support.join("settings.json").is_file());
    }

    fn png_avatar() -> String {
        use base64::{engine::general_purpose::STANDARD, Engine};
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        bytes.extend_from_slice(&[0; 64]);
        format!("data:image/png;base64,{}", STANDARD.encode(bytes))
    }

    #[test]
    fn profile_picture_is_validated_kept_replaced_and_removed() {
        use base64::{engine::general_purpose::STANDARD, Engine};
        assert!(validate_avatar(&png_avatar()).is_ok());
        let jpeg = format!(
            "data:image/jpeg;base64,{}",
            STANDARD.encode([0xFF, 0xD8, 0xFF, 0xE0, 1, 2])
        );
        assert!(validate_avatar(&jpeg).is_ok());
        let webp = format!(
            "data:image/webp;base64,{}",
            STANDARD.encode(b"RIFF\0\0\0\0WEBPVP8 ")
        );
        assert!(validate_avatar(&webp).is_ok());
        for bad in [
            "data:image/svg+xml;base64,PHN2Zz4=".to_owned(),
            "https://example.com/me.png".to_owned(),
            "data:image/png;base64,@@@".to_owned(),
            // A JPEG labelled as PNG is refused.
            format!(
                "data:image/png;base64,{}",
                STANDARD.encode([0xFF, 0xD8, 0xFF, 0xE0])
            ),
            format!("data:image/png;base64,{}", "A".repeat(AVATAR_MAX_BYTES)),
        ] {
            assert!(
                validate_avatar(&bad).is_err(),
                "{}",
                &bad[..bad.len().min(40)]
            );
        }

        let env = tempfile::tempdir().unwrap();
        let parent = env.path().join("chosen");
        fs::create_dir(&parent).unwrap();
        let mut service =
            VaultService::new(env.path().join("support"), env.path().join("cache")).unwrap();
        let chosen = service.choose_root(&parent).unwrap();
        let mut first = input();
        first.avatar_data_url = Some(png_avatar());
        let profile = service
            .finish_onboarding(&chosen.handle, first)
            .unwrap()
            .profile
            .unwrap();
        assert_eq!(
            profile.avatar_data_url.as_deref(),
            Some(png_avatar().as_str())
        );
        let text =
            fs::read_to_string(env.path().join("chosen/College Companion/profile.json")).unwrap();
        assert!(text.contains("avatarDataUrl"));
        // Omitted keeps the picture.
        let kept = service
            .update_profile(input(), profile.revision_id)
            .unwrap()
            .profile
            .unwrap();
        assert_eq!(kept.avatar_data_url, profile.avatar_data_url);
        // An invalid picture is refused without changing the profile.
        let mut invalid = input();
        invalid.avatar_data_url = Some("data:image/gif;base64,R0lG".into());
        assert!(service.update_profile(invalid, kept.revision_id).is_err());
        // Empty removes it, and the saved JSON then omits the field for older builds.
        let mut removed = input();
        removed.avatar_data_url = Some(String::new());
        let cleared = service
            .update_profile(removed, kept.revision_id)
            .unwrap()
            .profile
            .unwrap();
        assert!(cleared.avatar_data_url.is_none());
        let text =
            fs::read_to_string(env.path().join("chosen/College Companion/profile.json")).unwrap();
        assert!(!text.contains("avatarDataUrl"));
    }
}
