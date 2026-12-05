use crate::{
    error::{AppError, Result},
    records::ClassRecord,
};
use rusqlite::{params, Connection};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

pub fn initialize(cache: &Path, class: &ClassRecord) -> Result<()> {
    let dir = cache.join("indexes").join(class.id.to_string());
    fs::create_dir_all(&dir)?;
    let path = dir.join("search.sqlite");
    let hash = format!("{:x}", Sha256::digest(serde_json::to_vec(class)?));
    match initialize_db(&path, class, &hash) {
        Ok(()) => Ok(()),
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
            initialize_db(&path, class, &hash).map_err(index_error)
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
