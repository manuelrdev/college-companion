use super::{chunks, material, records::*, status};
use crate::{
    error::{AppError, Result},
    library,
    storage::{read_json, safe_join, write_revision},
    workspace::Context,
};
use rusqlite::{params, Connection, OptionalExtension};
use std::{fs, path::Path};
use uuid::Uuid;

fn db_error(_: rusqlite::Error) -> AppError {
    AppError::new(
        "memory_index",
        "The local memory cache could not be read. Your original sources are preserved.",
    )
}
fn citation(
    class: Uuid,
    id: Uuid,
    path: String,
    title: String,
    hash: String,
    chunk: Chunk,
    source: Option<Uuid>,
) -> Citation {
    Citation {
        id,
        class_id: class,
        source_id: source,
        relative_path: path,
        title,
        source_hash: hash,
        page: chunk.page,
        start_seconds: chunk.start_seconds,
        end_seconds: chunk.end_seconds,
        excerpt: chunk.text,
        label: String::new(),
    }
}
/// FTS5 terms for the question plus any AI-expanded keywords (already sanitized).
pub(crate) fn query_terms(query: &str, expanded: &[String]) -> String {
    let stop = [
        "a", "an", "the", "what", "which", "how", "why", "does", "do", "is", "are", "of", "in",
        "to", "and", "or", "for", "me", "my", "explain", "please", "can", "you", "about", "this",
        "that",
    ];
    let pattern = regex::Regex::new(r"[\pL\pN_]{2,}").unwrap();
    pattern
        .find_iter(query)
        .map(|m| m.as_str().to_lowercase())
        .filter(|w| !stop.contains(&w.as_str()))
        .take(20)
        .map(|s| format!("\"{s}\"*"))
        .chain(expanded.iter().take(8).filter_map(|term| {
            let words = pattern
                .find_iter(term)
                .map(|m| m.as_str().to_lowercase())
                .collect::<Vec<_>>();
            match words.len() {
                1 => Some(format!("\"{}\"*", words[0])),
                2 => Some(format!("\"{} {}\"", words[0], words[1])),
                _ => None,
            }
        }))
        .fold(Vec::<String>::new(), |mut terms, term| {
            if !terms.contains(&term) {
                terms.push(term);
            }
            terms
        })
        .join(" OR ")
}
fn update_index(context: &Context, root: &Path, class: Uuid) -> Result<Connection> {
    let folder = context.cache.join("memory");
    fs::create_dir_all(&folder)?;
    let path = folder.join(format!("{class}.sqlite"));
    let open = || -> rusqlite::Result<Connection> {
        let connection = Connection::open(&path)?;
        connection.execute_batch("PRAGMA journal_mode=WAL;CREATE TABLE IF NOT EXISTS documents(id TEXT PRIMARY KEY,hash TEXT NOT NULL);CREATE VIRTUAL TABLE IF NOT EXISTS chunks USING fts5(document_id UNINDEXED,citation UNINDEXED,title,text);")?;
        Ok(connection)
    };
    let mut connection = match open() {
        Ok(c) => c,
        Err(e)
            if matches!(
                e.sqlite_error_code(),
                Some(rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt)
            ) =>
        {
            for suffix in ["", "-wal", "-shm"] {
                let p = folder.join(format!("{class}.sqlite{suffix}"));
                if p.try_exists()? {
                    fs::rename(
                        &p,
                        folder.join(format!("{class}-recovery-{}{suffix}", Uuid::new_v4())),
                    )?;
                }
            }
            open().map_err(db_error)?
        }
        Err(e) => return Err(db_error(e)),
    };
    let state = status(root)?;
    let transaction = connection.transaction().map_err(db_error)?;
    let mut seen = std::collections::HashSet::new();
    for source in state.materials.iter().filter(|m| m.status == "ready") {
        let doc = source.id.to_string();
        seen.insert(doc.clone());
        let file = safe_join(root, &format!("materials/chunks/{}.json", source.id))?;
        if !file.try_exists()? {
            continue;
        }
        let hash = library::write::hash(&file)?.0;
        let prior: Option<String> = transaction
            .query_row("SELECT hash FROM documents WHERE id=?1", [&doc], |r| {
                r.get(0)
            })
            .optional()
            .map_err(db_error)?;
        if prior.as_deref() == Some(&hash) {
            continue;
        }
        let source_chunks = chunks(root, source.id)?;
        transaction
            .execute("DELETE FROM chunks WHERE document_id=?1", [&doc])
            .map_err(db_error)?;
        for chunk in source_chunks.chunks {
            let cite = citation(
                class,
                chunk.id,
                source.original_path.clone(),
                source.title.clone(),
                source.sha256.clone(),
                chunk,
                Some(source.id),
            );
            let json = serde_json::to_string(&cite)?;
            transaction
                .execute(
                    "INSERT INTO chunks VALUES(?1,?2,?3,?4)",
                    params![doc, json, source.title, cite.excerpt],
                )
                .map_err(db_error)?;
        }
        transaction
            .execute(
                "INSERT OR REPLACE INTO documents VALUES(?1,?2)",
                params![doc, hash],
            )
            .map_err(db_error)?;
    }
    // Remove stale cache rows only after the complete source enumeration succeeds.
    let old: Vec<String> = {
        let mut s = transaction
            .prepare("SELECT id FROM documents")
            .map_err(db_error)?;
        let rows = s.query_map([], |r| r.get(0)).map_err(db_error)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(db_error)?
    };
    for id in old {
        if !seen.contains(&id) {
            transaction
                .execute("DELETE FROM chunks WHERE document_id=?1", [&id])
                .map_err(db_error)?;
            transaction
                .execute("DELETE FROM documents WHERE id=?1", [&id])
                .map_err(db_error)?;
        }
    }
    transaction.commit().map_err(db_error)?;
    Ok(connection)
}
pub fn search(
    context: &Context,
    classes: &[(crate::vault::ClassSummary, std::path::PathBuf)],
    query: &str,
    chapter: Option<Uuid>,
    expanded: &[String],
) -> Result<Vec<Citation>> {
    if query.len() > 1000 {
        return Err(AppError::new(
            "validation",
            "Use up to 1,000 characters for a memory query.",
        ));
    }
    let terms = query_terms(query, expanded);
    let clean_pattern = regex::Regex::new(r"[^\pL\pN_\s]").unwrap();
    let mut candidates = vec![];
    for (class, root) in classes {
        let connection = update_index(context, root, class.id)?;
        if !terms.is_empty() {
            let mut statement=connection.prepare("SELECT citation FROM chunks WHERE chunks MATCH ?1 ORDER BY bm25(chunks) LIMIT 30").map_err(db_error)?;
            let rows = statement
                .query_map([&terms], |r| r.get::<_, String>(0))
                .map_err(db_error)?;
            for row in rows {
                let value: Citation = serde_json::from_str(&row.map_err(db_error)?)?;
                if let Some(chapter) = chapter {
                    if value.source_id.is_none_or(|id| {
                        material(root, id)
                            .map(|m| m.chapter_id != Some(chapter))
                            .unwrap_or(true)
                    }) {
                        continue;
                    }
                }
                value.validate()?;
                candidates.push(value);
            }
        }
        // Existing notes, propositions, chains and session transcripts use the class FTS cache.
        if !terms.is_empty() {
            let cleaned = clean_pattern.replace_all(query, " ").to_string();
            let words = cleaned
                .split_whitespace()
                .filter(|w| w.len() > 2)
                .take(6)
                .collect::<Vec<_>>();
            for term in words {
                for hit in crate::index::search(&context.cache, class, term)? {
                    if hit.relative_path.starts_with("materials/")
                        || hit.relative_path == "class.json"
                    {
                        continue;
                    }
                    if chapter.is_some() {
                        continue;
                    }
                    let path = safe_join(root, &hit.relative_path)?;
                    let (hash, _) = library::write::hash(&path)?;
                    candidates.push(Citation {
                        id: Uuid::new_v5(
                            &class.id,
                            format!("{}:{hash}:{}", hit.relative_path, hit.snippet).as_bytes(),
                        ),
                        class_id: class.id,
                        source_id: None,
                        relative_path: hit.relative_path,
                        title: hit.title,
                        source_hash: hash,
                        page: None,
                        start_seconds: None,
                        end_seconds: None,
                        excerpt: hit.snippet.chars().take(2400).collect(),
                        label: String::new(),
                    });
                }
            }
        }
    }
    candidates.sort_by_key(|c| {
        std::cmp::Reverse(
            query
                .to_lowercase()
                .split_whitespace()
                .filter(|w| w.len() > 2 && c.excerpt.to_lowercase().contains(w))
                .count(),
        )
    });
    let mut seen = std::collections::HashSet::new();
    candidates.retain(|c| seen.insert(c.id));
    candidates.truncate(40);
    for (index, cite) in candidates.iter_mut().enumerate() {
        cite.label = format!("S{}", index + 1);
    }
    Ok(candidates)
}
pub fn chapter_context(root: &Path, class: Uuid, id: Uuid) -> Result<Vec<Citation>> {
    super::chapter(root, id)?;
    let state = status(root)?;
    let mut result = vec![];
    for source in state
        .materials
        .into_iter()
        .filter(|m| m.chapter_id == Some(id) && m.status == "ready")
    {
        for chunk in chunks(root, source.id)?.chunks.into_iter().take(4) {
            result.push(citation(
                class,
                chunk.id,
                source.original_path.clone(),
                source.title.clone(),
                source.sha256.clone(),
                chunk,
                Some(source.id),
            ));
            if result.len() >= 8 {
                break;
            }
        }
        if result.len() >= 8 {
            break;
        }
    }
    for (i, cite) in result.iter_mut().enumerate() {
        cite.label = format!("S{}", i + 1);
    }
    Ok(result)
}
pub fn save_idea(context: &Context, root: &Path, input: IdeaInput) -> Result<StudyStatus> {
    library::ensure_writable_class(root)?;
    crate::records::validate_text(&input.title, "Idea title", 200)?;
    if input.body.len() > 16000 || input.citations.len() > 20 {
        return Err(AppError::new(
            "validation",
            "Keep an idea under 16,000 characters with at most 20 citations.",
        ));
    }
    for citation in &input.citations {
        citation.validate()?;
    }
    let now = chrono::Utc::now();
    let (mut value, expected) = if let Some(id) = input.id {
        let mut record: Proposition =
            read_json(&safe_join(root, &format!("memory/propositions/{id}.json"))?)?;
        let expected = input.expected_revision.ok_or_else(|| {
            AppError::new("revision_conflict", "Reload this idea before editing.")
        })?;
        record.parent_revision_ids = vec![expected];
        record.revision_id = Uuid::new_v4();
        record.updated_at = now;
        record.writer_device_id = context.device;
        (record, Some(expected))
    } else {
        (
            Proposition {
                schema_version: 1,
                id: Uuid::new_v4(),
                revision_id: Uuid::new_v4(),
                parent_revision_ids: vec![],
                writer_device_id: context.device,
                created_at: now,
                updated_at: now,
                title: input.title.clone(),
                body: input.body.clone(),
                citations: vec![],
                prerequisites: vec![],
                mastery_tier: None,
            },
            None,
        )
    };
    value.title = input.title;
    value.body = input.body;
    value.citations = input.citations;
    fs::create_dir_all(safe_join(root, "memory/propositions")?)?;
    write_revision(
        root,
        &format!("memory/propositions/{}.json", value.id),
        &value,
        expected,
    )?;
    status(root)
}
/// Replaces one idea's prerequisites and tier after checking the whole class
/// graph stays acyclic. Other fields and the revision history are preserved.
pub fn save_links(context: &Context, root: &Path, input: IdeaLinksInput) -> Result<StudyStatus> {
    library::ensure_writable_class(root)?;
    let current = status(root)?;
    super::dag::check_prerequisites(&current.propositions, input.id, &input.prerequisites)?;
    let mut record = current
        .propositions
        .into_iter()
        .find(|p| p.id == input.id)
        .ok_or_else(|| AppError::new("unknown_idea", "This idea is unavailable."))?;
    if record.revision_id != input.expected_revision {
        return Err(AppError::new(
            "revision_conflict",
            "This idea changed on another device. Reload the graph and try again.",
        ));
    }
    record.prerequisites = input.prerequisites;
    record.mastery_tier = input.mastery_tier;
    let expected = record.next(context.device);
    write_revision(
        root,
        &format!("memory/propositions/{}.json", record.id),
        &record,
        Some(expected),
    )?;
    status(root)
}
pub fn save_chain(context: &Context, root: &Path, input: ChainInput) -> Result<StudyStatus> {
    library::ensure_writable_class(root)?;
    if input.steps.len() < 2
        || input.steps.len() > 30
        || input.explanation.len() > 16000
        || input.citations.len() > 20
    {
        return Err(AppError::new(
            "validation",
            "Choose 2–30 ideas and a concise explanation for this reasoning chain.",
        ));
    }
    for id in &input.steps {
        let _: Proposition =
            read_json(&safe_join(root, &format!("memory/propositions/{id}.json"))?)?;
    }
    for citation in &input.citations {
        citation.validate()?;
    }
    let now = chrono::Utc::now();
    let (mut value, expected) = if let Some(id) = input.id {
        let mut record: ReasoningChain =
            read_json(&safe_join(root, &format!("memory/chains/{id}.json"))?)?;
        let expected = input.expected_revision.ok_or_else(|| {
            AppError::new("revision_conflict", "Reload this chain before editing.")
        })?;
        record.parent_revision_ids = vec![expected];
        record.revision_id = Uuid::new_v4();
        record.updated_at = now;
        record.writer_device_id = context.device;
        (record, Some(expected))
    } else {
        (
            ReasoningChain {
                schema_version: 1,
                id: Uuid::new_v4(),
                revision_id: Uuid::new_v4(),
                parent_revision_ids: vec![],
                writer_device_id: context.device,
                created_at: now,
                updated_at: now,
                title: input.title.clone(),
                steps: vec![],
                explanation: String::new(),
                citations: vec![],
            },
            None,
        )
    };
    value.title = input.title;
    value.steps = input.steps;
    value.explanation = input.explanation;
    value.citations = input.citations;
    fs::create_dir_all(safe_join(root, "memory/chains")?)?;
    write_revision(
        root,
        &format!("memory/chains/{}.json", value.id),
        &value,
        expected,
    )?;
    status(root)
}

#[cfg(test)]
mod expansion_tests {
    #[test]
    fn expanded_terms_join_the_literal_query_without_duplicates() {
        let base = super::query_terms("What is impulse?", &[]);
        assert_eq!(base, "\"impulse\"*");
        let merged = super::query_terms(
            "What is impulse?",
            &[
                "impulse".into(),
                "change in".into(),
                "momentum".into(),
                "a b c".into(),
            ],
        );
        assert_eq!(merged, "\"impulse\"* OR \"change in\" OR \"momentum\"*");
    }
}
