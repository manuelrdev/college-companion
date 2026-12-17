pub mod dag;
pub mod jobs;
pub mod media;
pub mod memory;
pub mod records;
pub mod review;

use crate::{
    error::{AppError, Result},
    library,
    records::{ClassRecord, RevisionRecord},
    storage::{read_json, safe_join, write_revision},
    workspace::Context,
};
use records::*;
use std::{fs, path::Path};
use uuid::Uuid;

fn current_class(root: &Path) -> Result<ClassRecord> {
    let value: ClassRecord = read_json(&safe_join(root, "class.json")?)?;
    value.validate()?;
    Ok(value)
}
pub fn chapter(root: &Path, id: Uuid) -> Result<Chapter> {
    let class = current_class(root)?;
    let reference = class
        .chapters
        .iter()
        .find(|c| c.id == id)
        .ok_or_else(|| AppError::new("unknown_chapter", "This chapter is unavailable."))?;
    let record: Chapter = read_json(&safe_join(
        root,
        &format!("{}/chapter.json", reference.folder),
    )?)?;
    record.validate()?;
    if record.id != id {
        return Err(AppError::new(
            "invalid_chapter",
            "The chapter identity changed.",
        ));
    }
    Ok(record)
}
fn read_folder<T: serde::de::DeserializeOwned + RevisionRecord>(
    root: &Path,
    relative: &str,
) -> Result<Vec<T>> {
    let path = safe_join(root, relative)?;
    if !path.try_exists()? {
        return Ok(vec![]);
    }
    let mut result = vec![];
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        if entry.file_type()?.is_file() && entry.path().extension().is_some_and(|s| s == "json") {
            let value: T = read_json(&entry.path())?;
            value.validate()?;
            if entry
                .path()
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| Uuid::parse_str(s).ok())
                .is_none_or(|id| id != value.id())
            {
                return Err(AppError::new(
                    "invalid_study_record",
                    "A study record has a mismatched filename identity.",
                ));
            }
            result.push(value);
            if result.len() > 5000 {
                return Err(AppError::new(
                    "material_limit",
                    "This class has too many records. Split it into separate topics.",
                ));
            }
        }
    }
    Ok(result)
}
pub fn status(root: &Path) -> Result<StudyStatus> {
    let class = current_class(root)?;
    let mut chapters = vec![];
    for reference in &class.chapters {
        let path = safe_join(root, &format!("{}/chapter.json", reference.folder))?;
        if path.try_exists()? {
            chapters.push(chapter(root, reference.id)?);
        } else {
            chapters.push(Chapter {
                schema_version: 1,
                id: reference.id,
                revision_id: class.revision_id,
                parent_revision_ids: vec![],
                writer_device_id: class.writer_device_id,
                created_at: class.created_at,
                updated_at: class.updated_at,
                title: reference.title.clone(),
                order: reference.order,
                goal: String::new(),
            });
        }
    }
    chapters.sort_by_key(|c| c.order);
    Ok(StudyStatus {
        chapters,
        materials: read_folder(root, "materials/records")?,
        propositions: read_folder(root, "memory/propositions")?,
        chains: read_folder(root, "memory/chains")?,
        reviews: review::read_all(root)?,
        layout: if safe_join(root, "memory/graph-layout.json")?.try_exists()? {
            read_json(&safe_join(root, "memory/graph-layout.json")?)?
        } else {
            serde_json::json!({"positions":{}})
        },
    })
}
pub fn save_chapter(context: &Context, root: &Path, input: ChapterInput) -> Result<StudyStatus> {
    library::ensure_writable_class(root)?;
    crate::records::validate_text(&input.title, "Chapter title", 200)?;
    if input.goal.len() > 4000 {
        return Err(AppError::new(
            "validation",
            "Keep the chapter goal under 4,000 characters.",
        ));
    }
    let mut class = current_class(root)?;
    let now = chrono::Utc::now();
    let (mut record, expected) = if let Some(id) = input.id {
        let existing = class
            .chapters
            .iter()
            .find(|c| c.id == id)
            .ok_or_else(|| AppError::new("unknown_chapter", "This chapter is unavailable."))?;
        let path = safe_join(root, &format!("{}/chapter.json", existing.folder))?;
        if path.try_exists()? {
            let mut value = chapter(root, id)?;
            let expected = input.expected_revision.ok_or_else(|| {
                AppError::new("revision_conflict", "Reload this chapter before editing.")
            })?;
            value.parent_revision_ids = vec![expected];
            value.revision_id = Uuid::new_v4();
            value.updated_at = now;
            value.writer_device_id = context.device;
            (value, Some(expected))
        } else {
            (
                Chapter {
                    schema_version: 1,
                    id,
                    revision_id: Uuid::new_v4(),
                    parent_revision_ids: vec![],
                    writer_device_id: context.device,
                    created_at: now,
                    updated_at: now,
                    title: input.title.clone(),
                    order: input.order,
                    goal: input.goal.clone(),
                },
                None,
            )
        }
    } else {
        (
            Chapter {
                schema_version: 1,
                id: Uuid::new_v4(),
                revision_id: Uuid::new_v4(),
                parent_revision_ids: vec![],
                writer_device_id: context.device,
                created_at: now,
                updated_at: now,
                title: input.title.clone(),
                order: input.order,
                goal: input.goal.clone(),
            },
            None,
        )
    };
    record.title = input.title.trim().into();
    record.order = input.order;
    record.goal = input.goal;
    let folder = class
        .chapters
        .iter()
        .find(|c| c.id == record.id)
        .map(|c| c.folder.clone())
        .unwrap_or_else(|| format!("chapters/{}", record.id));
    fs::create_dir_all(safe_join(root, &folder)?)?;
    write_revision(
        &safe_join(root, &folder)?,
        "chapter.json",
        &record,
        expected,
    )?;
    let expected = class.revision_id;
    class.parent_revision_ids = vec![expected];
    class.revision_id = Uuid::new_v4();
    class.updated_at = now;
    class.writer_device_id = context.device;
    class.chapters.retain(|c| c.id != record.id);
    class.chapters.push(crate::records::Chapter {
        id: record.id,
        title: record.title,
        order: record.order,
        folder,
    });
    write_revision(root, "class.json", &class, Some(expected))?;
    status(root)
}
pub fn material(root: &Path, id: Uuid) -> Result<Material> {
    let value: Material = read_json(&safe_join(root, &format!("materials/records/{id}.json"))?)?;
    value.validate()?;
    if value.id != id {
        return Err(AppError::new(
            "invalid_source",
            "The source identity changed.",
        ));
    }
    crate::storage::validate_relative(&value.original_path)?;
    Ok(value)
}
pub fn chunks(root: &Path, id: Uuid) -> Result<Chunks> {
    let record = material(root, id)?;
    let chunks: Chunks = crate::storage::read_json_limited(
        &safe_join(root, &format!("materials/chunks/{id}.json"))?,
        &[1],
        32 * 1024 * 1024,
    )?;
    chunks.validate()?;
    if chunks.source_id != id || chunks.source_hash != record.sha256 || chunks.chunks.len() > 10000
    {
        return Err(AppError::new(
            "invalid_source",
            "The extracted text does not match this source.",
        ));
    }
    Ok(chunks)
}
pub fn kind(path: &Path) -> Result<&'static str> {
    match path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase()
        .as_str()
    {
        "pdf" => Ok("pdf"),
        "pptx" => Ok("slides"),
        "md" | "txt" | "csv" | "srt" | "vtt" => Ok("text"),
        "png" | "jpg" | "jpeg" | "heic" | "tiff" | "webp" => Ok("image"),
        "m4a" | "mp3" | "wav" | "aiff" | "caf" | "aac" | "flac" => Ok("audio"),
        "mp4" | "mov" | "m4v" | "webm" => Ok("video"),
        _ => Err(AppError::new(
            "unsupported_material",
            "Choose PDF, PPTX, text, image, audio, or video material.",
        )),
    }
}
pub fn plain_chunks(
    source: Uuid,
    hash: &str,
    text: &str,
    page: Option<u32>,
    start: Option<f64>,
    end: Option<f64>,
    offset: usize,
) -> Vec<Chunk> {
    let mut result = vec![];
    let mut value = String::new();
    for character in text.chars() {
        if value.len() + character.len_utf8() > 2400 && !value.is_empty() {
            let index = result.len() + offset;
            result.push(Chunk {
                id: Uuid::new_v5(
                    &source,
                    format!("{hash}:{index}:{page:?}:{start:?}:{}", value).as_bytes(),
                ),
                text: std::mem::take(&mut value),
                page,
                start_seconds: start,
                end_seconds: end,
            });
        }
        value.push(character);
    }
    if !value.is_empty() {
        let index = result.len() + offset;
        result.push(Chunk {
            id: Uuid::new_v5(
                &source,
                format!("{hash}:{index}:{page:?}:{start:?}:{}", value).as_bytes(),
            ),
            text: value,
            page,
            start_seconds: start,
            end_seconds: end,
        });
    }
    result
}
pub fn syllabus_proposals(root: &Path, id: Uuid) -> Result<Vec<String>> {
    let chunks = chunks(root, id)?;
    let pattern = regex::Regex::new(
        r"(?im)^(?:chapter|module|unit|week|lecture|section)\s*[0-9IVX]+[\s:.\-–]+([^\n]{2,150})",
    )
    .unwrap();
    let mut proposals = vec![];
    for chunk in chunks.chunks {
        for capture in pattern.captures_iter(&chunk.text).take(100) {
            let title = capture.get(0).unwrap().as_str().trim().to_string();
            if !proposals.contains(&title) {
                proposals.push(title);
            }
        }
    }
    if proposals.len() > 100 {
        proposals.truncate(100);
    }
    Ok(proposals)
}
