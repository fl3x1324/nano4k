//! Generation history in SQLite.

use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::error::AppResult;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub id: String,
    /// RFC 3339 UTC timestamp.
    pub created_at: String,
    pub prompt: String,
    pub model: String,
    pub aspect_ratio: Option<String>,
    pub image_size: Option<String>,
    pub file_path: String,
    pub thumb_path: Option<String>,
    pub width: u32,
    pub height: u32,
    pub mime_type: String,
    pub bytes: u64,
    pub cost_usd: Option<f64>,
    pub model_text: Option<String>,
    pub reference_paths: Vec<String>,
    pub duration_ms: u64,
}

pub struct HistoryRepo {
    conn: Connection,
}

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS generations (
    id TEXT PRIMARY KEY,
    created_at TEXT NOT NULL,
    prompt TEXT NOT NULL,
    model TEXT NOT NULL,
    aspect_ratio TEXT,
    image_size TEXT,
    file_path TEXT NOT NULL,
    thumb_path TEXT,
    width INTEGER NOT NULL,
    height INTEGER NOT NULL,
    mime_type TEXT NOT NULL,
    bytes INTEGER NOT NULL,
    cost_usd REAL,
    model_text TEXT,
    reference_paths TEXT NOT NULL DEFAULT '[]',
    duration_ms INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_generations_created ON generations(created_at DESC);
"#;

impl HistoryRepo {
    pub fn open(path: &Path) -> AppResult<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        Self::init(Connection::open(path)?)
    }

    pub fn in_memory() -> AppResult<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> AppResult<Self> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn })
    }

    pub fn insert(&self, it: &HistoryItem) -> AppResult<()> {
        self.conn.execute(
            "INSERT INTO generations (id, created_at, prompt, model, aspect_ratio, image_size,
               file_path, thumb_path, width, height, mime_type, bytes, cost_usd, model_text,
               reference_paths, duration_ms)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16)",
            params![
                it.id,
                it.created_at,
                it.prompt,
                it.model,
                it.aspect_ratio,
                it.image_size,
                it.file_path,
                it.thumb_path,
                it.width,
                it.height,
                it.mime_type,
                it.bytes as i64,
                it.cost_usd,
                it.model_text,
                serde_json::to_string(&it.reference_paths).unwrap_or_else(|_| "[]".into()),
                it.duration_ms as i64,
            ],
        )?;
        Ok(())
    }

    /// Newest first. `query` filters on prompt text (case-insensitive).
    pub fn list(
        &self,
        limit: u32,
        offset: u32,
        query: Option<&str>,
    ) -> AppResult<Vec<HistoryItem>> {
        let pattern = query
            .map(str::trim)
            .filter(|q| !q.is_empty())
            .map(|q| format!("%{}%", q.replace('%', "\\%").replace('_', "\\_")));
        let mut stmt = self.conn.prepare(
            "SELECT * FROM generations
             WHERE (?1 IS NULL OR prompt LIKE ?1 ESCAPE '\\')
             ORDER BY created_at DESC LIMIT ?2 OFFSET ?3",
        )?;
        let rows = stmt.query_map(params![pattern, limit, offset], row_to_item)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn get(&self, id: &str) -> AppResult<Option<HistoryItem>> {
        Ok(self
            .conn
            .query_row("SELECT * FROM generations WHERE id = ?1", [id], row_to_item)
            .optional()?)
    }

    pub fn delete(&self, id: &str) -> AppResult<bool> {
        Ok(self
            .conn
            .execute("DELETE FROM generations WHERE id = ?1", [id])?
            > 0)
    }

    pub fn total_cost(&self) -> AppResult<f64> {
        Ok(self.conn.query_row(
            "SELECT COALESCE(SUM(cost_usd), 0) FROM generations",
            [],
            |r| r.get(0),
        )?)
    }
}

fn row_to_item(r: &Row) -> rusqlite::Result<HistoryItem> {
    let refs: String = r.get("reference_paths")?;
    Ok(HistoryItem {
        id: r.get("id")?,
        created_at: r.get("created_at")?,
        prompt: r.get("prompt")?,
        model: r.get("model")?,
        aspect_ratio: r.get("aspect_ratio")?,
        image_size: r.get("image_size")?,
        file_path: r.get("file_path")?,
        thumb_path: r.get("thumb_path")?,
        width: r.get("width")?,
        height: r.get("height")?,
        mime_type: r.get("mime_type")?,
        bytes: r.get::<_, i64>("bytes")? as u64,
        cost_usd: r.get("cost_usd")?,
        model_text: r.get("model_text")?,
        reference_paths: serde_json::from_str(&refs).unwrap_or_default(),
        duration_ms: r.get::<_, i64>("duration_ms")? as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn item(id: &str, created: &str, prompt: &str) -> HistoryItem {
        HistoryItem {
            id: id.into(),
            created_at: created.into(),
            prompt: prompt.into(),
            model: "gemini-3-pro-image".into(),
            aspect_ratio: Some("16:9".into()),
            image_size: Some("4K".into()),
            file_path: format!("/tmp/{id}.png"),
            thumb_path: None,
            width: 5504,
            height: 3072,
            mime_type: "image/png".into(),
            bytes: 12_000_000,
            cost_usd: Some(0.24),
            model_text: None,
            reference_paths: vec!["/a.png".into()],
            duration_ms: 42_000,
        }
    }

    #[test]
    fn roundtrip_and_order() {
        let repo = HistoryRepo::in_memory().unwrap();
        repo.insert(&item("a", "2026-12-01T10:00:00Z", "old cat"))
            .unwrap();
        repo.insert(&item("b", "2026-12-02T10:00:00Z", "new dog"))
            .unwrap();
        let all = repo.list(50, 0, None).unwrap();
        assert_eq!(
            all.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(),
            ["b", "a"]
        );
        assert_eq!(all[1], item("a", "2026-12-01T10:00:00Z", "old cat"));
        assert_eq!(repo.get("a").unwrap().unwrap().prompt, "old cat");
        assert!(repo.get("zzz").unwrap().is_none());
    }

    #[test]
    fn search_paging_delete_and_cost() {
        let repo = HistoryRepo::in_memory().unwrap();
        for i in 0..5 {
            repo.insert(&item(
                &i.to_string(),
                &format!("2026-12-0{}T00:00:00Z", i + 1),
                &format!("prompt {i} 100%"),
            ))
            .unwrap();
        }
        assert_eq!(repo.list(2, 0, None).unwrap().len(), 2);
        assert_eq!(repo.list(10, 4, None).unwrap().len(), 1);
        assert_eq!(repo.list(10, 0, Some("PROMPT 3")).unwrap().len(), 1);
        assert_eq!(repo.list(10, 0, Some("100%")).unwrap().len(), 5);
        assert!(repo.delete("3").unwrap());
        assert!(!repo.delete("3").unwrap());
        assert!((repo.total_cost().unwrap() - 0.96).abs() < 1e-9);
    }

    #[test]
    fn file_backed_persists() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("sub/history.sqlite");
        HistoryRepo::open(&p)
            .unwrap()
            .insert(&item("x", "2026-12-01T00:00:00Z", "p"))
            .unwrap();
        assert_eq!(
            HistoryRepo::open(&p)
                .unwrap()
                .list(10, 0, None)
                .unwrap()
                .len(),
            1
        );
    }
}
