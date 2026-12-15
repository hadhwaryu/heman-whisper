use anyhow::{anyhow, Result};
use chrono::{DateTime, Local, Utc};
use log::{debug, error, info, warn};
use rusqlite::{params, Connection, OptionalExtension};
use rusqlite_migration::{MigrationDefinitionError, Migrations, M};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::fs;
use std::path::PathBuf;
use tauri::AppHandle;
use tauri_specta::Event;

use crate::language_detection::{LanguageDecision, LanguageSource};

/// Database migrations for transcription history.
/// Each migration is applied in order. The library tracks which migrations
/// have been applied using SQLite's user_version pragma.
///
/// Note: For users upgrading from tauri-plugin-sql, migrate_from_tauri_plugin_sql()
/// converts the old _sqlx_migrations table tracking to the user_version pragma,
/// ensuring migrations don't re-run on existing databases.
static MIGRATIONS: &[M] = &[
    M::up(
        "CREATE TABLE IF NOT EXISTS transcription_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            file_name TEXT NOT NULL,
            timestamp INTEGER NOT NULL,
            saved BOOLEAN NOT NULL DEFAULT 0,
            title TEXT NOT NULL,
            transcription_text TEXT NOT NULL
        );",
    ),
    M::up("ALTER TABLE transcription_history ADD COLUMN post_processed_text TEXT;"),
    M::up("ALTER TABLE transcription_history ADD COLUMN post_process_prompt TEXT;"),
    M::up("ALTER TABLE transcription_history ADD COLUMN post_process_requested BOOLEAN NOT NULL DEFAULT 0;"),
];

/// Nullable columns added outside [`MIGRATIONS`]; see
/// [`HistoryManager::apply_migrations`].
const ADDED_COLUMNS: &[&str] = &["source_name", "language", "language_source"];

/// Every column a [`HistoryEntry`] is read from.
const ENTRY_COLUMNS: &str = "id, file_name, timestamp, saved, title, transcription_text, \
    post_processed_text, post_process_prompt, post_process_requested, source_name, language, \
    language_source";

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct PaginatedHistory {
    pub entries: Vec<HistoryEntry>,
    pub has_more: bool,
    pub cleanup_pending: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type, tauri_specta::Event)]
#[serde(tag = "action")]
pub enum HistoryUpdatePayload {
    #[serde(rename = "added")]
    Added { entry: HistoryEntry },
    #[serde(rename = "updated")]
    Updated { entry: HistoryEntry },
    #[serde(rename = "cleanup_pending")]
    CleanupPending,
    #[serde(rename = "deleted")]
    Deleted { id: i64, cleanup_pending: bool },
    #[serde(rename = "toggled")]
    Toggled { id: i64 },
}

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct HistoryEntry {
    pub id: i64,
    pub file_name: String,
    pub timestamp: i64,
    pub saved: bool,
    pub title: String,
    pub transcription_text: String,
    pub post_processed_text: Option<String>,
    pub post_process_prompt: Option<String>,
    pub post_process_requested: bool,
    /// The name of the file this entry was transcribed from; `None` for a
    /// dictation.
    pub source_name: Option<String>,
    /// The language it was transcribed in, when known.
    pub language: Option<String>,
    /// How that language was chosen; `None` before it was recorded.
    pub language_source: Option<LanguageSource>,
}

// SQLite alone cannot serialize marker removal and UI notifications after commit.
#[derive(Default)]
struct RecordingLifecycle(std::sync::Mutex<()>);

impl RecordingLifecycle {
    fn run<T>(&self, operation: impl FnOnce() -> Result<T>) -> Result<T> {
        let _guard = self
            .0
            .lock()
            .map_err(|_| anyhow!("Recording lifecycle unavailable"))?;
        operation()
    }
}

pub struct HistoryManager {
    lifecycle: RecordingLifecycle,
    app_handle: AppHandle,
    recordings_dir: PathBuf,
    db_path: PathBuf,
    cleanup_pending: std::sync::atomic::AtomicBool,
}

/// A transcription's language as its two columns.
fn split_language(language: Option<LanguageDecision>) -> (Option<String>, Option<LanguageSource>) {
    match language {
        Some(decision) => (decision.language, Some(decision.source)),
        None => (None, None),
    }
}

pub(crate) fn verify_recordings_dir(dir: &std::path::Path) -> Result<()> {
    anyhow::ensure!(
        dir.symlink_metadata()?.is_dir(),
        "Invalid recordings directory"
    );
    Ok(())
}

// Bind the intent to the original file even while the encoder is still writing.
fn recording_identity(path: &std::path::Path) -> Result<String> {
    verify_recordings_dir(path.parent().ok_or_else(|| anyhow!("Invalid path"))?)?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| local_audio_name(n))
        .ok_or_else(|| anyhow!("Invalid recording name"))?;
    let meta = path.symlink_metadata()?;
    anyhow::ensure!(meta.is_file(), "Unexpected recording type");
    let birth = meta
        .created()?
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    #[cfg(unix)]
    let identity = {
        use std::os::unix::fs::MetadataExt;
        format!("{}:{}", meta.dev(), meta.ino())
    };
    #[cfg(not(unix))]
    let identity = "created";
    Ok(format!(
        "WhisperPace recording v2:{identity}:{birth}:{name}"
    ))
}

