//! SQLite persistence layer.
//!
//! Replicates the six migrations that used to run in `src-tauri/src/lib.rs`.

use rusqlite::{params, Connection, OptionalExtension, Result};
use std::path::Path;

use super::types::{ActivityLog, ProjectAnalysis, ProjectRow};

pub struct Db {
    conn: Connection,
}

const MIGRATIONS: [&str; 6] = [
    // v1 — projects
    r#"
    CREATE TABLE IF NOT EXISTS projects (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL,
        path TEXT NOT NULL UNIQUE,
        nativescript_version TEXT,
        framework TEXT,
        platforms TEXT,
        last_opened INTEGER
    );
    "#,
    // v2 — activity logs
    r#"
    CREATE TABLE IF NOT EXISTS activity_logs (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        activity_type TEXT NOT NULL,
        description TEXT NOT NULL,
        status TEXT NOT NULL,
        timestamp DATETIME DEFAULT CURRENT_TIMESTAMP,
        metadata TEXT
    );
    "#,
    // v3 — project analysis columns
    r#"
    ALTER TABLE projects ADD COLUMN plugins_count INTEGER DEFAULT 0;
    ALTER TABLE projects ADD COLUMN permissions_count INTEGER DEFAULT 0;
    ALTER TABLE projects ADD COLUMN version_code TEXT;
    ALTER TABLE projects ADD COLUMN version_name TEXT;
    ALTER TABLE projects ADD COLUMN target_sdk TEXT;
    ALTER TABLE projects ADD COLUMN min_sdk TEXT;
    "#,
    // v4 — created_at
    r#"
    ALTER TABLE projects ADD COLUMN created_at INTEGER;
    "#,
    // v5 — keystore fields
    r#"
    ALTER TABLE projects ADD COLUMN ks_path TEXT;
    ALTER TABLE projects ADD COLUMN ks_password TEXT;
    ALTER TABLE projects ADD COLUMN ks_alias TEXT;
    ALTER TABLE projects ADD COLUMN ks_alias_password TEXT;
    "#,
    // v6 — system info
    r#"
    CREATE TABLE IF NOT EXISTS system_info (
        key TEXT PRIMARY KEY,
        value TEXT,
        updated_at INTEGER
    );
    "#,
];

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(path)?;
        let db = Db { conn };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<()> {
        let current: i64 =
            self.conn
                .query_row("PRAGMA user_version", [], |row| row.get(0))?;

        for (index, migration) in MIGRATIONS.iter().enumerate() {
            let version = (index + 1) as i64;
            if version <= current {
                continue;
            }
            // Some `ALTER TABLE` statements fail when a column already exists
            // (e.g. an older database created by a different tool). Ignore those.
            for statement in migration.split(';') {
                let statement = statement.trim();
                if statement.is_empty() {
                    continue;
                }
                if let Err(err) = self.conn.execute_batch(statement) {
                    let message = err.to_string().to_lowercase();
                    if !message.contains("duplicate column") {
                        return Err(err);
                    }
                }
            }
            self.conn
                .execute_batch(&format!("PRAGMA user_version = {}", version))?;
        }
        Ok(())
    }

    // -- projects ----------------------------------------------------------

    pub fn list_projects(&self) -> Result<Vec<ProjectRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, path, nativescript_version, framework, platforms, last_opened, \
             plugins_count, permissions_count, version_code, version_name, target_sdk, min_sdk, \
             created_at, ks_path, ks_password, ks_alias, ks_alias_password \
             FROM projects ORDER BY COALESCE(last_opened, 0) DESC, name ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(ProjectRow {
                id: row.get(0)?,
                name: row.get(1)?,
                path: row.get(2)?,
                nativescript_version: row.get(3)?,
                framework: row.get(4)?,
                platforms: row.get::<_, Option<String>>(5)?.unwrap_or_default(),
                last_opened: row.get(6)?,
                plugins_count: row.get::<_, Option<i64>>(7)?.unwrap_or(0),
                permissions_count: row.get::<_, Option<i64>>(8)?.unwrap_or(0),
                version_code: row.get(9)?,
                version_name: row.get(10)?,
                target_sdk: row.get(11)?,
                min_sdk: row.get(12)?,
                created_at: row.get(13)?,
                ks_path: row.get(14)?,
                ks_password: row.get(15)?,
                ks_alias: row.get(16)?,
                ks_alias_password: row.get(17)?,
            })
        })?;
        rows.collect()
    }

    /// Inserts or updates a project from a fresh analysis, returning its row id.
    pub fn upsert_project(&self, analysis: &ProjectAnalysis) -> Result<i64> {
        let platforms = serde_json::to_string(&analysis.platforms).unwrap_or_else(|_| "[]".into());
        let existing: Option<i64> = self
            .conn
            .query_row(
                "SELECT id FROM projects WHERE path = ?1",
                params![analysis.path],
                |row| row.get(0),
            )
            .optional()?;

        match existing {
            Some(id) => {
                self.conn.execute(
                    "UPDATE projects SET name = ?1, nativescript_version = ?2, framework = ?3, \
                     platforms = ?4, plugins_count = ?5, permissions_count = ?6, version_code = ?7, \
                     version_name = ?8, target_sdk = ?9, min_sdk = ?10, created_at = ?11 WHERE id = ?12",
                    params![
                        analysis.name,
                        analysis.nativescript_version,
                        analysis.framework,
                        platforms,
                        analysis.plugins_count as i64,
                        analysis.permissions_count as i64,
                        analysis.version_code,
                        analysis.version_name,
                        analysis.target_sdk,
                        analysis.min_sdk,
                        analysis.created_at as i64,
                        id
                    ],
                )?;
                Ok(id)
            }
            None => {
                self.conn.execute(
                    "INSERT INTO projects (name, path, nativescript_version, framework, platforms, \
                     last_opened, plugins_count, permissions_count, version_code, version_name, \
                     target_sdk, min_sdk, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                    params![
                        analysis.name,
                        analysis.path,
                        analysis.nativescript_version,
                        analysis.framework,
                        platforms,
                        super::util::now_ms(),
                        analysis.plugins_count as i64,
                        analysis.permissions_count as i64,
                        analysis.version_code,
                        analysis.version_name,
                        analysis.target_sdk,
                        analysis.min_sdk,
                        analysis.created_at as i64,
                    ],
                )?;
                Ok(self.conn.last_insert_rowid())
            }
        }
    }

    pub fn remove_project(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM projects WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn remove_all_projects(&self) -> Result<()> {
        self.conn.execute("DELETE FROM projects", [])?;
        Ok(())
    }

    pub fn update_keystore(
        &self,
        path: &str,
        ks_path: Option<&str>,
        ks_password: Option<&str>,
        ks_alias: Option<&str>,
        ks_alias_password: Option<&str>,
    ) -> Result<()> {
        self.conn.execute(
            "UPDATE projects SET ks_path = ?1, ks_password = ?2, ks_alias = ?3, ks_alias_password = ?4 \
             WHERE path = ?5",
            params![ks_path, ks_password, ks_alias, ks_alias_password, path],
        )?;
        Ok(())
    }

    // -- activity ----------------------------------------------------------

    pub fn log_activity(
        &self,
        activity_type: &str,
        description: &str,
        status: &str,
        metadata: Option<&str>,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO activity_logs (activity_type, description, status, metadata, timestamp) \
             VALUES (?1, ?2, ?3, ?4, datetime('now', 'localtime'))",
            params![activity_type, description, status, metadata],
        )?;
        Ok(())
    }

    pub fn list_activity(&self, limit: i64) -> Result<Vec<ActivityLog>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, activity_type, description, status, timestamp, metadata \
             FROM activity_logs ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |row| {
            Ok(ActivityLog {
                id: row.get(0)?,
                activity_type: row.get(1)?,
                description: row.get(2)?,
                status: row.get(3)?,
                timestamp: row.get::<_, Option<String>>(4)?.unwrap_or_default(),
                metadata: row.get(5)?,
            })
        })?;
        rows.collect()
    }

    pub fn clear_activity(&self) -> Result<()> {
        self.conn.execute("DELETE FROM activity_logs", [])?;
        Ok(())
    }

    // -- system info -------------------------------------------------------

    pub fn get_system_info(&self, key: &str) -> Result<Option<String>> {
        self.conn
            .query_row(
                "SELECT value FROM system_info WHERE key = ?1",
                params![key],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()
            .map(|v| v.flatten())
    }

    pub fn set_system_info(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO system_info (key, value, updated_at) VALUES (?1, ?2, ?3) \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![key, value, super::util::now_ms()],
        )?;
        Ok(())
    }
}
