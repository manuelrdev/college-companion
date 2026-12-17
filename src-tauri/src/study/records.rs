use crate::{
    error::{AppError, Result},
    records::{validate_text, validate_version, RevisionRecord},
};
use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

macro_rules! record {
    ($name:ident { $($(#[$meta:meta])* $field:ident : $ty:ty),* $(,)? })=>{
        #[derive(Debug,Clone,Serialize,Deserialize,JsonSchema)]
        #[serde(rename_all="camelCase",deny_unknown_fields)]
        pub struct $name {
            #[schemars(range(min=1,max=1))] pub schema_version:u32,
            pub id:Uuid,pub revision_id:Uuid,pub parent_revision_ids:Vec<Uuid>,
            pub writer_device_id:Uuid,pub created_at:DateTime<Utc>,pub updated_at:DateTime<Utc>,
            $($(#[$meta])* pub $field:$ty),*
        }
        impl RevisionRecord for $name {
            fn id(&self)->Uuid{self.id} fn revision(&self)->Uuid{self.revision_id} fn parents(&self)->&[Uuid]{&self.parent_revision_ids}
            fn validate(&self)->Result<()> {validate_version(self.schema_version)?;validate_text(&self.title,"Title",200)?;self.validate_fields()}
        }
        impl $name {
            pub fn next(&mut self,device:Uuid)->Uuid{let expected=self.revision_id;self.parent_revision_ids=vec![expected];self.revision_id=Uuid::new_v4();self.writer_device_id=device;self.updated_at=Utc::now();expected}
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    #[default]
    Measure,
    Plan,
    Teach,
    Practice,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Citation {
    pub id: Uuid,
    pub class_id: Uuid,
    pub source_id: Option<Uuid>,
    pub relative_path: String,
    pub title: String,
    pub source_hash: String,
    pub page: Option<u32>,
    pub start_seconds: Option<f64>,
    pub end_seconds: Option<f64>,
    pub excerpt: String,
    pub label: String,
}
impl Citation {
    pub fn validate(&self) -> Result<()> {
        crate::storage::validate_relative(&self.relative_path)?;
        if self.page.is_some_and(|p| p == 0 || p > 1000)
            || self
                .start_seconds
                .zip(self.end_seconds)
                .is_some_and(|(a, b)| a > b)
            || self.start_seconds.is_some_and(|s| s > 10800.)
            || self.end_seconds.is_some_and(|s| s > 10800.)
            || self.excerpt.len() > 12000
            || self.title.len() > 400
            || self.source_hash.len() != 64
            || !self.source_hash.bytes().all(|b| b.is_ascii_hexdigit())
            || self.start_seconds.is_some_and(|s| !s.is_finite() || s < 0.)
            || self.end_seconds.is_some_and(|s| !s.is_finite() || s < 0.)
        {
            return Err(AppError::new(
                "invalid_citation",
                "This source citation is invalid.",
            ));
        }
        Ok(())
    }
}
record!(Chapter {
    title: String,
    order: u32,
    goal: String
});
record!(Material {title:String,chapter_id:Option<Uuid>,filename:String,kind:String,original_path:String,sha256:String,size:u64,status:String,error:Option<String>,warnings:Vec<String>,chunk_count:usize});
/// How deep an idea or trajectory milestone goes: a first intuition, the core
/// mechanics, or mastery-level edge cases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum MasteryTier {
    Primer,
    Core,
    Mastery,
}
/// Most prerequisite edges one idea may declare.
pub const MAX_PREREQUISITES: usize = 32;
record!(Proposition {
    title: String,
    body: String,
    citations: Vec<Citation>,
    /// Ideas that must be understood first. Edges always keep the knowledge
    /// graph acyclic; they are validated against the whole class before saving.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    prerequisites: Vec<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mastery_tier: Option<MasteryTier>,
});
record!(ReasoningChain {title:String,steps:Vec<Uuid>,explanation:String,citations:Vec<Citation>});

fn invalid() -> AppError {
    AppError::new("invalid_study_record","This study record exceeds its safe limits or has invalid source information. The original is preserved.")
}
fn validate_citations(values: &[Citation]) -> Result<()> {
    if values.len() > 12 {
        return Err(invalid());
    }
    for value in values {
        value.validate()?;
    }
    Ok(())
}
impl Chapter {
    fn validate_fields(&self) -> Result<()> {
        if self.goal.len() > 4000 || self.order > 100000 {
            return Err(invalid());
        }
        Ok(())
    }
}
impl Material {
    fn validate_fields(&self) -> Result<()> {
        crate::storage::validate_relative(&self.original_path)?;
        crate::sync::engine::portable_key(&self.filename)?;
        if self.original_path != format!("materials/originals/{}/{}", self.id, self.filename)
            || !valid_hash(&self.sha256)
            || self.size > 8 * 1024 * 1024 * 1024
            || self.chunk_count > 10000
            || self.warnings.len() > 32
            || self.warnings.iter().any(|s| s.len() > 4000)
            || self.error.as_ref().is_some_and(|s| s.len() > 4000)
            || !["text", "pdf", "slides", "image", "audio", "video"].contains(&self.kind.as_str())
            || ![
                "queued",
                "running",
                "ready",
                "needs-text",
                "failed",
                "canceled",
            ]
            .contains(&self.status.as_str())
        {
            return Err(invalid());
        }
        Ok(())
    }
}
impl Proposition {
    fn validate_fields(&self) -> Result<()> {
        if self.body.len() > 16000
            || self.prerequisites.len() > MAX_PREREQUISITES
            || self.prerequisites.contains(&self.id)
            || self
                .prerequisites
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len()
                != self.prerequisites.len()
        {
            return Err(invalid());
        }
        validate_citations(&self.citations)
    }
}
impl ReasoningChain {
    fn validate_fields(&self) -> Result<()> {
        if self.explanation.len() > 16000
            || self.steps.len() < 2
            || self.steps.len() > 100
            || self
                .steps
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len()
                != self.steps.len()
        {
            return Err(invalid());
        }
        validate_citations(&self.citations)
    }
}
fn valid_hash(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Chunk {
    pub id: Uuid,
    pub text: String,
    pub page: Option<u32>,
    pub start_seconds: Option<f64>,
    pub end_seconds: Option<f64>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Chunks {
    #[schemars(range(min = 1, max = 1))]
    pub schema_version: u32,
    pub source_id: Uuid,
    pub source_hash: String,
    pub chunks: Vec<Chunk>,
}
impl Chunks {
    pub fn validate(&self) -> Result<()> {
        validate_version(self.schema_version)?;
        if !valid_hash(&self.source_hash) || self.chunks.len() > 10000 {
            return Err(invalid());
        }
        for chunk in &self.chunks {
            if chunk.text.len() > 12000
                || chunk.page.is_some_and(|p| p == 0 || p > 1000)
                || chunk
                    .start_seconds
                    .is_some_and(|t| !t.is_finite() || t < 0.)
                || chunk.end_seconds.is_some_and(|t| !t.is_finite() || t < 0.)
            {
                return Err(invalid());
            }
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChapterInput {
    pub id: Option<Uuid>,
    pub expected_revision: Option<Uuid>,
    pub title: String,
    pub order: u32,
    pub goal: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IdeaInput {
    pub id: Option<Uuid>,
    pub expected_revision: Option<Uuid>,
    pub title: String,
    pub body: String,
    pub citations: Vec<Citation>,
}
/// Replaces one idea's prerequisite edges and depth tier.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IdeaLinksInput {
    pub id: Uuid,
    pub expected_revision: Uuid,
    pub prerequisites: Vec<Uuid>,
    #[serde(default)]
    pub mastery_tier: Option<MasteryTier>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChainInput {
    pub id: Option<Uuid>,
    pub expected_revision: Option<Uuid>,
    pub title: String,
    pub explanation: String,
    pub steps: Vec<Uuid>,
    pub citations: Vec<Citation>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudyStatus {
    pub chapters: Vec<Chapter>,
    pub materials: Vec<Material>,
    pub propositions: Vec<Proposition>,
    pub chains: Vec<ReasoningChain>,
    pub reviews: Vec<super::review::ReviewCard>,
    pub layout: serde_json::Value,
}