pub(crate) fn track_pending(path: &std::path::Path) -> Result<()> {
    use std::io::Write;
    let identity = recording_identity(path)?;
    let mut marker = fs::File::create_new(path.with_extension("wav.pending"))?;
    marker.write_all(identity.as_bytes())?;
    marker.sync_all()?;
    Ok(())
}

pub(crate) fn discard_pending(path: &std::path::Path) -> Result<()> {
    let identity = recording_identity(path)?;
    let marker = path.with_extension("wav.pending");
    let meta = marker.symlink_metadata()?;
    anyhow::ensure!(
        meta.is_file()
            && meta.len() == identity.len() as u64
            && fs::read(&marker)? == identity.as_bytes(),
        "Recording identity changed"
    );
    fs::remove_file(path)?;
    fs::remove_file(marker)?;
    Ok(())
}

const RETENTION_SQL: &str = "SELECT id, file_name FROM transcription_history
    WHERE saved = 0 AND source_name IS NULL AND timestamp < ?1
    ORDER BY timestamp DESC, id DESC LIMIT -1 OFFSET ?2";

fn local_audio_name(name: &str) -> bool {
    !name.is_empty()
        && name.ends_with(".wav")
        && !name.starts_with('.')
        && std::path::Path::new(name)
            .file_name()
            .and_then(|v| v.to_str())
            == Some(name)
}

impl HistoryManager {
    pub fn new(app_handle: &AppHandle) -> Result<Self> {
        // Create recordings directory in app data dir
        let app_data_dir = crate::portable::app_data_dir(app_handle)?;
        let recordings_dir = app_data_dir.join("recordings");
        let db_path = app_data_dir.join("history.db");

        // Ensure recordings directory exists
        if !recordings_dir.exists() {
            fs::create_dir_all(&recordings_dir)?;
            debug!("Created recordings directory: {:?}", recordings_dir);
        }

        verify_recordings_dir(&recordings_dir)?;
        let manager = Self {
            lifecycle: RecordingLifecycle::default(),
            app_handle: app_handle.clone(),
            recordings_dir,
            db_path,
            cleanup_pending: false.into(),
        };

        // Initialize database and run migrations synchronously
        manager.init_database()?;
        if manager.reconcile_recordings().is_err() {
            manager.report_cleanup_pending();
            warn!("Some recording cleanup is still pending");
        }

        Ok(manager)
    }

    fn init_database(&self) -> Result<()> {
        info!("Initializing database at {:?}", self.db_path);

        let mut conn = Connection::open(&self.db_path)?;

        // Handle migration from tauri-plugin-sql to rusqlite_migration
        // tauri-plugin-sql used _sqlx_migrations table, rusqlite_migration uses user_version pragma
        self.migrate_from_tauri_plugin_sql(&conn)?;

        // Validate migrations in debug builds
        #[cfg(debug_assertions)]
        Migrations::new(MIGRATIONS.to_vec())
            .validate()
            .expect("Invalid migrations");

        // Get current version before migration
        let version_before: i32 =
            conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
        debug!("Database version before migration: {}", version_before);

        Self::apply_migrations(&mut conn)?;

        // Get version after migration
        let version_after: i32 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;

        if version_after > version_before {
            info!(
                "Database migrated from version {} to {}",
                version_before, version_after
            );
        } else {
            debug!("Database already at latest version {}", version_after);
        }

        Ok(())
    }

    /// Bring the schema up to date. A newer WhisperPace's database opens as is:
    /// migrations only add columns, and every query names its columns.
    fn apply_migrations(conn: &mut Connection) -> Result<()> {
        match Migrations::new(MIGRATIONS.to_vec()).to_latest(conn) {
            Err(rusqlite_migration::Error::MigrationDefinition(
                MigrationDefinitionError::DatabaseTooFarAhead,
            )) => {
                warn!("history.db is from a newer version of WhisperPace; opening it without migrating")
            }
            other => other?,
        }

        // Not a migration: a higher user_version makes released builds refuse
        // the database, while an extra nullable column is invisible to them.
        for column in ADDED_COLUMNS {
            if !Self::has_column(conn, column)? {
                conn.execute(
                    &format!("ALTER TABLE transcription_history ADD COLUMN {column} TEXT"),
                    [],
                )?;
                info!("Added the {column} column to transcription history");
            }
        }

        Ok(())
    }

    fn has_column(conn: &Connection, name: &str) -> Result<bool> {
        Ok(conn.query_row(
            "SELECT COUNT(*) > 0 FROM pragma_table_info('transcription_history') WHERE name = ?1",
            [name],
            |row| row.get(0),
        )?)
    }

