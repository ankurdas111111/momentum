pub mod seed;

use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use rusqlite::{Connection, OptionalExtension, Transaction};

use crate::error::{AppError, AppResult};

/// Ordered migrations. Never edit a shipped entry; append a new one.
const MIGRATIONS: &[(i32, &str)] = &[
    (1, include_str!("migrations/0001_init.sql")),
    (2, include_str!("migrations/0002_plan_steps.sql")),
];

/// Rust owns the only connection. Commands lock it briefly; nothing holds it across an await.
pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    pub fn open(path: &Path) -> AppResult<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA busy_timeout = 5000;",
        )?;
        Self::init(conn)
    }

    /// Test databases. They keep the fixed schedule so the planner's block tests stay meaningful; menu tests
    /// switch with `planStyle` (decision 0001 made the menu the default for real databases).
    pub fn open_in_memory() -> AppResult<Self> {
        let db = Self::init(Connection::open_in_memory()?)?;
        kv_set(&db.lock(), KvTable::Preferences, "planStyle", "\"schedule\"")?;
        Ok(db)
    }

    fn init(mut conn: Connection) -> AppResult<Self> {
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        migrate(&mut conn)?;
        seed::seed(&mut conn)?;
        Ok(Db { conn: Mutex::new(conn) })
    }

    pub fn lock(&self) -> MutexGuard<'_, Connection> {
        // A panic while holding the lock leaves SQLite itself consistent (transactions roll back),
        // so recovering the guard is safe.
        self.conn.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Runs `f` inside one transaction; any error rolls everything back.
    pub fn tx<T>(&self, f: impl FnOnce(&Transaction) -> AppResult<T>) -> AppResult<T> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        let out = f(&tx)?;
        tx.commit()?;
        Ok(out)
    }

    pub fn read<T>(&self, f: impl FnOnce(&Connection) -> AppResult<T>) -> AppResult<T> {
        let conn = self.lock();
        f(&conn)
    }
}

pub fn migrate(conn: &mut Connection) -> AppResult<()> {
    let current: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (version, sql) in MIGRATIONS {
        if *version <= current {
            continue;
        }
        let tx = conn.transaction()?;
        tx.execute_batch(sql)
            .map_err(|e| AppError::Platform(format!("migration {version} failed: {e}")))?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
        tracing::info!(version, "applied migration");
    }
    Ok(())
}

pub fn schema_version(conn: &Connection) -> AppResult<i32> {
    Ok(conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

// ---- small key/value helpers (preferences + meta) ----

pub fn kv_get(conn: &Connection, table: KvTable, key: &str) -> AppResult<Option<String>> {
    Ok(conn
        .query_row(&format!("SELECT value FROM {} WHERE key = ?1", table.name()), [key], |r| {
            r.get(0)
        })
        .optional()?)
}

pub fn kv_set(conn: &Connection, table: KvTable, key: &str, value: &str) -> AppResult<()> {
    conn.execute(
        &format!(
            "INSERT INTO {} (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            table.name()
        ),
        [key, value],
    )?;
    Ok(())
}

pub fn kv_delete(conn: &Connection, table: KvTable, key: &str) -> AppResult<()> {
    conn.execute(&format!("DELETE FROM {} WHERE key = ?1", table.name()), [key])?;
    Ok(())
}

#[derive(Clone, Copy)]
pub enum KvTable {
    Preferences,
    Meta,
}

impl KvTable {
    fn name(self) -> &'static str {
        match self {
            KvTable::Preferences => "preferences",
            KvTable::Meta => "meta",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_apply_and_are_idempotent() {
        let db = Db::open_in_memory().unwrap();
        let mut conn = db.lock();
        assert_eq!(schema_version(&conn).unwrap(), MIGRATIONS.last().unwrap().0);
        migrate(&mut conn).unwrap();
        assert_eq!(schema_version(&conn).unwrap(), MIGRATIONS.last().unwrap().0);
    }

    #[test]
    fn tx_rolls_back_on_error() {
        let db = Db::open_in_memory().unwrap();
        let r: AppResult<()> = db.tx(|tx| {
            kv_set(tx, KvTable::Meta, "k", "v")?;
            Err(AppError::Validation("boom".into()))
        });
        assert!(r.is_err());
        let v = db.read(|c| kv_get(c, KvTable::Meta, "k")).unwrap();
        assert_eq!(v, None);
    }
}
