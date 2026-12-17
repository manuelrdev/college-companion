use super::types::*;
use crate::{
    error::{AppError, Result},
    storage::{atomic_json, read_json, safe_join, write_revision},
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Draft {
    schema_version: u32,
    base_revision: Uuid,
    message: ChatMessage,
}
pub fn load(root: &Path, id: Uuid, class: Uuid) -> Result<Session> {
    let value: Session = crate::storage::read_json_versions(
        &safe_join(root, &format!("sessions/{id}.json"))?,
        &[1, 2],
    )?;
    value.validate()?;
    if value.id != id || value.class_id != class {
        return Err(AppError::new(
            "invalid_session",
            "This session does not belong to the selected class.",
        ));
    }
    Ok(value)
}
pub fn save(root: &Path, session: &mut Session, expected: Option<Uuid>) -> Result<()> {
    crate::library::ensure_writable_class(root)?;
    session.parent_revision_ids = expected.into_iter().collect();
    session.revision_id = Uuid::new_v4();
    session.updated_at = Utc::now();
    let folder = safe_join(root, "sessions")?;
    fs::create_dir_all(folder)?;
    write_revision(
        root,
        &format!("sessions/{}.json", session.id),
        session,
        expected,
    )
}
fn draft_path(support: &Path, session: &Session) -> Result<PathBuf> {
    let folder = safe_join(support, &format!("drafts/{}", session.class_id))?;
    fs::create_dir_all(folder)?;
    safe_join(
        support,
        &format!("drafts/{}/{}.json", session.class_id, session.id),
    )
}
pub fn checkpoint(support: &Path, session: &Session) -> Result<()> {
    let message = session
        .messages
        .last()
        .ok_or_else(|| AppError::new("invalid_session", "No active reply is available."))?;
    atomic_json(
        &draft_path(support, session)?,
        &Draft {
            schema_version: 1,
            base_revision: session.revision_id,
            message: message.clone(),
        },
        true,
    )
}
pub fn clear_draft(support: &Path, session: &Session) {
    if let Ok(path) = draft_path(support, session) {
        let _ = fs::remove_file(path);
    }
}
pub fn recover(root: &Path, support: &Path, session: &mut Session) -> Result<()> {
    let Some(last) = session.messages.last() else {
        return Ok(());
    };
    if last.status != MessageStatus::Pending {
        return Ok(());
    }
    // Browsing archived sessions must never cause an implicit recovery write.
    if crate::library::ensure_writable_class(root).is_err() {
        return Ok(());
    }
    let expected = session.revision_id;
    let path = draft_path(support, session)?;
    if path.try_exists()? {
        if let Ok(draft) = read_json::<Draft>(&path) {
            if draft.base_revision == expected
                && draft.message.id == last.id
                && draft.message.request_id == last.request_id
            {
                *session.messages.last_mut().unwrap() = draft.message;
            }
        }
    }
    let last = session.messages.last_mut().unwrap();
    last.status = MessageStatus::Interrupted;
    last.error_code = Some("interrupted".into());
    last.error=Some("This reply was interrupted when the app closed. Its last local checkpoint is restored; provider cost may be incomplete.".into());
    save(root, session, Some(expected))?;
    clear_draft(support, session);
    Ok(())
}
pub fn preserve_conflict(root: &Path, session: &Session) -> Result<()> {
    crate::library::ensure_writable_class(root)?;
    let folder = safe_join(root, "conflicts")?;
    fs::create_dir_all(folder)?;
    crate::library::write::coordinated(root, session.writer_device_id, || {
        atomic_json(
            &safe_join(
                root,
                &format!(
                    "conflicts/session-{}-{}.json",
                    session.id, session.revision_id
                ),
            )?,
            session,
            false,
        )
    })
}
pub fn prepare(root: &Path, device: Uuid, input: &SendInput) -> Result<Session> {
    prepare_grounded(root, device, input, vec![])
}
pub fn prepare_grounded(
    root: &Path,
    device: Uuid,
    input: &SendInput,
    citations: Vec<crate::study::records::Citation>,
) -> Result<Session> {
    crate::library::ensure_writable_class(root)?;
    let now = Utc::now();
    let mut session = if let Some(id) = input.session_id {
        let value = load(root, id, input.class_id)?;
        if input.expected_revision != Some(value.revision_id) {
            return Err(AppError::new("revision_conflict","This session changed on disk. Reload it before sending; your prompt is still available."));
        }
        value
    } else {
        if input.expected_revision.is_some() || input.retry_message_id.is_some() {
            return Err(AppError::new(
                "invalid_session",
                "Choose a saved session before retrying.",
            ));
        }
        Session {
            schema_version: 1,
            id: Uuid::new_v4(),
            revision_id: Uuid::new_v4(),
            parent_revision_ids: vec![],
            created_at: now,
            updated_at: now,
            writer_device_id: device,
            class_id: input.class_id,
            title: input.prompt.trim().chars().take(70).collect(),
            intent: None,
            messages: vec![],
            chapter_id: input.chapter_id,
            phase: input.phase.unwrap_or_default(),
            citation_map: Default::default(),
            trajectory: None,
            summary: None,
        }
    };
    if session
        .messages
        .iter()
        .any(|m| m.request_id == input.request_id)
    {
        return Err(AppError::new(
            "duplicate_request",
            "This request was already saved. Reload the session to see its result.",
        ));
    }
    let mut attachments = vec![];
    if let Some(id) = input.retry_message_id {
        let last = session
            .messages
            .last()
            .ok_or_else(|| AppError::new("invalid_retry", "There is no reply to retry."))?;
        if last.id != id
            || !matches!(
                last.status,
                MessageStatus::Failed | MessageStatus::Canceled | MessageStatus::Interrupted
            )
            || session.messages.len() < 2
        {
            return Err(AppError::new(
                "invalid_retry",
                "Only the latest failed, interrupted, or stopped reply can be retried.",
            ));
        }
        if let Some(previous) = session.messages.pop() {
            session.citation_map.remove(&previous.id);
        }
    } else {
        if session
            .messages
            .last()
            .is_some_and(|m| m.status == MessageStatus::Pending)
        {
            return Err(AppError::new(
                "chat_busy",
                "This session already has a reply in progress.",
            ));
        }
        if input.prompt.trim().is_empty()
            || input.prompt.chars().count() > 16_000
            || input
                .think_out_loud
                .as_ref()
                .is_some_and(|v| v.chars().count() > 4_000)
        {
            return Err(AppError::new("validation","Enter a question of at most 16,000 characters, with at most 4,000 characters of your reasoning."));
        }
        if input.attachment_ids.len() > super::attachments::MAX_PER_MESSAGE {
            return Err(AppError::new(
                "validation",
                "Attach at most four images to one message.",
            ));
        }
        for id in &input.attachment_ids {
            attachments.push(super::attachments::find(root, *id)?);
        }
        session.messages.push(ChatMessage {
            id: Uuid::new_v4(),
            role: MessageRole::User,
            content: input.prompt.trim().into(),
            think_out_loud: input
                .think_out_loud
                .clone()
                .filter(|s| !s.trim().is_empty()),
            created_at: now,
            request_id: input.request_id,
            status: MessageStatus::Complete,
            attribution: None,
            error: None,
            error_code: None,
            operation_ids: vec![],
            usage: None,
            estimated_usd: None,
            confidence: input.confidence,
            attachments: attachments.clone(),
            context: None,
        });
    }
    session.messages.push(ChatMessage {
        id: Uuid::new_v4(),
        role: MessageRole::Assistant,
        content: String::new(),
        think_out_loud: None,
        created_at: now,
        request_id: input.request_id,
        status: MessageStatus::Pending,
        attribution: None,
        error: None,
        error_code: None,
        operation_ids: vec![],
        usage: None,
        estimated_usd: None,
        confidence: None,
        attachments: vec![],
        context: None,
    });
    session.schema_version = 2;
    if let Some(phase) = input.phase {
        session.phase = phase;
    }
    if let Some(chapter) = input.chapter_id {
        session.chapter_id = Some(chapter);
    }
    if !citations.is_empty() {
        session
            .citation_map
            .insert(session.messages.last().unwrap().id, citations);
    }
    session.writer_device_id = device;
    session.validate()?;
    let expected = input.session_id.map(|_| session.revision_id);
    save(root, &mut session, expected)?;
    Ok(session)
}
pub fn prompt(session: &Session) -> Result<String> {
    let message = session
        .messages
        .iter()
        .rev()
        .find(|m| matches!(m.role, MessageRole::User))
        .ok_or_else(|| AppError::new("invalid_session", "The learner question is missing."))?;
    Ok(match &message.think_out_loud {
        Some(reasoning) => format!(
            "{}\n\nMy reasoning (Think Out Loud):\n{}",
            message.content, reasoning
        ),
        None => message.content.clone(),
    })
}
/// The learner turn as the model sees it, with structured confidence spelled out.
fn learner_text(message: &ChatMessage) -> String {
    let mut text = match &message.think_out_loud {
        Some(reasoning) => format!(
            "{}\n\nMy reasoning (Think Out Loud):\n{}",
            message.content, reasoning
        ),
        None => message.content.clone(),
    };
    if let Some(confidence) = message.confidence {
        text.push_str(match confidence {
            crate::study::review::Confidence::Low => "\n\n(My confidence: low, guessing)",
            crate::study::review::Confidence::Medium => "\n\n(My confidence: medium, fairly sure)",
            crate::study::review::Confidence::High => "\n\n(My confidence: high, certain)",
        });
    }
    if !message.attachments.is_empty() {
        text.push_str(&format!(
            "\n\n({} image{} attached)",
            message.attachments.len(),
            if message.attachments.len() == 1 {
                ""
            } else {
                "s"
            }
        ));
    }
    text
}
/// Whether the latest learner turn carries images, which routes it to Vision.
pub fn latest_images(session: &Session) -> &[ImageAttachment] {
    session
        .messages
        .iter()
        .rev()
        .find(|m| matches!(m.role, MessageRole::User))
        .map_or(&[], |m| m.attachments.as_slice())
}
/// Model context; only the latest learner turn's images are sent, to bound cost.
pub fn attach_images(
    root: &Path,
    session: &Session,
    messages: &mut [super::provider::WireMessage],
) -> Result<()> {
    let images = latest_images(session);
    if !images.is_empty() {
        let parts = images
            .iter()
            .map(|a| super::attachments::part(root, a))
            .collect::<Result<Vec<_>>>()?;
        if let Some(last) = messages.iter_mut().rev().find(|m| m.role == "user") {
            last.images = parts;
        }
    }
    Ok(())
}
/// Most verbatim messages in the recent-conversation slot.
pub const RECENT_MAX_MESSAGES: usize = 40;
/// The verbatim tail of the conversation that fits `max_chars`.
pub struct Recent {
    pub messages: Vec<super::provider::WireMessage>,
    /// Index in `session.messages` of the oldest message included; everything
    /// before it belongs to the summary slot.
    pub start: usize,
    pub chars: usize,
}
fn sendable(message: &ChatMessage) -> bool {
    message.status != MessageStatus::Pending && !message.content.is_empty()
}
pub fn recent(session: &Session, max_chars: usize) -> Recent {
    let mut included: Vec<(usize, super::provider::WireMessage)> = vec![];
    let mut length = 0;
    for (index, message) in session.messages.iter().enumerate().rev() {
        if !sendable(message) {
            continue;
        }
        let text = match message.role {
            MessageRole::User => learner_text(message),
            MessageRole::Assistant => message.content.clone(),
        };
        // The latest learner turn is always sent, even when it alone is long.
        if !included.is_empty()
            && (included.len() >= RECENT_MAX_MESSAGES || length + text.len() > max_chars)
        {
            break;
        }
        length += text.len();
        included.push((
            index,
            super::provider::WireMessage {
                role: match message.role {
                    MessageRole::User => "user",
                    MessageRole::Assistant => "assistant",
                },
                text,
                images: vec![],
            },
        ));
    }
    included.reverse();
    // Provider conversations start with the learner.
    while included.first().is_some_and(|(_, m)| m.role == "assistant") {
        length -= included[0].1.text.len();
        included.remove(0);
    }
    let start = included.first().map_or(session.messages.len(), |(i, _)| *i);
    let mut merged: Vec<super::provider::WireMessage> = vec![];
    for (_, message) in included {
        if let Some(last) = merged.last_mut() {
            if last.role == message.role {
                last.text.push_str("\n\n");
                last.text.push_str(&message.text);
                continue;
            }
        }
        merged.push(message);
    }
    Recent {
        messages: merged,
        start,
        chars: length,
    }
}
/// Older complete turns not yet folded into the rolling summary.
pub fn unsummarized(session: &Session, start: usize) -> Vec<&ChatMessage> {
    let older = &session.messages[..start.min(session.messages.len())];
    let covered = session
        .summary
        .as_ref()
        .and_then(|s| older.iter().position(|m| m.id == s.through_message_id))
        .map_or(0, |i| i + 1);
    older[covered..]
        .iter()
        .filter(|m| m.status == MessageStatus::Complete && !m.content.is_empty())
        .collect()
}
/// Text sent to the Cheap summarizer for the older turns, oldest first.
pub fn summary_transcript(messages: &[&ChatMessage], max_chars: usize) -> String {
    let mut parts: Vec<String> = messages
        .iter()
        .map(|m| {
            let who = match m.role {
                MessageRole::User => "Learner",
                MessageRole::Assistant => "Tutor",
            };
            let text = match m.role {
                MessageRole::User => learner_text(m),
                MessageRole::Assistant => m.content.clone(),
            };
            format!("{who}: {}", text.chars().take(3000).collect::<String>())
        })
        .collect();
    // Keep the newest turns when the batch is too long.
    while parts.iter().map(String::len).sum::<usize>() > max_chars && parts.len() > 1 {
        parts.remove(0);
    }
    parts.join("\n\n")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn persists_pending_reply_recovers_checkpoint_and_rejects_stale_retry() {
        let root = tempfile::tempdir().unwrap();
        let support = tempfile::tempdir().unwrap();
        let class = Uuid::new_v4();
        let request = SendInput {
            class_id: class,
            session_id: None,
            expected_revision: None,
            request_id: Uuid::new_v4(),
            prompt: "Explain momentum".into(),
            think_out_loud: None,
            mode: RoutingMode::Auto,
            retry_message_id: None,
            chapter_id: None,
            phase: None,
            memory_scope: None,
            confidence: None,
            attachment_ids: vec![],
            proposition_id: None,
        };
        let mut s = prepare(root.path(), Uuid::new_v4(), &request).unwrap();
        s.messages.last_mut().unwrap().content = "A recovered partial answer".into();
        checkpoint(support.path(), &s).unwrap();
        let mut loaded = load(root.path(), s.id, class).unwrap();
        assert!(loaded.messages.last().unwrap().content.is_empty());
        recover(root.path(), support.path(), &mut loaded).unwrap();
        assert_eq!(
            loaded.messages.last().unwrap().content,
            "A recovered partial answer"
        );
        assert_eq!(
            loaded.messages.last().unwrap().status,
            MessageStatus::Interrupted
        );
        assert!(load(root.path(), s.id, Uuid::new_v4()).is_err());
        let retry = SendInput {
            class_id: class,
            session_id: Some(s.id),
            expected_revision: Some(s.revision_id),
            request_id: Uuid::new_v4(),
            prompt: String::new(),
            think_out_loud: None,
            mode: RoutingMode::Auto,
            retry_message_id: Some(s.messages.last().unwrap().id),
            chapter_id: None,
            phase: None,
            memory_scope: None,
            confidence: None,
            attachment_ids: vec![],
            proposition_id: None,
        };
        assert_eq!(
            prepare(root.path(), Uuid::new_v4(), &retry)
                .unwrap_err()
                .code,
            "revision_conflict"
        );
    }
}
