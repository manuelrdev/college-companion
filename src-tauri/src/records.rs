use crate::error::{AppError, Result};
use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LearningPreferences {
    pub explanation_style: ExplanationStyle,
    pub depth: Depth,
    pub quiz_style: QuizStyle,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ExplanationStyle {
    Balanced,
    StepByStep,
    Visual,
    Concise,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Depth {
    Foundations,
    Balanced,
    InDepth,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum QuizStyle {
    Mixed,
    ShortAnswer,
    MultipleChoice,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum AcademicLevel {
    Freshman,
    Sophomore,
    Junior,
    Senior,
    Graduate,
    SelfLearner,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfileInput {
    pub name: String,
    pub major_or_course: String,
    pub academic_level: AcademicLevel,
    pub learning_preferences: LearningPreferences,
    #[serde(default)]
    pub school_website_url: Option<String>,
    /// None keeps the saved picture, an empty string removes it.
    #[serde(default)]
    pub avatar_data_url: Option<String>,
}

pub const AVATAR_MAX_BYTES: usize = 350 * 1024;
const AVATAR_PREFIXES: [&str; 3] = [
    "data:image/png;base64,",
    "data:image/jpeg;base64,",
    "data:image/webp;base64,",
];
/// Inline profile pictures render offline under the CSP's `img-src data:` and
/// travel inside profile.json. Only small PNG/JPEG/WebP data URLs are accepted.
pub fn validate_avatar(value: &str) -> Result<()> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let invalid = || {
        AppError::new(
            "validation",
            "Use a PNG, JPEG, or WebP profile picture under 350 KB.",
        )
    };
    if value.len() > AVATAR_MAX_BYTES {
        return Err(invalid());
    }
    let payload = AVATAR_PREFIXES
        .iter()
        .find_map(|prefix| value.strip_prefix(prefix))
        .ok_or_else(invalid)?;
    let bytes = STANDARD.decode(payload).map_err(|_| invalid())?;
    let signature_ok = match value.as_bytes()[11] {
        b'p' => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        b'j' => bytes.starts_with(&[0xFF, 0xD8, 0xFF]),
        _ => bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
    };
    if !signature_ok {
        return Err(invalid());
    }
    Ok(())
}

impl ProfileInput {
    pub fn validate(&self) -> Result<()> {
        validate_text(&self.name, "Name", 80)?;
        if let Some(avatar) = self.avatar_data_url.as_deref().filter(|v| !v.is_empty()) {
            validate_avatar(avatar)?;
        }
        if let Some(url) = self
            .school_website_url
            .as_ref()
            .filter(|u| !u.trim().is_empty())
        {
            let parsed = reqwest::Url::parse(url)
                .map_err(|_| AppError::new("validation", "Use an HTTPS school website URL."))?;
            if url.len() > 2048
                || parsed.scheme() != "https"
                || parsed.host_str().is_none()
                || !parsed.username().is_empty()
                || parsed.password().is_some()
            {
                return Err(AppError::new(
                    "validation",
                    "Use an HTTPS school website URL without credentials.",
                ));
            }
        }
        validate_text(&self.major_or_course, "Major or course", 120)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Profile {
    #[schemars(range(min = 1, max = 2))]
    pub schema_version: u32,
    pub id: Uuid,
    pub revision_id: Uuid,
    pub parent_revision_ids: Vec<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub writer_device_id: Uuid,
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    #[schemars(length(min = 1, max = 120))]
    pub major_or_course: String,
    pub academic_level: AcademicLevel,
    pub learning_preferences: LearningPreferences,
    #[serde(default)]
    pub school_website_url: Option<String>,
    #[serde(default)]
    pub active_theme_id: Option<String>,
    /// Omitted when unset so profiles stay readable by earlier app versions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(max = 358400))]
    pub avatar_data_url: Option<String>,
}

impl Profile {
    pub fn new(input: ProfileInput, device: Uuid) -> Result<Self> {
        input.validate()?;
        let now = Utc::now();
        Ok(Self {
            schema_version: 1,
            id: Uuid::new_v4(),
            revision_id: Uuid::new_v4(),
            parent_revision_ids: vec![],
            created_at: now,
            updated_at: now,
            writer_device_id: device,
            name: input.name.trim().into(),
            major_or_course: input.major_or_course.trim().into(),
            academic_level: input.academic_level,
            learning_preferences: input.learning_preferences,
            school_website_url: input.school_website_url.filter(|u| !u.trim().is_empty()),
            active_theme_id: None,
            avatar_data_url: input.avatar_data_url.filter(|u| !u.is_empty()),
        })
    }
    pub fn validate(&self) -> Result<()> {
        if ![1, 2].contains(&self.schema_version) {
            return Err(AppError::new(
                "unsupported_version",
                "This profile uses a newer format. Its files have not been changed.",
            ));
        }
        validate_text(&self.name, "Name", 80)?;
        validate_text(&self.major_or_course, "Major or course", 120)?;
        if let Some(avatar) = &self.avatar_data_url {
            validate_avatar(avatar)?;
        }
        validate_dates(self.created_at, self.updated_at)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Accent {
    Indigo,
    Sage,
    Amber,
    Rose,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClassInput {
    pub title: String,
    pub course_code: String,
    pub description: String,
    pub accent: Accent,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Chapter {
    pub id: Uuid,
    pub title: String,
    pub order: u32,
    pub folder: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClassRecord {
    #[schemars(range(min = 1, max = 1))]
    pub schema_version: u32,
    pub id: Uuid,
    pub revision_id: Uuid,
    pub parent_revision_ids: Vec<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub writer_device_id: Uuid,
    #[schemars(length(min = 1, max = 100))]
    pub title: String,
    #[schemars(length(max = 40))]
    pub course_code: String,
    #[schemars(length(max = 500))]
    pub description: String,
    pub accent: Accent,
    pub chapters: Vec<Chapter>,
    // Reserved ingestion collections are preserved when an existing class is reopened.
    pub source_manifest: Vec<serde_json::Value>,
    pub schedule: Vec<serde_json::Value>,
}

impl ClassRecord {
    pub fn new(input: ClassInput, device: Uuid) -> Result<Self> {
        validate_text(&input.title, "Class name", 100)?;
        validate_optional_text(&input.course_code, "Course code", 40)?;
        validate_optional_text(&input.description, "Description", 500)?;
        let now = Utc::now();
        Ok(Self {
            schema_version: 1,
            id: Uuid::new_v4(),
            revision_id: Uuid::new_v4(),
            parent_revision_ids: vec![],
            created_at: now,
            updated_at: now,
            writer_device_id: device,
            title: input.title.trim().into(),
            course_code: input.course_code.trim().into(),
            description: input.description.trim().into(),
            accent: input.accent,
            chapters: vec![],
            source_manifest: vec![],
            schedule: vec![],
        })
    }
    pub fn validate(&self) -> Result<()> {
        validate_version(self.schema_version)?;
        validate_text(&self.title, "Class name", 100)?;
        validate_optional_text(&self.course_code, "Course code", 40)?;
        validate_optional_text(&self.description, "Description", 500)?;
        validate_dates(self.created_at, self.updated_at)?;
        for chapter in &self.chapters {
            validate_text(&chapter.title, "Chapter title", 200)?;
            crate::storage::validate_relative(&chapter.folder)?;
        }
        Ok(())
    }
}

pub trait RevisionRecord: Serialize + serde::de::DeserializeOwned {
    fn supported_versions() -> &'static [u64] {
        &[1]
    }
    fn id(&self) -> Uuid;
    fn revision(&self) -> Uuid;
    fn parents(&self) -> &[Uuid];
    fn validate(&self) -> Result<()>;
}

macro_rules! revision_record {
    ($kind:ty) => {
        impl RevisionRecord for $kind {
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
                self.validate()
            }
        }
    };
}
impl RevisionRecord for Profile {
    fn supported_versions() -> &'static [u64] {
        &[1, 2]
    }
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
        Profile::validate(self)
    }
}
revision_record!(ClassRecord);

pub fn validate_version(version: u32) -> Result<()> {
    if version != 1 {
        return Err(AppError::new("unsupported_version", format!("This record uses schema version {version}. This build supports version 1. Its files have not been changed.")));
    }
    Ok(())
}
fn validate_dates(created: DateTime<Utc>, updated: DateTime<Utc>) -> Result<()> {
    if updated < created {
        return Err(AppError::new(
            "invalid_record",
            "A record's update date precedes its creation date.",
        ));
    }
    Ok(())
}
pub fn validate_text(value: &str, label: &str, limit: usize) -> Result<()> {
    if value.trim().is_empty() {
        return Err(AppError::new("validation", format!("{label} is required.")));
    }
    validate_optional_text(value, label, limit)
}
fn validate_optional_text(value: &str, label: &str, limit: usize) -> Result<()> {
    if value.chars().count() > limit || value.chars().any(|ch| ch.is_control() && ch != '\n') {
        return Err(AppError::new(
            "validation",
            format!(
                "{label} must be at most {limit} characters and contain no control characters."
            ),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod contract_tests {
    use super::*;
    #[test]
    fn published_schemas_match_native_records_and_validate_real_serialization() {
        let profile = Profile::new(crate::storage::tests::input(), Uuid::new_v4()).unwrap();
        let class = ClassRecord::new(
            ClassInput {
                title: "Synthetic Physics".into(),
                course_code: "PHY 101".into(),
                description: "".into(),
                accent: Accent::Sage,
            },
            Uuid::new_v4(),
        )
        .unwrap();
        for (name, generated, record) in [
            (
                "profile",
                serde_json::to_value(schemars::schema_for!(Profile)).unwrap(),
                serde_json::to_value(profile).unwrap(),
            ),
            (
                "class",
                serde_json::to_value(schemars::schema_for!(ClassRecord)).unwrap(),
                serde_json::to_value(class).unwrap(),
            ),
        ] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("../schemas/{name}.schema.json"));
            let published: serde_json::Value = serde_json::from_str(
                &std::fs::read_to_string(path)
                    .expect("Run cargo run --example export_schemas to regenerate schemas"),
            )
            .unwrap();
            assert_eq!(published, generated, "Published {name} schema drifted");
            assert!(jsonschema::is_valid(&published, &record));
            let mut invalid = record.clone();
            invalid["schemaVersion"] = serde_json::json!(99);
            assert!(!jsonschema::is_valid(&published, &invalid));
        }
    }
}
