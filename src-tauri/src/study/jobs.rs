use super::{material, media, plain_chunks, records::*};
use crate::{
    error::{AppError, Result},
    library,
    storage::{atomic_json, read_json, safe_join, write_revision},
    workspace::Context,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};
use tauri::{Emitter, Manager};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct JobInfo {
    pub id: Uuid,
    pub class_id: Uuid,
    pub source_id: Uuid,
    pub title: String,
    pub status: String,
    pub error: Option<String>,
    pub updated_at: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DiskJob {
    schema_version: u32,
    info: JobInfo,
    language: String,
    transcribe: bool,
}
type Jobs = BTreeMap<Uuid, (DiskJob, Arc<AtomicBool>)>;
#[derive(Clone)]
pub struct Runtime {
    jobs: Arc<Mutex<Jobs>>,
    gate: Arc<tokio::sync::Semaphore>,
}
impl Default for Runtime {
    fn default() -> Self {
        Self::new()
    }
}
impl Runtime {
    pub fn new() -> Self {
        Self {
            jobs: Default::default(),
            gate: Arc::new(tokio::sync::Semaphore::new(1)),
        }
    }
    pub fn status(&self, class: Option<Uuid>) -> Result<Vec<JobInfo>> {
        let mut jobs = self
            .jobs
            .lock()
            .map_err(|_| unavailable())?
            .values()
            .filter(|(j, _)| class.is_none_or(|id| j.info.class_id == id))
            .map(|(j, _)| j.info.clone())
            .collect::<Vec<_>>();
        jobs.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        jobs.truncate(200);
        Ok(jobs)
    }
    pub fn require_idle(&self, classes: &[Uuid]) -> Result<()> {
        if self
            .jobs
            .lock()
            .map_err(|_| unavailable())?
            .values()
            .any(|(j, _)| {
                classes.contains(&j.info.class_id)
                    && ["queued", "running", "canceling"].contains(&j.info.status.as_str())
            })
        {
            return Err(AppError::new(
                "materials_busy",
                "Finish or cancel material processing before migrating or archiving these classes.",
            ));
        }
        Ok(())
    }
    pub fn cancel(&self, id: Uuid) -> Result<()> {
        let mut jobs = self.jobs.lock().map_err(|_| unavailable())?;
        let (job, cancel) = jobs
            .get_mut(&id)
            .ok_or_else(|| AppError::new("unknown_job", "This import job is unavailable."))?;
        if ["queued", "running"].contains(&job.info.status.as_str()) {
            cancel.store(true, Ordering::Relaxed);
            job.info.status = "canceling".into();
        }
        Ok(())
    }
}
fn unavailable() -> AppError {
    AppError::new(
        "ingestion_unavailable",
        "Reopen the app to resume material processing. Original files are preserved.",
    )
}
fn job_path(context: &Context, id: Uuid) -> Result<PathBuf> {
    let folder = context.support.join("ingestion-jobs");
    fs::create_dir_all(&folder)?;
    Ok(folder.join(format!("{id}.json")))
}

pub fn import(
    context: &Context,
    root: &Path,
    class: Uuid,
    chapter: Option<Uuid>,
    files: Vec<PathBuf>,
    language: String,
    transcribe: bool,
) -> Result<Vec<DiskJobHandle>> {
    library::ensure_writable_class(root)?;
    if let Some(id) = chapter {
        super::chapter(root, id)?;
    }
    if files.len() > 30 {
        return Err(AppError::new(
            "material_limit",
            "Import up to 30 files at a time.",
        ));
    }
    if language.len() > 40
        || !language
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(AppError::new(
            "invalid_language",
            "Choose a transcription language.",
        ));
    }
    let mut jobs = vec![];
    for source in files {
        let meta = fs::symlink_metadata(&source)?;
        if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > 8 * 1024 * 1024 * 1024 {
            return Err(AppError::new(
                "material_limit",
                "Choose an original file smaller than 8 GB.",
            ));
        }
        crate::storage::require_space(root, meta.len().saturating_mul(2))?;
        let kind = super::kind(&source)?;
        let filename = source
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| AppError::new("unsafe_path", "The filename must be valid Unicode."))?
            .to_string();
        crate::sync::engine::portable_key(&filename)?;
        let id = Uuid::new_v4();
        let original_path = format!("materials/originals/{id}/{filename}");
        let destination = safe_join(root, &original_path)?;
        fs::create_dir_all(destination.parent().unwrap())?;
        let mut staged = tempfile::NamedTempFile::new_in(destination.parent().unwrap())?;
        let mut reader = fs::File::open(&source)?.take(8 * 1024 * 1024 * 1024 + 1);
        let bytes = std::io::copy(&mut reader, &mut staged)?;
        if bytes > 8 * 1024 * 1024 * 1024 {
            return Err(AppError::new(
                "material_limit",
                "This file grew beyond the import limit.",
            ));
        }
        staged.as_file().sync_all()?;
        let (hash, size) = library::write::hash(staged.path())?;
        let now = chrono::Utc::now();
        let record = Material {
            schema_version: 1,
            id,
            revision_id: Uuid::new_v4(),
            parent_revision_ids: vec![],
            writer_device_id: context.device,
            created_at: now,
            updated_at: now,
            title: filename.chars().take(200).collect(),
            filename,
            chapter_id: chapter,
            kind: kind.into(),
            original_path,
            sha256: hash,
            size,
            status: "queued".into(),
            error: None,
            warnings: vec![],
            chunk_count: 0,
        };
        staged
            .persist_noclobber(&destination)
            .map_err(|e| e.error)?;
        fs::create_dir_all(safe_join(root, "materials/records")?)?;
        write_revision(root, &format!("materials/records/{id}.json"), &record, None)?;
        let info = JobInfo {
            id: Uuid::new_v4(),
            class_id: class,
            source_id: id,
            title: record.title,
            status: "queued".into(),
            error: None,
            updated_at: now.to_rfc3339(),
        };
        let disk = DiskJob {
            schema_version: 1,
            info,
            language: language.clone(),
            transcribe,
        };
        atomic_json(&job_path(context, disk.info.id)?, &disk, false)?;
        jobs.push(DiskJobHandle(disk));
    }
    Ok(jobs)
}
pub struct DiskJobHandle(DiskJob);
impl DiskJobHandle {
    pub fn source_id(&self) -> Uuid {
        self.0.info.source_id
    }
}
pub fn retry(
    context: &Context,
    root: &Path,
    class: Uuid,
    source: Uuid,
    language: String,
    transcribe: bool,
) -> Result<DiskJobHandle> {
    library::ensure_writable_class(root)?;
    let mut record = material(root, source)?;
    let expected = record.next(context.device);
    record.status = "queued".into();
    record.error = None;
    write_revision(
        root,
        &format!("materials/records/{source}.json"),
        &record,
        Some(expected),
    )?;
    let disk = DiskJob {
        schema_version: 1,
        info: JobInfo {
            id: Uuid::new_v4(),
            class_id: class,
            source_id: source,
            title: record.title,
            status: "queued".into(),
            error: None,
            updated_at: chrono::Utc::now().to_rfc3339(),
        },
        language,
        transcribe,
    };
    atomic_json(&job_path(context, disk.info.id)?, &disk, false)?;
    Ok(DiskJobHandle(disk))
}
pub fn enqueue(app: tauri::AppHandle, handle: DiskJobHandle) {
    let disk = handle.0;
    let runtime = app.state::<Runtime>().inner().clone();
    let cancel = Arc::new(AtomicBool::new(false));
    if let Ok(mut jobs) = runtime.jobs.lock() {
        jobs.insert(disk.info.id, (disk.clone(), cancel.clone()));
    }
    tauri::async_runtime::spawn(async move {
        let acquire = runtime.gate.clone().acquire_owned();
        tokio::pin!(acquire);
        let _permit = loop {
            tokio::select! {permit=&mut acquire=>{break permit.ok();},_=tokio::time::sleep(std::time::Duration::from_millis(150))=>{if cancel.load(Ordering::Relaxed){break None;}}}
        };
        let class = disk.info.class_id;
        let source = disk.info.source_id;
        let state = app.state::<crate::AppState>();
        let prepared = crate::with_service(&state, move |vault| {
            Ok((vault.local_context()?, vault.class_path(class)?))
        })
        .await;
        let Ok((context, root)) = prepared else {
            finish(
                &app,
                &runtime,
                &disk,
                "failed",
                Some("Reopen the source library and retry this material.".into()),
                None,
            );
            return;
        };
        update(&app, &runtime, &context, disk.info.id, "running", None);
        let path = root.clone();
        let token = cancel.clone();
        let job = disk.clone();
        let extracted = tauri::async_runtime::spawn_blocking(move || {
            if token.load(Ordering::Relaxed) {
                return Err(AppError::new("canceled", "Extraction canceled."));
            }
            extract_material(&path, source, &job.language, job.transcribe, &token)
        })
        .await
        .map_err(|_| unavailable())
        .and_then(|v| v);
        let error = extracted.as_ref().err().map(|e| e.message.clone());
        let canceled = cancel.load(Ordering::Relaxed);
        let status = if canceled {
            "canceled"
        } else if error.is_some() {
            "failed"
        } else {
            "complete"
        };
        let status_owned = status.to_string();
        let error_owned = error.clone();
        let outcome=crate::with_service(&app.state::<crate::AppState>(),move|vault|{
            let context=vault.local_context()?;let root=vault.class_path(class)?;library::ensure_writable_class(&root)?;
            let mut record=material(&root,source)?;let expected=record.next(context.device);
            match extracted {
                Ok((chunks,warnings)) if !canceled=>{
                    fs::create_dir_all(safe_join(&root,"materials/chunks")?)?;
                    library::write::coordinated(&root,context.device,||atomic_json(&safe_join(&root,&format!("materials/chunks/{source}.json"))?,&chunks,true))?;
                    record.chunk_count=chunks.chunks.len();record.warnings=warnings;record.status=if record.chunk_count==0{"needs-text"}else{"ready"}.into();record.error=None;
                    if record.chunk_count==0{record.warnings.push("No readable text was found. Keep the attachment and add a transcript or text note.".into());}
                },
                _=>{record.status=status_owned;record.error=error_owned;},
            }
            write_revision(&root,&format!("materials/records/{source}.json"),&record,Some(expected))?;
            Ok(())
        }).await;
        let error = outcome.err().map(|e| e.message).or(error);
        finish(
            &app,
            &runtime,
            &disk,
            if error.is_some() && status == "complete" {
                "failed"
            } else {
                status
            },
            error,
            Some(&context),
        );
    });
}
fn update(
    app: &tauri::AppHandle,
    runtime: &Runtime,
    context: &Context,
    id: Uuid,
    status: &str,
    error: Option<String>,
) {
    if let Ok(mut jobs) = runtime.jobs.lock() {
        if let Some((job, _)) = jobs.get_mut(&id) {
            job.info.status = status.into();
            job.info.error = error;
            job.info.updated_at = chrono::Utc::now().to_rfc3339();
            if let Ok(path) = job_path(context, id) {
                let _ = atomic_json(&path, job, true);
            }
            let _ = app.emit("study://changed", job.info.class_id);
        }
    }
}
fn finish(
    app: &tauri::AppHandle,
    runtime: &Runtime,
    job: &DiskJob,
    status: &str,
    error: Option<String>,
    context: Option<&Context>,
) {
    if let Some(context) = context {
        update(app, runtime, context, job.info.id, status, error);
    } else if let Ok(mut jobs) = runtime.jobs.lock() {
        if let Some((value, _)) = jobs.get_mut(&job.info.id) {
            value.info.status = status.into();
            value.info.error = error;
        }
    }
}
pub fn resume(app: &tauri::AppHandle, support: &Path) {
    let directory = support.join("ingestion-jobs");
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    let runtime = app.state::<Runtime>();
    for entry in entries.flatten().take(2000) {
        if entry.path().extension().is_none_or(|s| s != "json") {
            continue;
        }
        if let Ok(mut job) = read_json::<DiskJob>(&entry.path()) {
            if ["queued", "running", "canceling"].contains(&job.info.status.as_str()) {
                job.info.status = "queued".into();
                enqueue(app.clone(), DiskJobHandle(job));
            } else if let Ok(mut jobs) = runtime.jobs.lock() {
                jobs.insert(job.info.id, (job, Arc::new(AtomicBool::new(false))));
            }
        }
    }
}
pub(crate) fn extract_material(
    root: &Path,
    source: Uuid,
    language: &str,
    transcribe: bool,
    cancel: &AtomicBool,
) -> Result<(Chunks, Vec<String>)> {
    let record = material(root, source)?;
    let path = safe_join(root, &record.original_path)?;
    if library::write::hash(&path)?.0 != record.sha256 {
        return Err(AppError::new("source_changed","The original attachment changed. Re-import it so citations can keep the correct revision."));
    }
    let mut result = vec![];
    let mut warnings = vec![];
    match record.kind.as_str() {
        "text" => {
            let mut bytes = vec![];
            fs::File::open(&path)?
                .take(16 * 1024 * 1024 + 1)
                .read_to_end(&mut bytes)?;
            if bytes.len() > 16 * 1024 * 1024 {
                return Err(AppError::new(
                    "material_limit",
                    "Split this text into smaller chapter files.",
                ));
            }
            let text = String::from_utf8(bytes).map_err(|_| {
                AppError::new(
                    "text_encoding",
                    "Save this note or transcript as UTF-8 text and import it again.",
                )
            })?;
            result = plain_chunks(source, &record.sha256, &text, None, None, None, 0);
        }
        "slides" => {
            let mut archive = zip::ZipArchive::new(fs::File::open(&path)?)
                .map_err(|_| AppError::new("invalid_slides", "This PPTX archive is invalid."))?;
            if archive.len() > 20000 {
                return Err(AppError::new(
                    "material_limit",
                    "This slide deck has too many archive entries.",
                ));
            }
            let pattern = regex::Regex::new(r"^ppt/slides/slide([0-9]+)\.xml$").unwrap();
            let mut slides = vec![];
            for index in 0..archive.len() {
                let file = archive
                    .by_index(index)
                    .map_err(|_| AppError::new("invalid_slides", "A slide could not be read."))?;
                let name = file
                    .name()
                    .map_err(|_| AppError::new("invalid_slides", "A slide name is invalid."))?;
                if let Some(c) = pattern.captures(&name) {
                    slides.push((c[1].parse::<u32>().unwrap_or(0), name.into_owned()));
                }
            }
            slides.sort_by_key(|s| s.0);
            if let Ok(xml) = read_slide_xml(&mut archive, "ppt/presentation.xml") {
                let relationships =
                    read_slide_xml(&mut archive, "ppt/_rels/presentation.xml.rels")?;
                let relation = regex::Regex::new(r#"<Relationship\b([^>]*)/?>"#).unwrap();
                let attribute = regex::Regex::new(r#"([\w:]+)\s*=\s*["']([^"']*)["']"#).unwrap();
                let mut targets = BTreeMap::new();
                for r in relation.captures_iter(&relationships) {
                    let attrs = attribute
                        .captures_iter(&r[1])
                        .map(|c| (c[1].to_string(), c[2].to_string()))
                        .collect::<BTreeMap<_, _>>();
                    if attrs.get("Type").is_some_and(|s| s.ends_with("/slide"))
                        && attrs.get("TargetMode").is_none_or(|s| s != "External")
                    {
                        if let (Some(id), Some(target)) = (attrs.get("Id"), attrs.get("Target")) {
                            let path = if target.starts_with('/') {
                                target.trim_start_matches('/').to_string()
                            } else {
                                format!("ppt/{target}")
                            };
                            crate::storage::validate_relative(&path)?;
                            targets.insert(id.clone(), path);
                        }
                    }
                }
                let order = regex::Regex::new(r#"<p:sldId\b([^>]*)/?>"#).unwrap();
                let mut ordered = vec![];
                for row in order.captures_iter(&xml) {
                    let id = attribute
                        .captures_iter(&row[1])
                        .find(|a| &a[1] == "r:id")
                        .map(|a| a[2].to_string())
                        .ok_or_else(|| {
                            AppError::new("invalid_slides", "A slide relationship is missing.")
                        })?;
                    let target = targets.get(&id).ok_or_else(|| {
                        AppError::new("invalid_slides", "A slide relationship is invalid.")
                    })?;
                    if !slides.iter().any(|(_, name)| name == target)
                        || ordered.iter().any(|(_, name)| name == target)
                    {
                        return Err(AppError::new(
                            "invalid_slides",
                            "The slide order is invalid.",
                        ));
                    }
                    ordered.push((ordered.len() as u32 + 1, target.clone()));
                }
                if !ordered.is_empty() {
                    slides = ordered;
                }
            }
            if slides.len() > 1000 {
                return Err(AppError::new(
                    "material_limit",
                    "Use a deck with at most 1,000 slides.",
                ));
            }
            let texts = regex::Regex::new(r"(?s)<a:t(?:\s[^>]*)?>(.*?)</a:t>").unwrap();
            for (index, (_, name)) in slides.into_iter().enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    return Err(AppError::new("canceled", "Extraction canceled."));
                }
                let mut xml = String::new();
                archive
                    .by_name(&name)
                    .map_err(|_| AppError::new("invalid_slides", "A slide is unavailable."))?
                    .take(2_000_001)
                    .read_to_string(&mut xml)?;
                if xml.len() > 2_000_000 {
                    return Err(AppError::new(
                        "material_limit",
                        "A slide is too large to extract safely.",
                    ));
                }
                let text = texts
                    .captures_iter(&xml)
                    .map(|c| decode_xml(&c[1]))
                    .collect::<Vec<_>>()
                    .join("\n");
                result.extend(plain_chunks(
                    source,
                    &record.sha256,
                    &text,
                    Some(index as u32 + 1),
                    None,
                    None,
                    result.len(),
                ));
                if result.len() > 10000 {
                    return Err(AppError::new(
                        "material_limit",
                        "Split this material into chapters.",
                    ));
                }
            }
        }
        kind => {
            let extracted = media::extract(&path, kind, language, 0, transcribe, cancel)?;
            warnings = extracted.warnings;
            for chunk in extracted.chunks {
                result.extend(plain_chunks(
                    source,
                    &record.sha256,
                    &chunk.text,
                    chunk.page,
                    chunk.start_seconds,
                    chunk.end_seconds,
                    result.len(),
                ));
                if result.len() > 10000 {
                    return Err(AppError::new(
                        "material_limit",
                        "Split this material into chapters.",
                    ));
                }
            }
        }
    }
    if result.len() > 10000 {
        return Err(AppError::new(
            "material_limit",
            "This extraction is too large. Split the material into chapters.",
        ));
    }
    Ok((
        Chunks {
            schema_version: 1,
            source_id: source,
            source_hash: record.sha256,
            chunks: result,
        },
        warnings,
    ))
}
fn decode_xml(text: &str) -> String {
    scraper::Html::parse_fragment(text)
        .root_element()
        .text()
        .collect::<String>()
}

fn read_slide_xml(archive: &mut zip::ZipArchive<fs::File>, name: &str) -> Result<String> {
    let mut text = String::new();
    archive
        .by_name(name)
        .map_err(|_| {
            AppError::new(
                "invalid_slides",
                "A presentation relationship is unavailable.",
            )
        })?
        .take(2_000_001)
        .read_to_string(&mut text)?;
    if text.len() > 2_000_000 {
        return Err(AppError::new(
            "material_limit",
            "The presentation metadata is too large.",
        ));
    }
    Ok(text)
}
