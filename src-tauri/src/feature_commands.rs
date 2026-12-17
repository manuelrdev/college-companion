use crate::{ai, library, storage, study, AiState, AppError};
use crate::{error::Result, themes, with_service, AppState};
use tauri::State;
use tauri::{Emitter, Manager};
use uuid::Uuid;

#[tauri::command]
pub async fn theme_status(state: State<'_, AppState>) -> Result<themes::Appearance> {
    with_service(&state, |s| themes::status(&s.local_context()?)).await
}
#[tauri::command]
pub async fn theme_preview(theme: themes::Theme) -> Result<serde_json::Value> {
    Ok(
        serde_json::json!({"dark":themes::tokens(&theme,"dark")?,"light":themes::tokens(&theme,"light")?}),
    )
}
#[tauri::command]
pub async fn theme_apply(
    id: String,
    mode: String,
    state: State<'_, AppState>,
) -> Result<themes::Appearance> {
    with_service(&state, move |s| {
        themes::apply(&s.local_context()?, &id, &mode)
    })
    .await
}
#[tauri::command]
pub async fn theme_save_custom(
    theme: themes::Theme,
    state: State<'_, AppState>,
) -> Result<themes::Appearance> {
    with_service(&state, move |s| {
        themes::save_custom(&s.local_context()?, theme)
    })
    .await
}
#[tauri::command]
pub async fn theme_delete_custom(
    id: String,
    state: State<'_, AppState>,
) -> Result<themes::Appearance> {
    with_service(&state, move |s| {
        themes::delete_custom(&s.local_context()?, &id)
    })
    .await
}
#[tauri::command]
pub async fn school_palette_extract(url: String) -> Result<themes::Theme> {
    themes::extract::extract(url).await
}
#[tauri::command]
pub async fn theme_apply_school(
    theme: themes::Theme,
    state: State<'_, AppState>,
) -> Result<themes::Appearance> {
    with_service(&state, move |s| {
        themes::extract::apply(&s.local_context()?, theme)
    })
    .await
}

