//! Native commands for AI study help and chat images. Rust owns every file
//! read, the Cheap-tier call, ledger accounting, and validation; the webview
//! only receives validated proposals and saves them through existing commands.
use crate::{
    ai::{self, assist},
    error::Result,
    storage, study, with_service, AiState, AppError, AppState,
};
use std::time::Duration;
use tauri::State;
use uuid::Uuid;

fn proposition(root: &std::path::Path, id: Uuid) -> Result<study::records::Proposition> {
    let value: study::records::Proposition = storage::read_json(&storage::safe_join(
        root,
        &format!("memory/propositions/{id}.json"),
    )?)?;
    if value.id != id {
        return Err(AppError::new(
            "invalid_record",
            "This idea's file does not match its name.",
        ));
    }
    Ok(value)
}

/// Grades a free-recall attempt. The suggestion is advisory: the learner still
/// chooses the FSRS rating.
#[tauri::command]
pub async fn review_check(
    class_id: Uuid,
    proposition_id: Uuid,
    attempt: String,
    confidence: Option<study::review::Confidence>,
    state: State<'_, AppState>,
    ai_state: State<'_, AiState>,
) -> Result<assist::RecallCheck> {
    let input = with_service(&state, move |s| {
        let idea = proposition(&s.class_path(class_id)?, proposition_id)?;
        assist::recall_input(&idea, &attempt, confidence)
    })
    .await?;
    let value = assist::structured(
        &ai_state.0,
        class_id,
        None,
        assist::Task::RecallCheck,
        input,
        Duration::from_secs(25),
    )
    .await?;
    assist::recall_result(value)
}

/// Proposes 2–4 atomic concepts (and optional chains) from a finished tutor
/// answer. Fails open: any AI problem yields an empty proposal, never an error.
#[tauri::command]
pub async fn concepts_extract(
    class_id: Uuid,
    session_id: Uuid,
    message_id: Uuid,
    state: State<'_, AppState>,
    ai_state: State<'_, AiState>,
) -> Result<assist::Extraction> {
    let prepared = with_service(&state, move |s| {
        let root = s.class_path(class_id)?;
        let session: ai::Session = storage::read_json_versions(
            &storage::safe_join(&root, &format!("sessions/{session_id}.json"))?,
            &[1, 2],
        )?;
        if session.class_id != class_id {
            return Err(AppError::new(
                "invalid_session",
                "This session belongs to another class.",
            ));
        }
        let index = session
            .messages
            .iter()
            .position(|m| m.id == message_id)
            .ok_or_else(|| AppError::new("invalid_session", "This reply no longer exists."))?;
        let answer = &session.messages[index];
        if !matches!(answer.role, ai::MessageRole::Assistant)
            || answer.status != ai::MessageStatus::Complete
            || answer.content.trim().is_empty()
        {
            return Ok(None);
        }
        let question = session.messages[..index]
            .iter()
            .rev()
            .find(|m| matches!(m.role, ai::MessageRole::User))
            .map(|m| m.content.clone())
            .unwrap_or_default();
        let citations = session
            .citation_map
            .get(&message_id)
            .cloned()
            .unwrap_or_default();
        let existing = study::status(&root)?.propositions;
        Ok(Some((
            question,
            answer.content.clone(),
            citations,
            existing,
        )))
    })
    .await?;
    let Some((question, answer, citations, existing)) = prepared else {
        return Ok(Default::default());
    };
    let input = assist::extraction_input(&question, &answer, &citations, &existing);
    match assist::structured(
        &ai_state.0,
        class_id,
        Some(session_id),
        assist::Task::ConceptExtract,
        input,
        Duration::from_secs(30),
    )
    .await
    {
        Ok(value) => Ok(assist::extraction_result(value, &citations, &existing)),
        Err(_) => Ok(Default::default()),
    }
}

/// Proposes reasoning chains between the class's saved ideas for the learner
/// to confirm one by one.
#[tauri::command]
pub async fn chains_suggest(
    class_id: Uuid,
    state: State<'_, AppState>,
    ai_state: State<'_, AiState>,
) -> Result<Vec<assist::ChainProposal>> {
    let (input, ideas, existing) = with_service(&state, move |s| {
        let root = s.class_path(class_id)?;
        let status = study::status(&root)?;
        let existing: Vec<Vec<Uuid>> = status.chains.iter().map(|c| c.steps.clone()).collect();
        let title = s.chat_context(class_id)?.2.title;
        let input = assist::chain_input(&title, &status.propositions, &existing)?;
        Ok((input, status.propositions, existing))
    })
    .await?;
    let value = assist::structured(
        &ai_state.0,
        class_id,
        None,
        assist::Task::ChainSuggest,
        input,
        Duration::from_secs(30),
    )
    .await?;
    Ok(assist::chain_result(value, &ideas, &existing))
}

/// Stores an image pasted, dropped, or picked into the chat composer.
#[tauri::command]
pub async fn chat_image_add(
    class_id: Uuid,
    data: String,
    state: State<'_, AppState>,
) -> Result<ai::ImageAttachment> {
    with_service(&state, move |s| {
        let bytes = ai::attachments::decode(&data)?;
        let context = s.chat_context(class_id)?;
        ai::attachments::save(&context.0, context.3, &bytes)
    })
    .await
}
/// Returns an attachment as a data URL for display in the conversation.
#[tauri::command]
pub async fn chat_image_read(
    class_id: Uuid,
    id: Uuid,
    state: State<'_, AppState>,
) -> Result<String> {
    with_service(&state, move |s| {
        let root = s.class_path(class_id)?;
        let attachment = ai::attachments::find(&root, id)?;
        ai::attachments::data_url(&root, &attachment)
    })
    .await
}
