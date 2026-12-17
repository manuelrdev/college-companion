use crate::{
    error::{AppError, Result},
    records::ClassRecord,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

pub fn initialize(cache: &Path, class: &ClassRecord, root: &Path) -> Result<()> {
    let dir = cache.join("indexes").join(class.id.to_string());
    fs::create_dir_all(&dir)?;
    let path = dir.join("search.sqlite");
    let hash = format!("{:x}", Sha256::digest(serde_json::to_vec(class)?));
    match initialize_db(&path, class, &hash) {
        Ok(()) => index_sources(&path, root),
        Err(error)
            if matches!(
                error.sqlite_error_code(),
                Some(rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase)
            ) =>
        {
            let recovery = format!("search-corrupt-{}", uuid::Uuid::new_v4());
            for suffix in ["", "-wal", "-shm"] {
                let original = dir.join(format!("search.sqlite{suffix}"));
                if original.try_exists()? {
                    fs::rename(original, dir.join(format!("{recovery}.sqlite{suffix}")))?;
                }
            }
            initialize_db(&path, class, &hash).map_err(index_error)?;
            index_sources(&path, root)
        }
        Err(error) => Err(index_error(error)),
    }
}

fn initialize_db(path: &Path, class: &ClassRecord, hash: &str) -> rusqlite::Result<()> {
    let connection = Connection::open(path)?;
    connection.execute_batch(
        "PRAGMA journal_mode=WAL;
        CREATE TABLE IF NOT EXISTS indexed_files (
            relative_path TEXT PRIMARY KEY, record_id TEXT NOT NULL,
            content_hash TEXT NOT NULL, schema_version INTEGER NOT NULL,
            indexed_at TEXT NOT NULL, index_status TEXT NOT NULL
        );
        CREATE VIRTUAL TABLE IF NOT EXISTS content_fts USING fts5(record_id UNINDEXED, title, body);
        PRAGMA user_version=1;",
    )?;
    let mut connection = connection;
    let transaction = connection.transaction()?;
    transaction.execute(
        "INSERT OR REPLACE INTO indexed_files VALUES ('class.json', ?1, ?2, 1, ?3, 'indexed')",
        params![class.id.to_string(), hash, chrono::Utc::now().to_rfc3339()],
    )?;
    transaction.execute(
        "DELETE FROM content_fts WHERE record_id = ?1",
        [class.id.to_string()],
    )?;
    transaction.execute(
        "INSERT INTO content_fts VALUES (?1, ?2, ?3)",
        params![class.id.to_string(), class.title, class.description],
    )?;
    transaction.commit()?;
    Ok(())
}

fn index_error(_: rusqlite::Error) -> AppError {
    AppError::new("index_unavailable", "The local search cache is unavailable. Your class files are preserved; you can still open this class.")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SearchScope {
    Class,
    Semester,
    IncludePast,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub class_id: uuid::Uuid,
    pub class_title: String,
    pub semester_id: Option<uuid::Uuid>,
    pub relative_path: String,
    pub title: String,
    pub snippet: String,
    pub session_id: Option<uuid::Uuid>,
}
fn sources(root: &Path, folder: &str, result: &mut Vec<(String, String, String)>) -> Result<()> {
    let path = if folder.is_empty() {
        root.to_path_buf()
    } else {
        crate::storage::safe_join(root, folder)?
    };
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || ["cache", "conflicts"].contains(&name.as_str()) {
            continue;
        }
        let relative = if folder.is_empty() {
            name.clone()
        } else {
            format!("{folder}/{name}")
        };
        let path = crate::storage::safe_join(root, &relative)?;
        let meta = fs::symlink_metadata(&path)?;
        if meta.is_dir() {
            sources(root, &relative, result)?;
        } else if meta.is_file() && meta.len() <= 2 * 1024 * 1024 && relative != "class.json" {
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            if ["md", "txt", "json"].contains(&ext) {
                let text = fs::read_to_string(&path)?;
                let mut title = name.clone();
                let body = if ext == "json" {
                    match serde_json::from_str::<serde_json::Value>(&text) {
                        Ok(value) => {
                            title = value
                                .get("title")
                                .and_then(|v| v.as_str())
                                .unwrap_or(&name)
                                .to_string();
                            if folder == "sessions/notes" {
                                title = "Session notes".to_string();
                                value
                                    .get("markdown")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or_default()
                                    .to_string()
                            } else if folder.starts_with("sessions") {
                                title = value
                                    .get("title")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or(&name)
                                    .to_string();
                                value
                                    .get("messages")
                                    .and_then(|v| v.as_array())
                                    .map(|messages| {
                                        messages
                                            .iter()
                                            .filter_map(|m| {
                                                m.get("content").and_then(|v| v.as_str())
                                            })
                                            .collect::<Vec<_>>()
                                            .join("\n")
                                    })
                                    .unwrap_or_default()
                            } else if folder.starts_with("memory")
                                || folder.starts_with("chapters")
                                || folder.starts_with("notes")
                                || folder.starts_with("transcripts")
                            {
                                let mut strings = vec![];
                                let structured = folder.starts_with("memory/propositions")
                                    || folder.starts_with("memory/chains")
                                    || name == "chapter.json";
                                if structured {
                                    for key in [
                                        "body",
                                        "explanation",
                                        "goal",
                                        "text",
                                        "content",
                                        "description",
                                        "summary",
                                    ] {
                                        if let Some(text) = value.get(key).and_then(|v| v.as_str())
                                        {
                                            strings.push(text.to_string());
                                        }
                                    }
                                } else {
                                    collect_strings(&value, &mut strings);
                                }

                                strings.join("\n")
                            } else {
                                continue;
                            }
                        }
                        Err(_) => continue,
                    }
                } else {
                    text
                };
                if ext == "md" {
                    if let Some(heading) = body.lines().find_map(|l| l.strip_prefix("# ")) {
                        title = heading.chars().take(160).collect();
                    }
                }
                result.push((relative, title, body));
            }
        }
        if result.len() > 10000 {
            return Err(AppError::new(
                "index_limit",
                "This class has too many text files to index at once.",
            ));
        }
    }
    Ok(())
}
fn collect_strings(value: &serde_json::Value, result: &mut Vec<String>) {
    match value {
        serde_json::Value::String(s) => result.push(s.clone()),
        serde_json::Value::Array(values) => {
            for v in values {
                collect_strings(v, result)
            }
        }
        serde_json::Value::Object(values) => {
            for (key, v) in values {
                if ![
                    "id",
                    "revisionId",
                    "writerDeviceId",
                    "schemaVersion",
                    "parentRevisionIds",
                    "createdAt",
                    "updatedAt",
                    "sourceId",
                    "classId",
                    "chapterId",
                    "sourceHash",
                    "sha256",
                    "relativePath",
                    "originalPath",
                    "label",
                    "citations",
                ]
                .contains(&key.as_str())
                {
                    collect_strings(v, result)
                }
            }
        }
        _ => {}
    }
}
fn index_sources(path: &Path, root: &Path) -> Result<()> {
    let mut documents = vec![];
    sources(root, "", &mut documents)?;
    let mut connection = Connection::open(path).map_err(index_error)?;
    let transaction = connection.transaction().map_err(index_error)?;
    let mut seen = std::collections::HashSet::new();
    for (relative, title, body) in documents {
        seen.insert(relative.clone());
        let hash = format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&(&title, &body))?)
        );
        let old: Option<String> = transaction
            .query_row(
                "SELECT content_hash FROM indexed_files WHERE relative_path=?1",
                [&relative],
                |r| r.get(0),
            )
            .optional()
            .map_err(index_error)?;
        if old.as_deref() == Some(&hash) {
            continue;
        }
        transaction
            .execute("DELETE FROM content_fts WHERE record_id=?1", [&relative])
            .map_err(index_error)?;
        transaction
            .execute(
                "INSERT INTO content_fts VALUES (?1,?2,?3)",
                params![relative, title, body],
            )
            .map_err(index_error)?;
        transaction
            .execute(
                "INSERT OR REPLACE INTO indexed_files VALUES (?1,?1,?2,1,?3,'indexed')",
                params![relative, hash, chrono::Utc::now().to_rfc3339()],
            )
            .map_err(index_error)?;
    }
    let old: Vec<String> = {
        let mut statement = transaction
            .prepare("SELECT relative_path FROM indexed_files WHERE relative_path != 'class.json'")
            .map_err(index_error)?;
        let rows = statement.query_map([], |r| r.get(0)).map_err(index_error)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(index_error)?
    };
    for relative in old {
        if !seen.contains(&relative) {
            transaction
                .execute("DELETE FROM content_fts WHERE record_id=?1", [&relative])
                .map_err(index_error)?;
            transaction
                .execute(
                    "DELETE FROM indexed_files WHERE relative_path=?1",
                    [&relative],
                )
                .map_err(index_error)?;
        }
    }
    transaction.commit().map_err(index_error)
}
pub fn search(
    cache: &Path,
    class: &crate::vault::ClassSummary,
    query: &str,
) -> Result<Vec<SearchHit>> {
    let connection = Connection::open(cache.join(format!("indexes/{}/search.sqlite", class.id)))
        .map_err(index_error)?;
    let query = query
        .split_whitespace()
        .take(20)
        .map(|s| format!("\"{}\"*", s.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(" AND ");
    if query.is_empty() {
        return Ok(vec![]);
    }
    let mut statement=connection.prepare("SELECT record_id,title,snippet(content_fts,2,'','',' … ',28) FROM content_fts WHERE content_fts MATCH ?1 ORDER BY bm25(content_fts) LIMIT 20").map_err(index_error)?;
    let rows = statement
        .query_map([query], |row| {
            let source: String = row.get(0)?;
            let relative = if source == class.id.to_string() {
                "class.json".to_string()
            } else {
                source
            };
            let session_id = relative
                .strip_prefix("sessions/")
                .map(|s| s.strip_prefix("notes/").unwrap_or(s))
                .and_then(|s| s.strip_suffix(".json"))
                .and_then(|s| uuid::Uuid::parse_str(s).ok());
            Ok(SearchHit {
                class_id: class.id,
                class_title: class.title.clone(),
                semester_id: class.semester_id,
                relative_path: relative,
                title: row.get(1)?,
                snippet: row.get(2)?,
                session_id,
            })
        })
        .map_err(index_error)?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(index_error)
}