    /// Migrate from tauri-plugin-sql's migration tracking to rusqlite_migration's.
    /// tauri-plugin-sql used a _sqlx_migrations table, while rusqlite_migration uses
    /// SQLite's user_version pragma. This function checks if the old system was in use
    /// and sets the user_version accordingly so migrations don't re-run.
    fn migrate_from_tauri_plugin_sql(&self, conn: &Connection) -> Result<()> {
        // Check if the old _sqlx_migrations table exists
        let has_sqlx_migrations: bool = conn
            .query_row(
                "SELECT COUNT(*) > 0 FROM sqlite_master WHERE type='table' AND name='_sqlx_migrations'",
                [],
                |row| row.get(0),
            )
            .unwrap_or(false);

        if !has_sqlx_migrations {
            return Ok(());
        }

        // Check current user_version
        let current_version: i32 =
            conn.pragma_query_value(None, "user_version", |row| row.get(0))?;

        if current_version > 0 {
            // Already migrated to rusqlite_migration system
            return Ok(());
        }

        // Get the highest version from the old migrations table
        let old_version: i32 = conn
            .query_row(
                "SELECT COALESCE(MAX(version), 0) FROM _sqlx_migrations WHERE success = 1",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);

        if old_version > 0 {
            info!(
                "Migrating from tauri-plugin-sql (version {}) to rusqlite_migration",
                old_version
            );

            // Set user_version to match the old migration state
            conn.pragma_update(None, "user_version", old_version)?;

            // Optionally drop the old migrations table (keeping it doesn't hurt)
            // conn.execute("DROP TABLE IF EXISTS _sqlx_migrations", [])?;

            info!(
                "Migration tracking converted: user_version set to {}",
                old_version
            );
        }

        Ok(())
    }

    fn get_connection(&self) -> Result<Connection> {
        Ok(Connection::open(&self.db_path)?)
    }

    fn map_history_entry(row: &rusqlite::Row<'_>) -> rusqlite::Result<HistoryEntry> {
        Ok(HistoryEntry {
            id: row.get("id")?,
            file_name: row.get("file_name")?,
            timestamp: row.get("timestamp")?,
            saved: row.get("saved")?,
            title: row.get("title")?,
            transcription_text: row.get("transcription_text")?,
            post_processed_text: row.get("post_processed_text")?,
            post_process_prompt: row.get("post_process_prompt")?,
            post_process_requested: row.get("post_process_requested")?,
            source_name: row.get("source_name")?,
            language: row.get("language")?,
            language_source: row
                .get::<_, Option<String>>("language_source")?
                .as_deref()
                .and_then(LanguageSource::parse),
        })
    }

    pub fn recordings_dir(&self) -> &std::path::Path {
        &self.recordings_dir
    }

    /// Save a new history entry to the database.
    /// The WAV file should already have been written to the recordings directory.
    pub fn save_entry(
        &self,
        file_name: String,
        transcription_text: String,
        post_process_requested: bool,
        post_processed_text: Option<String>,
        post_process_prompt: Option<String>,
        language: Option<LanguageDecision>,
    ) -> Result<HistoryEntry> {
        let (language, language_source) = split_language(language);
        let entry = self.insert_entry(HistoryEntry {
            id: 0,
            file_name,
            timestamp: Utc::now().timestamp(),
            saved: false,
            title: String::new(),
            transcription_text,
            post_processed_text,
            post_process_prompt,
            post_process_requested,
            source_name: None,
            language,
            language_source,
        })?;

        // The insert committed. Reporting an insert failure here would cause
        // the caller to discard audio already referenced by the database.
        if let Err(err) = self.cleanup_old_entries() {
            error!("History retention cleanup failed after insertion: {err}");
        }

        Ok(entry)
    }

    /// Save the entry for a file whose audio is already at `file_name`.
    /// Retention never removes it (only deleting it does); never
    /// post-processed.
    pub fn save_file_entry(&self, file_name: String, source_name: String) -> Result<HistoryEntry> {
        self.insert_entry(HistoryEntry {
            id: 0,
            file_name,
            timestamp: Utc::now().timestamp(),
            saved: false,
            title: String::new(),
            transcription_text: String::new(),
            post_processed_text: None,
            post_process_prompt: None,
            post_process_requested: false,
            source_name: Some(source_name),
            language: None,
            language_source: None,
        })
    }

    /// Insert `entry`, filling in its id and title, and announce it.
    fn insert_entry(&self, entry: HistoryEntry) -> Result<HistoryEntry> {
        self.lifecycle.run(|| self.insert_and_notify(entry))
    }

