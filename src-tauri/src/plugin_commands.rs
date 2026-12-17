//! Native commands for Core plugins. Settings and permissions are read here in
//! Rust, never trusted from the webview.
use crate::{
    ai::assist,
    error::Result,
    library::records::PluginSettings,
    plugins::{self, PluginStatus, RunResult, SessionNotes},
    study, with_service, AiState, AppError, AppState,
};
use std::time::Duration;
use tauri::State;
use uuid::Uuid;

fn status(s: &mut crate::vault::VaultService) -> Result<PluginStatus> {
    Ok(PluginStatus {
        plugins: s.local_context()?.settings()?.plugins,
        local_code_runs: s.local_code_runs(),
        tools: plugins::tools(),
    })
}
#[tauri::command]
pub async fn plugins_status(state: State<'_, AppState>) -> Result<PluginStatus> {
    with_service(&state, status).await
}
#[tauri::command]
pub async fn plugins_save(
    plugins: PluginSettings,
    state: State<'_, AppState>,
) -> Result<PluginStatus> {
    with_service(&state, move |s| {
        let context = s.local_context()?;
        let mut settings = context.settings()?;
        settings.plugins = plugins;
        context.save_settings(&settings)?;
        status(s)
    })
    .await
}
/// Device-only permission for running code snippets on this computer.
#[tauri::command]
pub async fn code_runs_set(enabled: bool, state: State<'_, AppState>) -> Result<PluginStatus> {
    with_service(&state, move |s| {
        s.set_local_code_runs(enabled)?;
        status(s)
    })
    .await
}
/// Runs one snippet the learner confirmed in the app. Refused unless the
/// Coding questions plugin is on and this computer allows local runs.
#[tauri::command]
pub async fn code_run(
    language: String,
    source: String,
    state: State<'_, AppState>,
) -> Result<RunResult> {
    let allowed = with_service(&state, |s| {
        Ok(s.local_context()?.settings()?.plugins.coding_questions && s.local_code_runs())
    })
    .await?;
    if !allowed {
        return Err(AppError::new(
            "code_runs_disabled",
            "Running code is off. Turn on Coding questions and allow local runs on this computer in Settings → Core plugins.",
        ));
    }
    let language = plugins::Language::parse(&language).ok_or_else(|| {
        AppError::new(
            "unsupported_language",
            "Only JavaScript, Python, and Rust snippets can run locally.",
        )
    })?;
    plugins::run(language, &source).await
}
#[tauri::command]
pub async fn session_notes_load(
    class_id: Uuid,
    session_id: Uuid,
    state: State<'_, AppState>,
) -> Result<Option<SessionNotes>> {
    with_service(&state, move |s| {
        plugins::load_notes(&s.class_path(class_id)?, session_id)
    })
    .await
}
#[tauri::command]
pub async fn session_notes_save(
    class_id: Uuid,
    session_id: Uuid,
    expected_revision: Option<Uuid>,
    markdown: String,
    state: State<'_, AppState>,
) -> Result<SessionNotes> {
    with_service(&state, move |s| {
        let device = s.local_context()?.device;
        plugins::save_notes(
            &s.class_path(class_id)?,
            device,
            session_id,
            expected_revision,
            markdown,
        )
    })
    .await
}
/// Proposes fact-recall flashcards from saved ideas, on the Cheap tier.
#[tauri::command]
pub async fn flashcards_generate(
    class_id: Uuid,
    state: State<'_, AppState>,
    ai_state: State<'_, AiState>,
) -> Result<Vec<assist::FlashcardProposal>> {
    let (input, ideas) = with_service(&state, move |s| {
        if !s.local_context()?.settings()?.plugins.flashcards {
            return Err(AppError::new(
                "plugin_disabled",
                "Turn on the Flashcards plugin in Settings → Core plugins.",
            ));
        }
        let root = s.class_path(class_id)?;
        let status = study::status(&root)?;
        let title = s.chat_context(class_id)?.2.title;
        let input = assist::flashcard_input(&title, &status.propositions, &status.chains)?;
        Ok((input, status.propositions))
    })
    .await?;
    let value = assist::structured(
        &ai_state.0,
        class_id,
        None,
        assist::Task::FlashcardGenerate,
        input,
        Duration::from_secs(40),
    )
    .await?;
    Ok(assist::flashcard_result(value, &ideas))
}
