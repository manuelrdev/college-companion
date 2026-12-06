use super::types::{Provider, Spend, Tier, Usage};
use crate::error::{AppError, Result};
use rusqlite::{params, Connection};
use std::path::Path;
use uuid::Uuid;
pub struct Ledger(Connection);
fn ledger_error(_: rusqlite::Error) -> AppError {
    AppError::new("usage_unavailable","The local usage ledger is unavailable. No new paid request was started; your conversation is preserved.")
}
impl Ledger {
    pub fn open(support: &Path) -> Result<Self> {
        let db = Connection::open(support.join("usage.sqlite")).map_err(ledger_error)?;
        db.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE IF NOT EXISTS operations (id TEXT PRIMARY KEY,request_id TEXT NOT NULL,class_id TEXT NOT NULL,session_id TEXT NOT NULL,tier TEXT NOT NULL,provider TEXT NOT NULL,model TEXT NOT NULL,status TEXT NOT NULL,input_tokens INTEGER,output_tokens INTEGER,cached_input_tokens INTEGER NOT NULL DEFAULT 0,cache_write_tokens INTEGER NOT NULL DEFAULT 0,reasoning_tokens INTEGER NOT NULL DEFAULT 0,estimated_usd REAL,pricing_version TEXT NOT NULL,created_at TEXT NOT NULL); CREATE INDEX IF NOT EXISTS operations_class ON operations(class_id);").map_err(ledger_error)?;
        db.execute(
            "UPDATE operations SET status='interrupted' WHERE status='pending'",
            [],
        )
        .map_err(ledger_error)?;
        Ok(Self(db))
    }
    #[allow(clippy::too_many_arguments)]
    pub fn begin(
        &self,
        id: Uuid,
        request: Uuid,
        class: Uuid,
        session: Uuid,
        tier: Tier,
        provider: Provider,
        model: &str,
        pricing: &str,
    ) -> Result<()> {
        self.0.execute("INSERT INTO operations (id,request_id,class_id,session_id,tier,provider,model,status,pricing_version,created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,'pending',?8,?9)",params![id.to_string(),request.to_string(),class.to_string(),session.to_string(),tier.id(),provider.id(),model,pricing,chrono::Utc::now().to_rfc3339()]).map_err(ledger_error)?;
        Ok(())
    }
    pub fn has_request(&self, request: Uuid) -> Result<bool> {
        self.0
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM operations WHERE request_id=?1)",
                [request.to_string()],
                |row| row.get(0),
            )
            .map_err(ledger_error)
    }
    pub fn finish(&self, id: Uuid, status: &str, usage: &Usage, cost: Option<f64>) -> Result<()> {
        let convert = |v: u64| {
            i64::try_from(v).map_err(|_| {
                AppError::new(
                    "invalid_usage",
                    "Provider usage exceeded the supported accounting range.",
                )
            })
        };
        let input = usage.input_tokens.map(convert).transpose()?;
        let output = usage.output_tokens.map(convert).transpose()?;
        self.0.execute("UPDATE operations SET status=?2,input_tokens=?3,output_tokens=?4,cached_input_tokens=?5,cache_write_tokens=?6,reasoning_tokens=?7,estimated_usd=?8 WHERE id=?1",params![id.to_string(),status,input,output,convert(usage.cached_input_tokens)?,convert(usage.cache_write_tokens)?,convert(usage.reasoning_tokens)?,cost]).map_err(ledger_error)?;
        Ok(())
    }
    pub fn spend(&self, class: Uuid, session: Option<Uuid>) -> Result<Spend> {
        self.0.query_row("SELECT coalesce(sum(estimated_usd),0),coalesce(sum(CASE WHEN estimated_usd IS NULL THEN 1 ELSE 0 END),0),count(*),coalesce(sum(input_tokens),0),coalesce(sum(output_tokens),0) FROM operations WHERE class_id=?1 AND (?2 IS NULL OR session_id=?2)",params![class.to_string(),session.map(|id|id.to_string())],|row|Ok(Spend{known_estimated_usd:row.get(0)?,unknown_cost_operations:row.get::<_,i64>(1)?.max(0) as u64,operation_count:row.get::<_,i64>(2)?.max(0) as u64,input_tokens:row.get::<_,i64>(3)?.max(0) as u64,output_tokens:row.get::<_,i64>(4)?.max(0) as u64})).map_err(ledger_error)
    }
}