    fn insert_and_notify(&self, mut entry: HistoryEntry) -> Result<HistoryEntry> {
        entry.title = self.format_timestamp_title(entry.timestamp);

        let conn = self.get_connection()?;
        conn.execute(
            "INSERT INTO transcription_history (
                file_name,
                timestamp,
                saved,
                title,
                transcription_text,
                post_processed_text,
                post_process_prompt,
                post_process_requested,
                source_name,
                language,
                language_source
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                &entry.file_name,
                entry.timestamp,
                entry.saved,
                &entry.title,
                &entry.transcription_text,
                &entry.post_processed_text,
                &entry.post_process_prompt,
                entry.post_process_requested,
                &entry.source_name,
                &entry.language,
                entry.language_source.map(LanguageSource::as_str),
            ],
        )?;
        entry.id = conn.last_insert_rowid();

        if local_audio_name(&entry.file_name) {
            let _ = fs::remove_file(
                self.recordings_dir
                    .join(&entry.file_name)
                    .with_extension("wav.pending"),
            );
        }
        debug!("Saved history entry with id {}", entry.id);

        // Emit typed event for real-time frontend updates
        if let Err(e) = (HistoryUpdatePayload::Added {
            entry: entry.clone(),
        })
        .emit_to(&self.app_handle, "main")
        {
            error!("Failed to emit history-updated event: {}", e);
        }

