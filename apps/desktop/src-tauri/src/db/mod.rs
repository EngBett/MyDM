//! SQLite persistence (sqlx). Runtime-checked queries so no DATABASE_URL is needed to build.

use std::{path::Path, str::FromStr};

use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteRow},
    Row, SqlitePool,
};

use crate::{
    error::{Error, Result},
    model::{Category, Download, MediaKind, Segment, Status},
    queue::{Queue, Schedule},
    settings::Settings,
    util::now_ms,
};

#[derive(Clone)]
pub struct Db {
    pool: SqlitePool,
}

fn i(v: u64) -> i64 {
    v.min(i64::MAX as u64) as i64
}
fn u(v: i64) -> u64 {
    v.max(0) as u64
}

impl Db {
    pub async fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let opts = SqliteConnectOptions::from_str(&format!("sqlite://{}", path.display()))
            .map_err(Error::Db)?
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new().max_connections(4).connect_with(opts).await?;
        sqlx::migrate!("./migrations").run(&pool).await?;
        Ok(Self { pool })
    }

    /// Mark anything that was mid-flight when the app last exited as paused.
    pub async fn recover_interrupted(&self) -> Result<u64> {
        let r = sqlx::query(
            "UPDATE downloads SET status = 'paused' WHERE status IN ('probing','downloading','merging')",
        )
        .execute(&self.pool)
        .await?;
        Ok(r.rows_affected())
    }

    // ---------- downloads ----------

    pub async fn insert_download(&self, d: &Download) -> Result<()> {
        sqlx::query(
            "INSERT INTO downloads (id,url,final_url,file_name,save_dir,size,bytes_done,status,category,kind,resumable,
             etag,last_modified,mime,connections,queue_id,speed_limit,error,page_url,format_id,sha256,retries,had_headers,
             created_at,completed_at) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
        )
        .bind(&d.id)
        .bind(&d.url)
        .bind(&d.final_url)
        .bind(&d.file_name)
        .bind(&d.save_dir)
        .bind(d.size.map(i))
        .bind(i(d.bytes_done))
        .bind(d.status.as_str())
        .bind(d.category.as_str())
        .bind(d.kind.as_str())
        .bind(d.resumable)
        .bind(&d.etag)
        .bind(&d.last_modified)
        .bind(&d.mime)
        .bind(d.connections as i64)
        .bind(&d.queue_id)
        .bind(d.speed_limit.map(i))
        .bind(&d.error)
        .bind(&d.page_url)
        .bind(&d.format_id)
        .bind(&d.sha256)
        .bind(d.retries as i64)
        .bind(d.had_headers)
        .bind(d.created_at)
        .bind(d.completed_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn update_download(&self, d: &Download) -> Result<()> {
        sqlx::query(
            "UPDATE downloads SET url=?,final_url=?,file_name=?,save_dir=?,size=?,bytes_done=?,status=?,category=?,kind=?,
             resumable=?,etag=?,last_modified=?,mime=?,connections=?,queue_id=?,speed_limit=?,error=?,page_url=?,format_id=?,
             sha256=?,retries=?,had_headers=?,completed_at=? WHERE id=?",
        )
        .bind(&d.url)
        .bind(&d.final_url)
        .bind(&d.file_name)
        .bind(&d.save_dir)
        .bind(d.size.map(i))
        .bind(i(d.bytes_done))
        .bind(d.status.as_str())
        .bind(d.category.as_str())
        .bind(d.kind.as_str())
        .bind(d.resumable)
        .bind(&d.etag)
        .bind(&d.last_modified)
        .bind(&d.mime)
        .bind(d.connections as i64)
        .bind(&d.queue_id)
        .bind(d.speed_limit.map(i))
        .bind(&d.error)
        .bind(&d.page_url)
        .bind(&d.format_id)
        .bind(&d.sha256)
        .bind(d.retries as i64)
        .bind(d.had_headers)
        .bind(d.completed_at)
        .bind(&d.id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_download(&self, id: &str) -> Result<Download> {
        let row = sqlx::query("SELECT * FROM downloads WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| Error::NotFound(format!("download {id}")))?;
        Ok(row_to_download(&row))
    }

    pub async fn list_downloads(&self) -> Result<Vec<Download>> {
        let rows = sqlx::query("SELECT * FROM downloads ORDER BY created_at DESC").fetch_all(&self.pool).await?;
        Ok(rows.iter().map(row_to_download).collect())
    }

    pub async fn delete_download(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM downloads WHERE id = ?").bind(id).execute(&self.pool).await?;
        Ok(())
    }

    // ---------- segments ----------

    pub async fn save_segments(&self, id: &str, segs: &[Segment]) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM segments WHERE download_id = ?").bind(id).execute(&mut *tx).await?;
        for (idx, s) in segs.iter().enumerate() {
            sqlx::query("INSERT INTO segments (download_id, idx, start, end_incl, done) VALUES (?,?,?,?,?)")
                .bind(id)
                .bind(idx as i64)
                .bind(i(s.start))
                .bind(i(s.end))
                .bind(i(s.done))
                .execute(&mut *tx)
                .await?;
        }
        let total: u64 = segs.iter().map(|s| s.done.min(s.len())).sum();
        sqlx::query("UPDATE downloads SET bytes_done = ? WHERE id = ?").bind(i(total)).bind(id).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn load_segments(&self, id: &str) -> Result<Vec<Segment>> {
        let rows = sqlx::query("SELECT start, end_incl, done FROM segments WHERE download_id = ? ORDER BY idx")
            .bind(id)
            .fetch_all(&self.pool)
            .await?;
        Ok(rows
            .iter()
            .map(|r| Segment { start: u(r.get(0)), end: u(r.get(1)), done: u(r.get(2)) })
            .collect())
    }

    pub async fn clear_segments(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM segments WHERE download_id = ?").bind(id).execute(&self.pool).await?;
        Ok(())
    }

    // ---------- settings ----------

    pub async fn load_settings(&self) -> Result<Settings> {
        let v: Option<String> = sqlx::query_scalar("SELECT value FROM settings WHERE key = 'app'")
            .fetch_optional(&self.pool)
            .await?;
        Ok(v.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
    }

    pub async fn save_settings(&self, s: &Settings) -> Result<()> {
        self.put_kv("app", &serde_json::to_string(s).map_err(|e| Error::Other(e.to_string()))?).await
    }

    pub async fn get_kv(&self, key: &str) -> Result<Option<String>> {
        Ok(sqlx::query_scalar("SELECT value FROM settings WHERE key = ?").bind(key).fetch_optional(&self.pool).await?)
    }

    pub async fn put_kv(&self, key: &str, value: &str) -> Result<()> {
        sqlx::query("INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value")
            .bind(key)
            .bind(value)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // ---------- history ----------

    pub async fn add_history(&self, download_id: Option<&str>, event: &str, detail: Option<&str>) -> Result<()> {
        sqlx::query("INSERT INTO history (download_id, event, detail, at) VALUES (?,?,?,?)")
            .bind(download_id)
            .bind(event)
            .bind(detail)
            .bind(now_ms())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // ---------- queues ----------

    pub async fn list_queues(&self) -> Result<Vec<Queue>> {
        let rows = sqlx::query("SELECT id,name,max_concurrent,schedule,running,position FROM queues ORDER BY position, name")
            .fetch_all(&self.pool)
            .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let id: String = r.get(0);
            let items: Vec<String> =
                sqlx::query_scalar("SELECT download_id FROM queue_items WHERE queue_id = ? ORDER BY position")
                    .bind(&id)
                    .fetch_all(&self.pool)
                    .await?;
            let schedule: Schedule = serde_json::from_str(r.get::<String, _>(3).as_str()).unwrap_or_default();
            out.push(Queue {
                id,
                name: r.get(1),
                max_concurrent: r.get::<i64, _>(2).clamp(1, 32) as u32,
                schedule,
                running: r.get(4),
                position: r.get::<i64, _>(5) as u32,
                items,
            });
        }
        Ok(out)
    }

    pub async fn upsert_queue(&self, q: &Queue) -> Result<()> {
        sqlx::query(
            "INSERT INTO queues (id,name,max_concurrent,schedule,running,position) VALUES (?,?,?,?,?,?)
             ON CONFLICT(id) DO UPDATE SET name=excluded.name, max_concurrent=excluded.max_concurrent,
             schedule=excluded.schedule, running=excluded.running, position=excluded.position",
        )
        .bind(&q.id)
        .bind(&q.name)
        .bind(q.max_concurrent as i64)
        .bind(serde_json::to_string(&q.schedule).unwrap_or_else(|_| "{}".into()))
        .bind(q.running)
        .bind(q.position as i64)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn set_queue_running(&self, id: &str, running: bool) -> Result<()> {
        sqlx::query("UPDATE queues SET running = ? WHERE id = ?").bind(running).bind(id).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn delete_queue(&self, id: &str) -> Result<()> {
        if id == "main" {
            return Err(Error::Invalid("the main queue can't be deleted".into()));
        }
        let mut tx = self.pool.begin().await?;
        // Move items back to the main queue.
        let items: Vec<String> = sqlx::query_scalar("SELECT download_id FROM queue_items WHERE queue_id = ? ORDER BY position")
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM queues WHERE id = ?").bind(id).execute(&mut *tx).await?;
        tx.commit().await?;
        for d in items {
            self.set_download_queue(&d, Some("main")).await?;
        }
        Ok(())
    }

    /// Put a download at the end of a queue (removing it from any other queue).
    pub async fn set_download_queue(&self, download_id: &str, queue_id: Option<&str>) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM queue_items WHERE download_id = ?").bind(download_id).execute(&mut *tx).await?;
        if let Some(q) = queue_id {
            let pos: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(position) + 1, 0) FROM queue_items WHERE queue_id = ?")
                .bind(q)
                .fetch_one(&mut *tx)
                .await?;
            sqlx::query("INSERT INTO queue_items (queue_id, download_id, position) VALUES (?,?,?)")
                .bind(q)
                .bind(download_id)
                .bind(pos)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query("UPDATE downloads SET queue_id = ? WHERE id = ?").bind(queue_id).bind(download_id).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn reorder_queue(&self, queue_id: &str, ordered: &[String]) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        for (pos, d) in ordered.iter().enumerate() {
            sqlx::query("UPDATE queue_items SET position = ? WHERE queue_id = ? AND download_id = ?")
                .bind(pos as i64)
                .bind(queue_id)
                .bind(d)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

fn row_to_download(r: &SqliteRow) -> Download {
    Download {
        id: r.get("id"),
        url: r.get("url"),
        final_url: r.get("final_url"),
        file_name: r.get("file_name"),
        save_dir: r.get("save_dir"),
        size: r.get::<Option<i64>, _>("size").map(u),
        bytes_done: u(r.get("bytes_done")),
        status: Status::parse(r.get::<String, _>("status").as_str()),
        category: Category::parse(r.get::<String, _>("category").as_str()),
        kind: MediaKind::parse(r.get::<String, _>("kind").as_str()),
        resumable: r.get("resumable"),
        etag: r.get("etag"),
        last_modified: r.get("last_modified"),
        mime: r.get("mime"),
        connections: r.get::<i64, _>("connections").clamp(1, 32) as u32,
        queue_id: r.get("queue_id"),
        speed_limit: r.get::<Option<i64>, _>("speed_limit").map(u),
        error: r.get("error"),
        page_url: r.get("page_url"),
        format_id: r.get("format_id"),
        sha256: r.get("sha256"),
        retries: r.get::<i64, _>("retries").max(0) as u32,
        had_headers: r.get("had_headers"),
        created_at: r.get("created_at"),
        completed_at: r.get("completed_at"),
    }
}
