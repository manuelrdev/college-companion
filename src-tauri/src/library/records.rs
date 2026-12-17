use crate::{
    error::Result,
    records::{validate_text, validate_version, RevisionRecord},
};
use chrono::{DateTime, NaiveDate, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Membership {
    pub id: Uuid,
    pub semester_id: Option<Uuid>,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Library {
    #[schemars(range(min = 1, max = 1))]
    pub schema_version: u32,
    pub id: Uuid,
    pub revision_id: Uuid,
    pub parent_revision_ids: Vec<Uuid>,
    pub writer_device_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub semesters: Vec<String>,
    pub classes: Vec<Membership>,
}
impl Library {
    pub fn new(device: Uuid) -> Self {
        let now = Utc::now();
        Self {
            schema_version: 1,
            id: Uuid::new_v4(),
            revision_id: Uuid::new_v4(),
            parent_revision_ids: vec![],
            writer_device_id: device,
            created_at: now,
            updated_at: now,
            semesters: vec![],
            classes: vec![],
        }
    }
    pub fn next(&mut self, device: Uuid) -> Uuid {
        let expected = self.revision_id;
        self.parent_revision_ids = vec![expected];
        self.revision_id = Uuid::new_v4();
        self.writer_device_id = device;
        self.updated_at = Utc::now();
        expected
    }
}
impl RevisionRecord for Library {
    fn id(&self) -> Uuid {
        self.id
    }
    fn revision(&self) -> Uuid {
        self.revision_id
    }
    fn parents(&self) -> &[Uuid] {
        &self.parent_revision_ids
    }
    fn validate(&self) -> Result<()> {
        validate_version(self.schema_version)?;
        let mut ids = std::collections::HashSet::new();
        let mut paths = std::collections::HashSet::new();
        for path in &self.semesters {
            crate::storage::validate_relative(path)?;
            if !path.starts_with("semesters/")
                || path.split('/').count() != 2
                || !paths.insert(path.to_lowercase())
            {
                return Err(crate::error::AppError::new(
                    "invalid_library",
                    "Semester paths must be unique folders under semesters.",
                ));
            }
        }
        for class in &self.classes {
            crate::storage::validate_relative(&class.path)?;
            let allowed = match class.semester_id {
                Some(_) => self.semesters.iter().any(|s| {
                    class.path.starts_with(&format!("{s}/classes/"))
                        && class.path.split('/').count() == 4
                }),
                None => class.path.starts_with("self-study/") && class.path.split('/').count() == 2,
            };
            if !allowed || !ids.insert(class.id) || !paths.insert(class.path.to_lowercase()) {
                return Err(crate::error::AppError::new(
                    "invalid_library",
                    "Class identities and paths must be unique and stay in their workspace.",
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum SemesterStatus {
    Active,
    Archived,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SemesterInput {
    pub label: String,
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
}
impl SemesterInput {
    pub fn validate(&self) -> Result<()> {
        validate_text(&self.label, "Semester name", 80)?;
        if self
            .start_date
            .zip(self.end_date)
            .is_some_and(|(a, b)| a > b)
        {
            return Err(crate::error::AppError::new(
                "invalid_dates",
                "The end date must follow the start date.",
            ));
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Semester {
    #[schemars(range(min = 1, max = 1))]
    pub schema_version: u32,
    pub id: Uuid,
    pub revision_id: Uuid,
    pub parent_revision_ids: Vec<Uuid>,
    pub writer_device_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub label: String,
    pub status: SemesterStatus,
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
}
impl Semester {
    pub fn new(input: SemesterInput, device: Uuid) -> Result<Self> {
        input.validate()?;
        let now = Utc::now();
        Ok(Self {
            schema_version: 1,
            id: Uuid::new_v4(),
            revision_id: Uuid::new_v4(),
            parent_revision_ids: vec![],
            writer_device_id: device,
            created_at: now,
            updated_at: now,
            label: input.label.trim().into(),
            status: SemesterStatus::Active,
            start_date: input.start_date,
            end_date: input.end_date,
        })
    }
}
impl RevisionRecord for Semester {
    fn id(&self) -> Uuid {
        self.id
    }
    fn revision(&self) -> Uuid {
        self.revision_id
    }
    fn parents(&self) -> &[Uuid] {
        &self.parent_revision_ids
    }
    fn validate(&self) -> Result<()> {
        validate_version(self.schema_version)?;
        SemesterInput {
            label: self.label.clone(),
            start_date: self.start_date,
            end_date: self.end_date,
        }
        .validate()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppSettings {
    #[schemars(range(min = 1, max = 1))]
    pub schema_version: u32,
    pub appearance_mode: String,
    pub custom_themes: Vec<serde_json::Value>,
    pub sync_enabled: bool,
    #[serde(default)]
    pub school_theme: Option<serde_json::Value>,
    /// Core plugins, all off until the learner turns them on. Omitted from the
    /// file while all are off, so older app versions keep reading it.
    #[serde(default, skip_serializing_if = "PluginSettings::is_default")]
    pub plugins: PluginSettings,
}
/// Optional study features. Running code locally is a separate, per-device
/// permission and is never stored here, so it never syncs to another computer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginSettings {
    #[serde(default)]
    pub coding_questions: bool,
    #[serde(default)]
    pub drawing_pad: bool,
    #[serde(default)]
    pub flashcards: bool,
    #[serde(default)]
    pub rich_code_blocks: bool,
    #[serde(default)]
    pub session_notes: bool,
}
impl PluginSettings {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            appearance_mode: "dark".into(),
            custom_themes: vec![],
            sync_enabled: false,
            school_theme: None,
            plugins: PluginSettings::default(),
        }
    }
}