        Ok(entry)
    }

    /// Update an existing history entry with new transcription results (used by retry).
    pub fn update_transcription(
        &self,
        id: i64,
        transcription_text: String,
        post_processed_text: Option<String>,
        post_process_prompt: Option<String>,
        language: Option<LanguageDecision>,
    ) -> Result<HistoryEntry> {
        let (language, language_source) = split_language(language);
        let conn = self.get_connection()?;
        let updated = conn.execute(
            "UPDATE transcription_history
             SET transcription_text = ?1,
                 post_processed_text = ?2,
                 post_process_prompt = ?3,
                 language = ?4,
                 language_source = ?5
             WHERE id = ?6",
            params![
                transcription_text,
                post_processed_text,
                post_process_prompt,
                language,
                language_source.map(LanguageSource::as_str),
                id
            ],
        )?;

        if updated == 0 {
            return Err(anyhow!("History entry {} not found", id));
        }

        let entry = conn.query_row(
            &format!("SELECT {ENTRY_COLUMNS} FROM transcription_history WHERE id = ?1"),
            params![id],
            Self::map_history_entry,
        )?;

        debug!("Updated transcription for history entry {}", id);

        if let Err(e) = (HistoryUpdatePayload::Updated {
            entry: entry.clone(),
        })
        .emit_to(&self.app_handle, "main")
        {
            error!("Failed to emit history-updated event: {}", e);
        }

        Ok(entry)
    }

    pub fn cleanup_old_entries(&self) -> Result<()> {
        let settings = crate::settings::get_settings(&self.app_handle);
        if settings.history_paused {
            return Ok(());
        }
        let retention_period = settings.recording_retention_period;

        match retention_period {
            crate::settings::RecordingRetentionPeriod::Never => {
                // Don't delete anything
                Ok(())
            }
            crate::settings::RecordingRetentionPeriod::PreserveLimit => {
                // Use the old count-based logic with history_limit
                let limit = settings.history_limit;
                self.cleanup_by_count(limit)
            }
            _ => {
                // Use time-based logic
                self.cleanup_by_time(retention_period)
            }
        }
    }

    fn reconcile_recordings(&self) -> Result<()> {
        let conn = self.get_connection()?;
        let mut failed = false;
        verify_recordings_dir(&self.recordings_dir)?;
        for item in fs::read_dir(&self.recordings_dir)? {
            let marker = item?;
            let filename = marker.file_name();
            let Some(name) = filename.to_str().and_then(|v| v.strip_suffix(".pending")) else {
                continue;
            };
            if !local_audio_name(name) || !marker.file_type()?.is_file() {
                continue;
            }
            if Self::finish_deletion(&self.recordings_dir, &conn, name).is_err() {
                failed = true;
            }
        }
        anyhow::ensure!(!failed, "Recording cleanup pending");
        Ok(())
    }

    fn finish_deletion(dir: &std::path::Path, conn: &Connection, name: &str) -> Result<()> {
        anyhow::ensure!(local_audio_name(name), "Invalid recording name");
        let path = dir.join(name);
        let marker = path.with_extension("wav.pending");
        verify_recordings_dir(dir)?;
        let meta = marker.symlink_metadata()?;
        anyhow::ensure!(
            meta.is_file()
                && meta.len() <= 512
                && fs::read(&marker)?.starts_with(b"WhisperPace recording v2:"),
            "Invalid marker"
        );
        let indexed: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM transcription_history WHERE file_name=?1)",
            [name],
            |row| row.get(0),
        )?;
        // Indexed files are retained. A missing WAV needs only marker cleanup.
        if !indexed {
            match path.symlink_metadata() {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                Ok(_) => return discard_pending(&path),
                Err(error) => return Err(error.into()),
            }
        }
        fs::remove_file(marker)?;
        Ok(())
    }

    pub fn playback_path(&self, entry_id: i64) -> Result<PathBuf> {
        let conn = self.get_connection()?;
        let name: String = conn.query_row(
            "SELECT file_name FROM transcription_history WHERE id=?1",
            [entry_id],
            |row| row.get(0),
        )?;
        anyhow::ensure!(local_audio_name(&name), "Invalid recording name");
        verify_recordings_dir(&self.recordings_dir)?;
        let path = self.recordings_dir.join(name);
        anyhow::ensure!(path.symlink_metadata()?.is_file(), "Invalid recording");
        Ok(path)
    }

    pub(crate) fn report_cleanup_pending(&self) {
        self.cleanup_pending
            .store(true, std::sync::atomic::Ordering::Release);
        let _ = HistoryUpdatePayload::CleanupPending.emit_to(&self.app_handle, "main");
    }

    fn prune(&self, cutoff: i64, keep: usize, explicit: Option<i64>) -> Result<()> {
        self.lifecycle
            .run(|| self.prune_entries(cutoff, keep, explicit))
            .inspect_err(|_| self.report_cleanup_pending())
    }

    fn prune_entries(&self, cutoff: i64, keep: usize, explicit: Option<i64>) -> Result<()> {
        let mut conn = self.get_connection()?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let entries = if let Some(id) = explicit {
            vec![tx.query_row(
                "SELECT id,file_name FROM transcription_history WHERE id=?1",
                [id],
                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
            )?]
        } else {
            let mut stmt = tx.prepare(RETENTION_SQL)?;
            let rows = stmt.query_map(params![cutoff, keep], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        verify_recordings_dir(&self.recordings_dir)?;
        for (id, name) in &entries {
            anyhow::ensure!(local_audio_name(name), "Invalid recording name");
            let path = self.recordings_dir.join(name);
            if !path.with_extension("wav.pending").try_exists()? && path.try_exists()? {
                track_pending(&path)?;
            }
            tx.execute("DELETE FROM transcription_history WHERE id=?1 AND (?2 OR (saved=0 AND source_name IS NULL))",params![id,explicit.is_some()])?;
        }
        tx.commit()?;
        let mut failed = false;
        for (_, name) in &entries {
            if self
                .recordings_dir
                .join(name)
                .with_extension("wav.pending")
                .try_exists()
                .unwrap_or(true)
                && Self::finish_deletion(&self.recordings_dir, &conn, name).is_err()
            {
                failed = true;
            }
        }
        let cleanup_pending = failed
            || self
                .cleanup_pending
                .load(std::sync::atomic::Ordering::Acquire);
        for (id, _) in entries {
            let _ = (HistoryUpdatePayload::Deleted {
                id,
                cleanup_pending,
            })
            .emit_to(&self.app_handle, "main");
        }
        anyhow::ensure!(!failed, "Recording cleanup pending. Restart to retry.");
        Ok(())
    }

    fn cleanup_by_count(&self, limit: usize) -> Result<()> {
        self.prune(i64::MAX, limit, None)
    }

    fn cleanup_by_time(
        &self,
        retention_period: crate::settings::RecordingRetentionPeriod,
    ) -> Result<()> {
        // Calculate cutoff timestamp (current time minus retention period)
        let now = Utc::now().timestamp();
        let cutoff_timestamp = match retention_period {
            crate::settings::RecordingRetentionPeriod::Days3 => now - (3 * 24 * 60 * 60), // 3 days in seconds
            crate::settings::RecordingRetentionPeriod::Weeks2 => now - (2 * 7 * 24 * 60 * 60), // 2 weeks in seconds
            crate::settings::RecordingRetentionPeriod::Months3 => now - (3 * 30 * 24 * 60 * 60), // 3 months in seconds (approximate)
            _ => unreachable!("Should not reach here"),
        };

        self.prune(cutoff_timestamp, 0, None)
    }

    pub async fn get_history_entries(
        &self,
        cursor: Option<i64>,
        limit: Option<usize>,
    ) -> Result<PaginatedHistory> {
        let conn = self.get_connection()?;
        let limit = limit.map(|l| l.min(100));

        let mut entries: Vec<HistoryEntry> = match (cursor, limit) {
            (Some(cursor_id), Some(lim)) => {
                let fetch_count = (lim + 1) as i64;
                let mut stmt = conn.prepare(&format!(
                    "SELECT {ENTRY_COLUMNS}
                     FROM transcription_history
                     WHERE id < ?1
                     ORDER BY id DESC
                     LIMIT ?2"
                ))?;
                let result = stmt
                    .query_map(params![cursor_id, fetch_count], Self::map_history_entry)?
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                result
            }
            (None, Some(lim)) => {
                let fetch_count = (lim + 1) as i64;
                let mut stmt = conn.prepare(&format!(
                    "SELECT {ENTRY_COLUMNS}
                     FROM transcription_history
                     ORDER BY id DESC
                     LIMIT ?1"
                ))?;
                let result = stmt
                    .query_map(params![fetch_count], Self::map_history_entry)?
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                result
            }
            (_, None) => {
                let mut stmt = conn.prepare(&format!(
                    "SELECT {ENTRY_COLUMNS}
                     FROM transcription_history
                     ORDER BY id DESC"
                ))?;
                let result = stmt
                    .query_map([], Self::map_history_entry)?
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                result
            }
        };

        let has_more = limit.is_some_and(|lim| entries.len() > lim);
        if has_more {
            entries.pop();
        }

        Ok(PaginatedHistory {
            entries,
            has_more,
            cleanup_pending: self
                .cleanup_pending
                .load(std::sync::atomic::Ordering::Acquire),
        })
    }

    #[cfg(test)]
    fn get_latest_entry_with_conn(conn: &Connection) -> Result<Option<HistoryEntry>> {
        let mut stmt = conn.prepare(&format!(
            "SELECT {ENTRY_COLUMNS}
             FROM transcription_history
             ORDER BY timestamp DESC
             LIMIT 1"
        ))?;

        let entry = stmt.query_row([], Self::map_history_entry).optional()?;
        Ok(entry)
    }

    /// Get the latest dictation with non-empty transcription text. Files are
    /// left out: a long file's transcript is never the "last transcript".
    pub fn get_latest_completed_entry(&self) -> Result<Option<HistoryEntry>> {
        let conn = self.get_connection()?;
        Self::get_latest_completed_entry_with_conn(&conn)
    }

    fn get_latest_completed_entry_with_conn(conn: &Connection) -> Result<Option<HistoryEntry>> {
        let mut stmt = conn.prepare(&format!(
            "SELECT {ENTRY_COLUMNS}
             FROM transcription_history
             WHERE transcription_text != '' AND source_name IS NULL
             ORDER BY timestamp DESC
             LIMIT 1"
        ))?;

        let entry = stmt.query_row([], Self::map_history_entry).optional()?;
        Ok(entry)
    }

    pub async fn toggle_saved_status(&self, id: i64) -> Result<()> {
        let conn = self.get_connection()?;

        let changed = conn.execute(
            "UPDATE transcription_history SET saved = NOT saved WHERE id=?1",
            [id],
        )?;
        anyhow::ensure!(changed == 1, "History entry no longer exists");

        // Emit history updated event
        if let Err(e) = (HistoryUpdatePayload::Toggled { id }).emit_to(&self.app_handle, "main") {
            error!("Failed to emit history-updated event: {}", e);
        }

        Ok(())
    }

    pub fn get_audio_file_path(&self, file_name: &str) -> PathBuf {
        self.recordings_dir.join(file_name)
    }

    // Recovery runs on the paste worker. Never wait for a busy database
    // or fall back to an unrelated recent recording.
    #[cfg(target_os = "macos")]
    pub(crate) fn recovery_text(&self, id: i64, file_name: &str) -> Result<Option<String>> {
        let conn =
            Connection::open_with_flags(&self.db_path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        conn.busy_timeout(std::time::Duration::ZERO)?;
        Self::recovery_text_with_conn(&conn, id, file_name)
    }

    #[cfg(any(target_os = "macos", test))]
    fn recovery_text_with_conn(
        conn: &Connection,
        id: i64,
        file_name: &str,
    ) -> Result<Option<String>> {
        Ok(conn
            .query_row(
                "SELECT COALESCE(post_processed_text, transcription_text)
             FROM transcription_history
             WHERE id = ?1 AND file_name = ?2 AND source_name IS NULL",
                params![id, file_name],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub async fn get_entry_by_id(&self, id: i64) -> Result<Option<HistoryEntry>> {
        let conn = self.get_connection()?;
        let mut stmt = conn.prepare(&format!(
            "SELECT {ENTRY_COLUMNS}
             FROM transcription_history
             WHERE id = ?1"
        ))?;

        let entry = stmt.query_row([id], Self::map_history_entry).optional()?;

        Ok(entry)
    }

    pub async fn delete_entry(&self, id: i64) -> Result<()> {
        self.prune(0, 0, Some(id))
    }

    fn format_timestamp_title(&self, timestamp: i64) -> String {
        if let Some(utc_datetime) = DateTime::from_timestamp(timestamp, 0) {
            // Convert UTC to local timezone
            let local_datetime = utc_datetime.with_timezone(&Local);
            local_datetime.format("%B %e, %Y - %l:%M%p").to_string()
        } else {
            format!("Recording {}", timestamp)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::{params, Connection};

    fn setup_conn() -> Connection {
        let conn = Connection::open_in_memory().expect("open in-memory db");
        conn.execute_batch(
            "CREATE TABLE transcription_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                file_name TEXT NOT NULL,
                timestamp INTEGER NOT NULL,
                saved BOOLEAN NOT NULL DEFAULT 0,
                title TEXT NOT NULL,
                transcription_text TEXT NOT NULL,
                post_processed_text TEXT,
                post_process_prompt TEXT,
                post_process_requested BOOLEAN NOT NULL DEFAULT 0,
                source_name TEXT,
                language TEXT,
                language_source TEXT
            );",
        )
        .expect("create transcription_history table");
        conn
    }

    fn insert_entry(conn: &Connection, timestamp: i64, text: &str, post_processed: Option<&str>) {
        conn.execute(
            "INSERT INTO transcription_history (
                file_name,
                timestamp,
                saved,
                title,
                transcription_text,
                post_processed_text,
                post_process_prompt,
                post_process_requested
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                format!("whisperpace-{}.wav", timestamp),
                timestamp,
                false,
                format!("Recording {}", timestamp),
                text,
                post_processed,
                Option::<String>::None,
                false,
            ],
        )
        .expect("insert history entry");
    }

    #[test]
    fn pruning_cannot_reuse_a_just_committed_insert_marker() {
        let db = setup_conn();
        let dir = tempfile::tempdir().unwrap();
        let name = "whisperpace-1.wav";
        let path = dir.path().join(name);
        let marker = path.with_extension("wav.pending");
        fs::write(&path, b"fixture").unwrap();
        track_pending(&path).unwrap();
        let lifecycle = RecordingLifecycle::default();
        lifecycle
            .run(|| {
                insert_entry(&db, 1, "synthetic", None);
                // The insert is committed but its marker still exists. A concurrent
                // zero-limit prune must not acquire ownership until Added is sent.
                std::thread::scope(|scope| {
                    scope
                        .spawn(|| assert!(lifecycle.0.try_lock().is_err()))
                        .join()
                        .unwrap();
                });
                fs::remove_file(&marker)?;
                assert!(lifecycle.0.try_lock().is_err());
                Ok(())
            })
            .unwrap();
        lifecycle
            .run(|| {
                track_pending(&path)?;
                db.execute("DELETE FROM transcription_history", [])?;
                HistoryManager::finish_deletion(dir.path(), &db, name)
            })
            .unwrap();
        assert!(!path.exists() && !marker.exists());
    }

    #[test]
    fn restart_preserves_indexed_audio_and_retries_unindexed_deletion() {
        let db = setup_conn();
        let dir = tempfile::tempdir().unwrap();
        insert_entry(&db, 1, "synthetic", None);
        let name = "whisperpace-1.wav";
        let path = dir.path().join(name);
        std::fs::write(&path, b"fixture").unwrap();
        super::track_pending(&path).unwrap();
        super::HistoryManager::finish_deletion(dir.path(), &db, name).unwrap();
        assert!(path.is_file());
        db.execute("DELETE FROM transcription_history", []).unwrap();
        assert!(super::HistoryManager::finish_deletion(dir.path(), &db, name).is_err());
        assert!(path.is_file());
        super::track_pending(&path).unwrap();
        super::HistoryManager::finish_deletion(dir.path(), &db, name).unwrap();
        assert!(!path.exists());
        assert!(!path.with_extension("wav.pending").exists());
    }

    #[test]
    fn restart_rejects_replaced_wav_and_symlink_root() {
        let db = setup_conn();
        let dir = tempfile::tempdir().unwrap();
        let name = "take.wav";
        let path = dir.path().join(name);
        std::fs::write(&path, b"fixture").unwrap();
        super::track_pending(&path).unwrap();
        #[cfg(unix)]
        {
            let link = dir.path().join("link");
            std::os::unix::fs::symlink(dir.path(), &link).unwrap();
            assert!(super::HistoryManager::finish_deletion(&link, &db, name).is_err());
        }
        std::fs::rename(&path, dir.path().join("old")).unwrap();
        std::fs::write(&path, b"replacement").unwrap();
        assert!(super::HistoryManager::finish_deletion(dir.path(), &db, name).is_err());
        assert_eq!(std::fs::read(path).unwrap(), b"replacement");
    }

    #[test]
    fn retention_orders_ties_and_excludes_stars_and_imports() {
        let conn = setup_conn();
        for _ in 0..4 {
            insert_entry(&conn, 1, "draft", None);
        }
        conn.execute_batch("UPDATE transcription_history SET saved=1 WHERE id=3; UPDATE transcription_history SET source_name='file' WHERE id=4;").unwrap();
        let mut stmt = conn.prepare(RETENTION_SQL).unwrap();
        let ids = stmt
            .query_map(params![i64::MAX, 1], |row| row.get::<_, i64>(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(ids, vec![1]);
    }

    #[test]
    fn playback_accepts_only_local_wav_names() {
        assert!(local_audio_name("whisperpace-1.wav"));
        for bad in ["../audio.wav", "/audio.wav", ".hidden.wav", "audio.txt"] {
            assert!(!local_audio_name(bad));
        }
    }

    fn user_version(conn: &Connection) -> i32 {
        conn.pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("read user_version")
    }

    #[test]
    fn migrating_adds_columns_without_raising_the_version() {
        let mut conn = Connection::open_in_memory().expect("open in-memory db");
        HistoryManager::apply_migrations(&mut conn).expect("migrate");
        for column in ADDED_COLUMNS {
            assert!(HistoryManager::has_column(&conn, column).expect("read table info"));
        }
        assert_eq!(user_version(&conn), MIGRATIONS.len() as i32);

        // Opening it again changes nothing.
        HistoryManager::apply_migrations(&mut conn).expect("migrate again");
        assert_eq!(user_version(&conn), MIGRATIONS.len() as i32);
    }

    #[test]
    fn a_database_from_a_newer_app_still_opens() {
        let mut conn = Connection::open_in_memory().expect("open in-memory db");
        HistoryManager::apply_migrations(&mut conn).expect("migrate");
        conn.execute(
            "ALTER TABLE transcription_history ADD COLUMN from_the_future TEXT",
            [],
        )
        .expect("add newer column");
        conn.pragma_update(None, "user_version", MIGRATIONS.len() as i32 + 3)
            .expect("set newer version");

        HistoryManager::apply_migrations(&mut conn).expect("open newer database");
        insert_entry(&conn, 100, "still works", None);
        let entry = HistoryManager::get_latest_entry_with_conn(&conn)
            .expect("fetch latest entry")
            .expect("entry exists");
        assert_eq!(entry.transcription_text, "still works");
    }

    #[test]
    fn reads_the_language_and_ignores_an_unknown_source() {
        let conn = setup_conn();
        let latest = |source: &str| {
            conn.execute(
                "INSERT INTO transcription_history (file_name, timestamp, title, transcription_text, language, language_source)
                 VALUES ('a.wav', (SELECT COUNT(*) FROM transcription_history), 'a', 'hallo', 'de', ?1)",
                [source],
            )
            .expect("insert entry");
            HistoryManager::get_latest_entry_with_conn(&conn)
                .unwrap()
                .unwrap()
        };
        let entry = latest("detected");
        assert_eq!(entry.language.as_deref(), Some("de"));
        assert_eq!(entry.language_source, Some(LanguageSource::Detected));
        assert_eq!(latest("from_the_future").language_source, None);
    }

    #[test]
    fn recovery_uses_only_the_saved_dictation_even_after_newer_entries() {
        let conn = setup_conn();
        insert_entry(&conn, 100, "raw", Some("clean"));
        let id = conn.last_insert_rowid();
        insert_entry(&conn, 200, "newer", None);
        let read =
            |id, name: &str| HistoryManager::recovery_text_with_conn(&conn, id, name).unwrap();
        assert_eq!(read(id, "whisperpace-100.wav").as_deref(), Some("clean"));
        assert_eq!(
            read(conn.last_insert_rowid(), "whisperpace-200.wav").as_deref(),
            Some("newer")
        );
        assert_eq!(read(id, "whisperpace-200.wav"), None);
        conn.execute(
            "UPDATE transcription_history SET source_name = 'import' WHERE id = ?1",
            [id],
        )
        .unwrap();
        assert_eq!(read(id, "whisperpace-100.wav"), None);
        conn.execute("DELETE FROM transcription_history WHERE id = ?1", [id])
            .unwrap();
        assert_eq!(read(id, "whisperpace-100.wav"), None);
    }

    #[test]
    fn get_latest_entry_returns_none_when_empty() {
        let conn = setup_conn();
        let entry = HistoryManager::get_latest_entry_with_conn(&conn).expect("fetch latest entry");
        assert!(entry.is_none());
    }

    #[test]
    fn get_latest_entry_returns_newest_entry() {
        let conn = setup_conn();
        insert_entry(&conn, 100, "first", None);
        insert_entry(&conn, 200, "second", Some("processed"));

        let entry = HistoryManager::get_latest_entry_with_conn(&conn)
            .expect("fetch latest entry")
            .expect("entry exists");

        assert_eq!(entry.timestamp, 200);
        assert_eq!(entry.transcription_text, "second");
        assert_eq!(entry.post_processed_text.as_deref(), Some("processed"));
    }

    #[test]
    fn get_latest_completed_entry_skips_empty_entries() {
        let conn = setup_conn();
        insert_entry(&conn, 100, "completed", None);
        insert_entry(&conn, 200, "", None);

        let entry = HistoryManager::get_latest_completed_entry_with_conn(&conn)
            .expect("fetch latest completed entry")
            .expect("completed entry exists");

        assert_eq!(entry.timestamp, 100);
        assert_eq!(entry.transcription_text, "completed");
    }

    #[test]
    fn get_latest_completed_entry_skips_files() {
        let conn = setup_conn();
        insert_entry(&conn, 100, "dictated", None);
        conn.execute(
            "INSERT INTO transcription_history (file_name, timestamp, saved, title, transcription_text, source_name)
             VALUES ('whisperpace-file-1.wav', 200, 1, 'file', 'from a file', 'talk.mp3')",
            [],
        )
        .expect("insert file entry");

        let entry = HistoryManager::get_latest_completed_entry_with_conn(&conn)
            .expect("fetch latest completed entry")
            .expect("completed entry exists");

        assert_eq!(entry.transcription_text, "dictated");
    }
}