pub async fn grounding(
    state: &AppState,
    ai_state: &ai::SharedAi,
    input: &ai::SendInput,
    required: bool,
) -> Result<(ai::NativeContext, Vec<study::records::Citation>)> {
    let input = input.clone();
    // Optional conceptual expansion; empty (literal search) when offline or slow.
    let expanded = if input.memory_scope.is_some()
        && input.proposition_id.is_none()
        && input.retry_message_id.is_none()
    {
        ai::assist::expand_query(ai_state, Some(input.class_id), &input.prompt).await
    } else {
        vec![]
    };
    with_service(state, move |vault| {
        ground_local(vault, &input, required, &expanded)
    })
    .await
}
pub(crate) fn ground_local(
    vault: &mut crate::vault::VaultService,
    input: &ai::SendInput,
    required: bool,
    expanded: &[String],
) -> Result<(ai::NativeContext, Vec<study::records::Citation>)> {
    let class = input.class_id;
    if let Some(id) = input.proposition_id {
        // "Fix in chat": ground the turn in the saved idea's own sources.
        let context = vault.chat_context(class)?;
        let idea: study::records::Proposition = storage::read_json(&storage::safe_join(
            &context.0,
            &format!("memory/propositions/{id}.json"),
        )?)?;
        let mut citations = idea.citations;
        citations.truncate(8);
        for (i, citation) in citations.iter_mut().enumerate() {
            citation.validate()?;
            citation.label = format!("S{}", i + 1);
            citation.excerpt = citation.excerpt.chars().take(2400).collect();
        }
        return Ok((context, citations));
    }
    let mut chapter = input.chapter_id;
    let scope = input.memory_scope;
    let mut query = input.prompt.clone();
    let context = vault.chat_context(class)?;
    if let Some(id) = input.session_id {
        if chapter.is_none() || query.is_empty() {
            let saved: ai::Session = storage::read_json_versions(
                &storage::safe_join(&context.0, &format!("sessions/{id}.json"))?,
                &[1, 2],
            )?;
            if saved.class_id != class {
                return Err(AppError::new(
                    "invalid_session",
                    "This session belongs to another class.",
                ));
            }
            if chapter.is_none() {
                chapter = saved.chapter_id;
            }
            if query.is_empty() {
                query = saved
                    .messages
                    .iter()
                    .rev()
                    .find(|m| matches!(m.role, ai::MessageRole::User))
                    .map(|m| m.content.clone())
                    .unwrap_or_default();
            }
        }
    }
    if query.len() > 1000 {
        let mut boundary = 1000;
        while !query.is_char_boundary(boundary) {
            boundary -= 1;
        }
        query.truncate(boundary);
    }
    let mut citations = if let Some(scope) = scope {
        let local = vault.local_context()?;
        let classes = vault.scoped_classes(scope, Some(class))?;
        study::memory::search(
            &local,
            &classes,
            &query,
            if !required && scope == crate::index::SearchScope::Class {
                chapter
            } else {
                None
            },
            expanded,
        )?
    } else if let Some(id) = chapter {
        study::memory::chapter_context(&context.0, class, id)?
    } else {
        vec![]
    };
    if !required && citations.is_empty() {
        if let Some(id) = chapter {
            citations = study::memory::chapter_context(&context.0, class, id)?;
        }
    }
    citations.truncate(8);
    for (i, citation) in citations.iter_mut().enumerate() {
        citation.label = format!("S{}", i + 1);
        citation.excerpt = citation.excerpt.chars().take(2400).collect();
    }
    if required && citations.is_empty() {
        return Err(AppError::new("no_sources","No local sources matched this question. Try a more specific term, attach material, or broaden the scope."));
    }
    Ok((context, citations))
}
fn changed(app: &tauri::AppHandle, class: Uuid) {
    let _ = app.emit("study://changed", class);
}
#[tauri::command]
pub async fn study_status(
    class_id: Uuid,
    state: State<'_, AppState>,
) -> Result<study::records::StudyStatus> {
    with_service(&state, move |s| study::status(&s.class_path(class_id)?)).await
}
#[tauri::command]
pub async fn chapter_upsert(
    class_id: Uuid,
    input: study::records::ChapterInput,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<study::records::StudyStatus> {
    let result = with_service(&state, move |s| {
        study::save_chapter(&s.local_context()?, &s.class_path(class_id)?, input)
    })
    .await?;
    changed(&app, class_id);
    Ok(result)
}
#[tauri::command]
pub async fn material_import(
    class_id: Uuid,
    chapter_id: Option<Uuid>,
    language: String,
    transcribe: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<study::records::StudyStatus>> {
    use tauri_plugin_dialog::DialogExt;
    let picker = app.clone();
    let selected = tauri::async_runtime::spawn_blocking(move || {
        picker
            .dialog()
            .file()
            .set_title("Attach chapter materials")
            .add_filter(
                "Study materials",
                &[
                    "pdf", "pptx", "md", "txt", "csv", "srt", "vtt", "png", "jpg", "jpeg", "heic",
                    "tiff", "webp", "m4a", "mp3", "wav", "aiff", "caf", "aac", "flac", "mp4",
                    "mov", "m4v", "webm",
                ],
            )
            .blocking_pick_files()
    })
    .await
    .map_err(|_| AppError::new("picker_unavailable", "The material picker could not open."))?;
    let Some(files) = selected else {
        return Ok(None);
    };
    let files = files
        .into_iter()
        .map(|p| {
            p.into_path().map_err(|_| {
                AppError::new(
                    "invalid_source",
                    "Choose a local or downloaded material file.",
                )
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let worker = app.clone();
    let result = with_service(&state, move |s| {
        let root = s.class_path(class_id)?;
        let context = s.local_context()?;
        for job in study::jobs::import(
            &context, &root, class_id, chapter_id, files, language, transcribe,
        )? {
            study::jobs::enqueue(worker.clone(), job);
        }
        study::status(&root)
    })
    .await?;
    changed(&app, class_id);
    Ok(Some(result))
}
#[tauri::command]
pub async fn material_add_text(
    class_id: Uuid,
    chapter_id: Option<Uuid>,
    title: String,
    text: String,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<study::records::StudyStatus> {
    let worker = app.clone();
    let result = with_service(&state, move |s| {
        crate::records::validate_text(&title, "Note title", 200)?;
        if text.trim().is_empty() || text.len() > 1_000_000 {
            return Err(AppError::new(
                "validation",
                "Enter a note or transcript under 1 MB.",
            ));
        }
        let context = s.local_context()?;
        let root = s.class_path(class_id)?;
        let scratch = context.support.join("ingestion-scratch");
        std::fs::create_dir_all(&scratch)?;
        let mut file = tempfile::Builder::new()
            .prefix("note-")
            .suffix(".md")
            .tempfile_in(scratch)?;
        use std::io::Write;
        file.write_all(text.as_bytes())?;
        file.as_file().sync_all()?;
        for job in study::jobs::import(
            &context,
            &root,
            class_id,
            chapter_id,
            vec![file.path().to_path_buf()],
            "en-US".into(),
            false,
        )? {
            // The learner's display title is independent of the temporary import filename.
            let source = job.source_id();
            let mut record = study::material(&root, source)?;
            let expected = record.next(context.device);
            record.title = title.clone();
            storage::write_revision(
                &root,
                &format!("materials/records/{source}.json"),
                &record,
                Some(expected),
            )?;
            study::jobs::enqueue(worker.clone(), job);
        }
        study::status(&root)
    })
    .await?;
    changed(&app, class_id);
    Ok(result)
}
#[tauri::command]
pub async fn material_set_transcript(
    class_id: Uuid,
    source_id: Uuid,
    text: String,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<study::records::StudyStatus> {
    let jobs = app.state::<study::jobs::Runtime>().inner().clone();
    let result = with_service(&state, move |s| {
        jobs.require_idle(&[class_id])?;
        if text.trim().is_empty() || text.len() > 1_000_000 {
            return Err(AppError::new(
                "validation",
                "Enter a transcript under 1 MB.",
            ));
        }
        let context = s.local_context()?;
        let root = s.class_path(class_id)?;
        library::ensure_writable_class(&root)?;
        let mut source = study::material(&root, source_id)?;
        let expected = source.next(context.device);
        let chunks = study::records::Chunks {
            schema_version: 1,
            source_id,
            source_hash: source.sha256.clone(),
            chunks: study::plain_chunks(source_id, &source.sha256, &text, None, None, None, 0),
        };
        std::fs::create_dir_all(storage::safe_join(&root, "materials/chunks")?)?;
        let path = storage::safe_join(&root, &format!("materials/chunks/{source_id}.json"))?;
        library::write::coordinated(&root, context.device, || {
            if path.try_exists()? {
                let folder = storage::safe_join(&root, &format!(".history/{source_id}"))?;
                std::fs::create_dir_all(&folder)?;
                std::fs::copy(
                    &path,
                    folder.join(format!("chunks-{}.json", Uuid::new_v4())),
                )?;
            }
            storage::atomic_json(&path, &chunks, true)
        })?;
        source.status = "ready".into();
        source.error = None;
        source.chunk_count = chunks.chunks.len();
        source.warnings =
            vec!["Transcript supplied by the learner. No timestamps were supplied.".into()];
        storage::write_revision(
            &root,
            &format!("materials/records/{source_id}.json"),
            &source,
            Some(expected),
        )?;
        study::status(&root)
    })
    .await?;
    changed(&app, class_id);
    Ok(result)
}
#[tauri::command]
pub async fn ingestion_status(
    class_id: Option<Uuid>,
    runtime: State<'_, study::jobs::Runtime>,
) -> Result<Vec<study::jobs::JobInfo>> {
    runtime.status(class_id)
}
#[tauri::command]
pub async fn ingestion_cancel(id: Uuid, runtime: State<'_, study::jobs::Runtime>) -> Result<()> {
    runtime.cancel(id)
}
#[tauri::command]
pub async fn ingestion_retry(
    class_id: Uuid,
    source_id: Uuid,
    language: String,
    transcribe: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<()> {
    with_service(&state, move |s| {
        let job = study::jobs::retry(
            &s.local_context()?,
            &s.class_path(class_id)?,
            class_id,
            source_id,
            language,
            transcribe,
        )?;
        study::jobs::enqueue(app, job);
        Ok(())
    })
    .await
}
#[tauri::command]
pub async fn syllabus_preview(
    class_id: Uuid,
    source_id: Uuid,
    state: State<'_, AppState>,
) -> Result<Vec<String>> {
    with_service(&state, move |s| {
        study::syllabus_proposals(&s.class_path(class_id)?, source_id)
    })
    .await
}
#[tauri::command]
pub async fn syllabus_apply(
    class_id: Uuid,
    titles: Vec<String>,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<study::records::StudyStatus> {
    let result = with_service(&state, move |s| {
        if titles.is_empty() || titles.len() > 100 {
            return Err(AppError::new(
                "validation",
                "Review 1–100 chapter titles before creating them.",
            ));
        }
        let context = s.local_context()?;
        let root = s.class_path(class_id)?;
        let start = study::status(&root)?.chapters.len() as u32;
        for (i, title) in titles.into_iter().enumerate() {
            study::save_chapter(
                &context,
                &root,
                study::records::ChapterInput {
                    id: None,
                    expected_revision: None,
                    title,
                    order: start + i as u32,
                    goal: String::new(),
                },
            )?;
        }
        study::status(&root)
    })
    .await?;
    changed(&app, class_id);
    Ok(result)
}
#[tauri::command]
pub async fn memory_search(
    query: String,
    scope: crate::index::SearchScope,
    class_id: Option<Uuid>,
    state: State<'_, AppState>,
    ai_state: State<'_, AiState>,
) -> Result<Vec<study::records::Citation>> {
    let expanded = ai::assist::expand_query(&ai_state.0, class_id, &query).await;
    with_service(&state, move |s| {
        let context = s.local_context()?;
        let classes = s.scoped_classes(scope, class_id)?;
        study::memory::search(&context, &classes, &query, None, &expanded)
    })
    .await
}
#[tauri::command]
pub async fn memory_ask(
    mut input: ai::SendInput,
    on_event: tauri::ipc::Channel<ai::ChatEvent>,
    state: State<'_, AppState>,
    ai_state: State<'_, AiState>,
) -> Result<ai::Session> {
    if input.memory_scope.is_none() {
        input.memory_scope = Some(crate::index::SearchScope::Semester);
    }
    let (context, citations) = grounding(&state, &ai_state.0, &input, true).await?;
    ai::send_grounded(ai_state.0.clone(), context, input, on_event, citations).await
}
#[tauri::command]
pub async fn proposition_save(
    class_id: Uuid,
    input: study::records::IdeaInput,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<study::records::StudyStatus> {
    let value = with_service(&state, move |s| {
        study::memory::save_idea(&s.local_context()?, &s.class_path(class_id)?, input)
    })
    .await?;
    changed(&app, class_id);
    Ok(value)
}
/// Saves one idea's prerequisite edges after an acyclicity check.
#[tauri::command]
pub async fn proposition_links_save(
    class_id: Uuid,
    input: study::records::IdeaLinksInput,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<study::records::StudyStatus> {
    let value = with_service(&state, move |s| {
        study::memory::save_links(&s.local_context()?, &s.class_path(class_id)?, input)
    })
    .await?;
    changed(&app, class_id);
    Ok(value)
}
/// Persists one FSRS review card computed by the frontend. Returns all cards.
#[tauri::command]
pub async fn review_save(
    class_id: Uuid,
    card: study::review::ReviewCard,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<study::review::ReviewCard>> {
    let value = with_service(&state, move |s| {
        study::review::save(&s.local_context()?, &s.class_path(class_id)?, card)
    })
    .await?;
    changed(&app, class_id);
    Ok(value)
}
#[tauri::command]
pub async fn reasoning_chain_save(
    class_id: Uuid,
    input: study::records::ChainInput,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<study::records::StudyStatus> {
    let value = with_service(&state, move |s| {
        study::memory::save_chain(&s.local_context()?, &s.class_path(class_id)?, input)
    })
    .await?;
    changed(&app, class_id);
    Ok(value)
}
#[tauri::command]
pub async fn graph_layout_save(
    class_id: Uuid,
    positions: std::collections::BTreeMap<Uuid, [f64; 2]>,
    state: State<'_, AppState>,
) -> Result<()> {
    with_service(&state,move|s|{if positions.len()>2000||positions.values().flatten().any(|v|!v.is_finite()||v.abs()>100000.){return Err(AppError::new("invalid_layout","The graph layout is outside its limits."));}let root=s.class_path(class_id)?;library::ensure_writable_class(&root)?;let context=s.local_context()?;library::write::coordinated(&root,context.device,||storage::atomic_json(&storage::safe_join(&root,"memory/graph-layout.json")?,&serde_json::json!({"schemaVersion":1,"positions":positions,"clusters":[],"preferences":{}}),true))}).await
}
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceView {
    title: String,
    kind: String,
    text: String,
    asset_path: Option<String>,
    preview_png: Option<String>,
    page_count: Option<u32>,
    stale: bool,
    page: Option<u32>,
    start_seconds: Option<f64>,
}
#[tauri::command]
pub async fn source_open(
    citation: study::records::Citation,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<SourceView> {
    citation.validate()?;
    let cite = citation.clone();
    let (path, kind, title) = with_service(&state, move |s| {
        let root = s.class_path(cite.class_id)?;
        if let Some(id) = cite.source_id {
            let record = study::material(&root, id)?;
            if record.original_path != cite.relative_path {
                return Err(AppError::new(
                    "invalid_citation",
                    "The source does not match this citation.",
                ));
            }
            Ok((
                storage::safe_join(&root, &record.original_path)?,
                record.kind,
                record.title,
            ))
        } else {
            let path = storage::safe_join(&root, &cite.relative_path)?;
            Ok((path, "text".into(), cite.title))
        }
    })
    .await?;
    let cite = citation.clone();
    let path_for_preview = path.clone();
    let preview_kind = kind.clone();
    let (hash, text, png, page_count) =
        tauri::async_runtime::spawn_blocking(move || -> Result<_> {
            let hash = library::write::hash(&path_for_preview)?.0;
            let (text, png, page_count) = if preview_kind == "pdf" {
                let image = study::media::extract(
                    &path_for_preview,
                    "preview",
                    "en-US",
                    cite.page.unwrap_or(1).saturating_sub(1) as i32,
                    false,
                    &std::sync::atomic::AtomicBool::new(false),
                )?;
                (cite.excerpt, image.preview_png, image.page_count)
            } else if ["audio", "video", "image", "slides"].contains(&preview_kind.as_str()) {
                (cite.excerpt, None, None)
            } else {
                use std::io::Read;
                let mut text = String::new();
                std::fs::File::open(&path_for_preview)?
                    .take(2_000_000)
                    .read_to_string(&mut text)?;
                if path_for_preview.extension().is_some_and(|s| s == "json") {
                    if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
                        text = value
                            .get("body")
                            .or_else(|| value.get("explanation"))
                            .and_then(|v| v.as_str())
                            .map(str::to_string)
                            .or_else(|| {
                                value.get("messages").and_then(|v| v.as_array()).map(|m| {
                                    m.iter()
                                        .filter_map(|v| v.get("content").and_then(|s| s.as_str()))
                                        .collect::<Vec<_>>()
                                        .join("\n\n")
                                })
                            })
                            .unwrap_or_else(|| {
                                serde_json::to_string_pretty(&value).unwrap_or_default()
                            });
                    }
                }
                (text.chars().take(150000).collect(), None, None)
            };
            Ok((hash, text, png, page_count))
        })
        .await
        .map_err(|_| AppError::new("source_unavailable", "The local source could not open."))??;
    let asset = if ["audio", "video", "image"].contains(&kind.as_str()) {
        app.asset_protocol_scope().allow_file(&path).map_err(|_| {
            AppError::new(
                "source_unavailable",
                "The selected source could not be opened locally.",
            )
        })?;
        Some(path.display().to_string())
    } else {
        None
    };
    Ok(SourceView {
        title,
        kind,
        text,
        asset_path: asset,
        preview_png: png,
        page_count,
        stale: hash != citation.source_hash,
        page: citation.page,
        start_seconds: citation.start_seconds,
    })
}
#[tauri::command]
pub async fn session_set_study(
    class_id: Uuid,
    session_id: Uuid,
    expected_revision: Uuid,
    chapter_id: Option<Uuid>,
    phase: study::records::Phase,
    state: State<'_, AppState>,
    ai_state: State<'_, AiState>,
) -> Result<ai::Session> {
    crate::vault_maintenance(&state, &ai_state, move |s| {
        let root = s.class_path(class_id)?;
        if let Some(id) = chapter_id {
            study::chapter(&root, id)?;
        }
        ai::save_study_metadata(
            &root,
            class_id,
            session_id,
            expected_revision,
            chapter_id,
            phase,
        )
    })
    .await
}
/// Marks one learning-trajectory milestone covered or upcoming.
#[tauri::command]
pub async fn session_milestone_set(
    class_id: Uuid,
    session_id: Uuid,
    expected_revision: Uuid,
    milestone_id: Uuid,
    covered: bool,
    state: State<'_, AppState>,
    ai_state: State<'_, AiState>,
) -> Result<ai::Session> {
    crate::vault_maintenance(&state, &ai_state, move |s| {
        let root = s.class_path(class_id)?;
        ai::set_milestone(
            &root,
            class_id,
            session_id,
            expected_revision,
            milestone_id,
            covered,
        )
    })
    .await
}
#[tauri::command]
pub async fn session_start_from_chapter(
    class_id: Uuid,
    chapter_id: Uuid,
    state: State<'_, AppState>,
) -> Result<ai::Session> {
    with_service(&state, move |s| {
        let context = s.local_context()?;
        let root = s.class_path(class_id)?;
        library::ensure_writable_class(&root)?;
        let chapter = study::chapter(&root, chapter_id)?;
        ai::start_chapter(&root, class_id, context.device, chapter_id, chapter.title)
    })
    .await
}
