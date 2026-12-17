use crate::{
    error::{AppError, Result},
    records::validate_version,
};
use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Openai,
    Anthropic,
    Gemini,
    Copilot,
}
impl Provider {
    pub fn id(self) -> &'static str {
        match self {
            Self::Openai => "openai",
            Self::Anthropic => "anthropic",
            Self::Gemini => "gemini",
            Self::Copilot => "copilot",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Openai => "OpenAI",
            Self::Anthropic => "Anthropic",
            Self::Gemini => "Google Gemini",
            Self::Copilot => "GitHub Copilot",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    Strong,
    Cheap,
    Vision,
    Coding,
}
impl Tier {
    pub const ALL: [Self; 4] = [Self::Strong, Self::Cheap, Self::Vision, Self::Coding];
    pub fn id(self) -> &'static str {
        match self {
            Self::Strong => "strong",
            Self::Cheap => "cheap",
            Self::Vision => "vision",
            Self::Coding => "coding",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Pricing {
    pub input: f64,
    pub cached_input: f64,
    pub cache_write: f64,
    pub output: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Model {
    pub id: String,
    pub provider: Provider,
    pub api_id: String,
    pub name: String,
    pub recommended_tiers: Vec<Tier>,
    pub strengths: Vec<String>,
    pub vision: bool,
    pub efforts: Vec<String>,
    pub pricing: Option<Pricing>,
    pub documentation_url: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Catalog {
    #[schemars(range(min = 1, max = 1))]
    pub schema_version: u32,
    pub catalog_version: String,
    pub models: Vec<Model>,
}
impl Catalog {
    pub fn validate(&self) -> Result<()> {
        validate_version(self.schema_version)?;
        if self.models.is_empty() || self.models.len() > 500 {
            return Err(AppError::new(
                "invalid_catalog",
                "The model catalog must contain between 1 and 500 models.",
            ));
        }
        let mut ids = std::collections::HashSet::new();
        for model in &self.models {
            if !ids.insert(&model.id)
                || model.id != format!("{}:{}", model.provider.id(), model.api_id)
                || model.api_id.is_empty()
                || model.api_id.len() > 120
                || !model
                    .api_id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-._:".contains(c))
                || model.name.is_empty()
                || model.name.len() > 160
                || !model.documentation_url.starts_with("https://")
                || model
                    .efforts
                    .iter()
                    .any(|e| !["low", "medium", "high", "xhigh"].contains(&e.as_str()))
            {
                return Err(AppError::new("invalid_catalog", "A model catalog entry is invalid. Check its ID, provider, documentation, and reasoning settings."));
            }
            if let Some(p) = &model.pricing {
                if [p.input, p.output, p.cached_input, p.cache_write]
                    .iter()
                    .any(|v| !v.is_finite() || *v < 0.)
                {
                    return Err(AppError::new(
                        "invalid_catalog",
                        "Model prices must be finite nonnegative numbers.",
                    ));
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Connection {
    pub id: Uuid,
    pub provider: Provider,
    pub label: String,
    pub model_ids: Vec<String>,
    pub checked_at: DateTime<Utc>,
    #[serde(default)]
    pub auth_method: AuthMethod,
    #[serde(default)]
    pub account_name: Option<String>,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum AuthMethod {
    #[default]
    ApiKey,
    Chatgpt,
    Google,
    Copilot,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectInput {
    pub provider: Provider,
    pub label: String,
    pub api_key: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Binding {
    pub connection_id: Uuid,
    pub model_id: String,
    pub reasoning_effort: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelSettings {
    pub strong: Option<Binding>,
    pub cheap: Option<Binding>,
    pub vision: Option<Binding>,
    pub coding: Option<Binding>,
}
impl ModelSettings {
    pub fn empty() -> Self {
        Self {
            strong: None,
            cheap: None,
            vision: None,
            coding: None,
        }
    }
    pub fn get(&self, tier: Tier) -> Option<&Binding> {
        match tier {
            Tier::Strong => &self.strong,
            Tier::Cheap => &self.cheap,
            Tier::Vision => &self.vision,
            Tier::Coding => &self.coding,
        }
        .as_ref()
    }
    pub fn clear_connection(&mut self, id: Uuid) {
        for value in [
            &mut self.strong,
            &mut self.cheap,
            &mut self.vision,
            &mut self.coding,
        ] {
            if value.as_ref().is_some_and(|b| b.connection_id == id) {
                *value = None;
            }
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AiConfig {
    #[schemars(range(min = 1, max = 1))]
    pub schema_version: u32,
    pub revision_id: Uuid,
    pub connections: Vec<Connection>,
    pub models: ModelSettings,
}
impl Default for AiConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            revision_id: Uuid::new_v4(),
            connections: vec![],
            models: ModelSettings::empty(),
        }
    }
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiStatus {
    pub revision_id: Uuid,
    pub connections: Vec<Connection>,
    pub models: ModelSettings,
    pub catalog: Catalog,
    pub ready: bool,
    pub setup_issues: Vec<String>,
    pub test_mode: bool,
    pub plan_only: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Usage {
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub cached_input_tokens: u64,
    pub cache_write_tokens: u64,
    pub reasoning_tokens: u64,
}
impl Usage {
    pub fn estimate(&self, pricing: Option<&Pricing>) -> Option<f64> {
        let p = pricing?;
        let input = self.input_tokens?;
        let output = self.output_tokens?;
        let uncached = input
            .checked_sub(self.cached_input_tokens)?
            .checked_sub(self.cache_write_tokens)?;
        Some(
            (uncached as f64 * p.input
                + self.cached_input_tokens as f64 * p.cached_input
                + self.cache_write_tokens as f64 * p.cache_write
                + output as f64 * p.output)
                / 1_000_000.,
        )
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum MessageRole {
    User,
    Assistant,
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum MessageStatus {
    Pending,
    Complete,
    Failed,
    Canceled,
    Interrupted,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Attribution {
    pub tier: Tier,
    pub provider: Provider,
    pub model_id: String,
    pub model_name: String,
    pub reason: String,
    #[serde(default)]
    pub auth_method: AuthMethod,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChatMessage {
    pub id: Uuid,
    pub role: MessageRole,
    pub content: String,
    pub think_out_loud: Option<String>,
    pub created_at: DateTime<Utc>,
    pub request_id: Uuid,
    pub status: MessageStatus,
    pub attribution: Option<Attribution>,
    pub error: Option<String>,
    pub error_code: Option<String>,
    pub operation_ids: Vec<Uuid>,
    pub usage: Option<Usage>,
    pub estimated_usd: Option<f64>,
    /// The learner's stated confidence for a Measure or Practice answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<crate::study::review::Confidence>,
    /// Images attached to a learner turn; stored under `sessions/attachments/`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<ImageAttachment>,
    /// What the segregated context window held for this reply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<ContextStats>,
}
/// Size of each context slot sent with one tutoring reply.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContextStats {
    pub budget_tokens: u32,
    pub approx_tokens: u32,
    pub dag_nodes: u32,
    pub source_chunks: u32,
    pub recent_turns: u32,
    pub summarized_turns: u32,
    pub trajectory_milestones: u32,
}
/// One stop on a single-session learning trajectory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Milestone {
    pub id: Uuid,
    pub title: String,
    pub stage: crate::study::records::MasteryTier,
    #[serde(default)]
    pub focus: String,
    #[serde(default)]
    pub covered: bool,
}
/// The Primer → Core Mechanics → Mastery plan for one deep session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Trajectory {
    pub title: String,
    pub milestones: Vec<Milestone>,
    pub updated_at: DateTime<Utc>,
}
impl Trajectory {
    pub const MAX_MILESTONES: usize = 40;
    /// The first milestone not yet covered.
    pub fn current(&self) -> Option<&Milestone> {
        self.milestones.iter().find(|m| !m.covered)
    }
    fn valid(&self) -> bool {
        let mut ids = std::collections::HashSet::new();
        !self.title.trim().is_empty()
            && self.title.len() <= 200
            && !self.milestones.is_empty()
            && self.milestones.len() <= Self::MAX_MILESTONES
            && self.milestones.iter().all(|m| {
                ids.insert(m.id)
                    && !m.title.trim().is_empty()
                    && m.title.len() <= 200
                    && m.focus.len() <= 600
            })
    }
}
/// Rolling summary of turns that have left the verbatim recent window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSummary {
    pub text: String,
    /// The newest message the summary covers.
    pub through_message_id: Uuid,
    pub summarized_messages: u32,
    pub updated_at: DateTime<Utc>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImageAttachment {
    pub id: Uuid,
    pub mime_type: String,
    pub size: u64,
}
/// Long single-session masterclasses keep more turns; the context window
/// sends only a bounded slice of them.
pub const MAX_SESSION_MESSAGES: usize = 600;
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Session {
    #[schemars(range(min = 1, max = 2))]
    pub schema_version: u32,
    pub id: Uuid,
    pub revision_id: Uuid,
    pub parent_revision_ids: Vec<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub writer_device_id: Uuid,
    pub class_id: Uuid,
    pub title: String,
    pub intent: Option<Tier>,
    pub messages: Vec<ChatMessage>,
    #[serde(default)]
    pub chapter_id: Option<Uuid>,
    #[serde(default)]
    pub phase: crate::study::records::Phase,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub citation_map: std::collections::BTreeMap<Uuid, Vec<crate::study::records::Citation>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trajectory: Option<Trajectory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<ConversationSummary>,
}
impl Session {
    pub fn validate(&self) -> Result<()> {
        if ![1, 2].contains(&self.schema_version) {
            return Err(AppError::new(
                "unsupported_version",
                "This session uses a newer format. Its files were preserved.",
            ));
        }
        for citations in self.citation_map.values() {
            if citations.len() > 12 {
                return Err(AppError::new(
                    "invalid_citation",
                    "Too many source citations.",
                ));
            }
            for citation in citations {
                citation.validate()?;
            }
        }
        if self.trajectory.as_ref().is_some_and(|t| !t.valid())
            || self.summary.as_ref().is_some_and(|s| s.text.len() > 16_000)
        {
            return Err(AppError::new(
                "session_limit",
                "This session's learning trajectory or summary is invalid. Your conversation is preserved.",
            ));
        }
        let mut ids = std::collections::HashSet::new();
        if self.messages.len() > MAX_SESSION_MESSAGES
            || self.title.len() > 500
            || serde_json::to_vec(self)?.len() > 1_800_000
            || self.messages.iter().any(|m| {
                !ids.insert(m.id)
                    || m.attachments.len() > super::attachments::MAX_PER_MESSAGE
                    || m.attachments.iter().any(|a| {
                        a.size > super::attachments::MAX_BYTES as u64
                            || super::attachments::extension(&a.mime_type).is_err()
                    })
                    || m.content.len() > 150_000
                    || m.think_out_loud.as_ref().is_some_and(|s| s.len() > 16_000)
            })
        {
            return Err(AppError::new("session_limit", "This session is too large or invalid. Start a new session; your saved conversation is preserved."));
        }
        Ok(())
    }
}
impl crate::records::RevisionRecord for Session {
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
        self.validate()
    }
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    pub id: Uuid,
    pub title: String,
    pub updated_at: DateTime<Utc>,
    pub message_count: usize,
}
#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RoutingMode {
    #[default]
    Auto,
    ForceCoding,
    Conceptual,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SendInput {
    pub class_id: Uuid,
    pub session_id: Option<Uuid>,
    pub expected_revision: Option<Uuid>,
    pub request_id: Uuid,
    pub prompt: String,
    pub think_out_loud: Option<String>,
    pub mode: RoutingMode,
    pub retry_message_id: Option<Uuid>,
    pub chapter_id: Option<Uuid>,
    pub phase: Option<crate::study::records::Phase>,
    pub memory_scope: Option<crate::index::SearchScope>,
    #[serde(default)]
    pub confidence: Option<crate::study::review::Confidence>,
    /// Images previously stored with `chat_image_add`; they route the turn to Vision.
    #[serde(default)]
    pub attachment_ids: Vec<Uuid>,
    /// Grounds a "Fix in chat" turn in this saved idea's own citations.
    #[serde(default)]
    pub proposition_id: Option<Uuid>,
}
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Spend {
    pub known_estimated_usd: f64,
    pub unknown_cost_operations: u64,
    pub operation_count: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
}
#[derive(Debug, Clone, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ChatEvent {
    Started {
        session: Session,
    },
    Status {
        label: String,
    },
    Routed {
        attribution: Attribution,
    },
    Delta {
        text: String,
    },
    Finished {
        session: Session,
        spend: Spend,
        warning: Option<String>,
    },
}
