//! The database of an app: one connection, and the turn of the thread that holds a transaction.

use std::sync::{Condvar, Mutex};
use std::thread::ThreadId;

/// A value of a column, as a database keeps it.
#[derive(Clone, Debug, PartialEq)]
pub enum Sql {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
}

/// Why a statement was not run.
#[derive(Debug)]
pub enum Refusal {
    /// The database refused it for integrity: a repeated unique value, a key that points at no row.
    Integrity,
    Other(String),
}

pub struct Db {
    #[cfg(not(target_family = "wasm"))]
    conn: Mutex<rusqlite::Connection>,
    /// The thread inside a transaction: the others wait for it to end.
    owner: Mutex<Option<ThreadId>>,
    free: Condvar,
}

#[cfg(not(target_family = "wasm"))]
impl Db {
    pub fn open(file: &str) -> Result<Db, String> {
        let conn = rusqlite::Connection::open(file).map_err(|e| format!("{file}: {e}"))?;
        conn.execute_batch("PRAGMA foreign_keys = ON").map_err(|e| e.to_string())?;
        // an exact number is kept as its text: compared and sorted by its value, as the other databases do
        conn.create_collation("EXACT", |a, b| {
            use crate::library::exact::{Dec, compare, dec};
            match (Dec::parse(a), Dec::parse(b)) {
                (Some(a), Some(b)) => compare(&dec(a), &dec(b)).unwrap_or(std::cmp::Ordering::Equal),
                _ => a.cmp(b),
            }
        })
        .map_err(|e| e.to_string())?;
        Ok(Db { conn: Mutex::new(conn), owner: Mutex::new(None), free: Condvar::new() })
    }

    /// Runs with the connection, after the transaction of another thread.
    fn with<T>(&self, run: impl FnOnce(&rusqlite::Connection) -> rusqlite::Result<T>) -> Result<T, Refusal> {
        self.turn(false);
        let conn = self.conn.lock().unwrap();
        run(&conn).map_err(|e| match e.sqlite_error_code() {
            Some(rusqlite::ErrorCode::ConstraintViolation) => Refusal::Integrity,
            _ => Refusal::Other(e.to_string()),
        })
    }

    /// The rows a statement changed.
    pub fn run(&self, sql: &str, params: &[Sql]) -> Result<usize, Refusal> {
        self.with(|c| c.execute(sql, rusqlite::params_from_iter(params)))
    }

    /// Inserts one row: the key the database gave it.
    pub fn insert(&self, sql: &str, params: &[Sql]) -> Result<i64, Refusal> {
        self.with(|c| c.execute(sql, rusqlite::params_from_iter(params)).map(|_| c.last_insert_rowid()))
    }

    pub fn rows(&self, sql: &str, params: &[Sql]) -> Result<Vec<Vec<Sql>>, Refusal> {
        self.with(|c| {
            let mut statement = c.prepare(sql)?;
            let width = statement.column_count();
            let mut rows = statement.query(rusqlite::params_from_iter(params))?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                out.push((0..width).map(|i| row.get::<_, Sql>(i)).collect::<rusqlite::Result<Vec<Sql>>>()?);
            }
            Ok(out)
        })
    }
}

#[cfg(not(target_family = "wasm"))]
impl rusqlite::ToSql for Sql {
    fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
        use rusqlite::types::{ToSqlOutput, Value};
        Ok(ToSqlOutput::Owned(match self {
            Sql::Null => Value::Null,
            Sql::Int(i) => Value::Integer(*i),
            Sql::Real(d) => Value::Real(*d),
            Sql::Text(s) => Value::Text(s.clone()),
        }))
    }
}

#[cfg(not(target_family = "wasm"))]
impl rusqlite::types::FromSql for Sql {
    fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
        use rusqlite::types::ValueRef;
        Ok(match value {
            ValueRef::Null => Sql::Null,
            ValueRef::Integer(i) => Sql::Int(i),
            ValueRef::Real(d) => Sql::Real(d),
            ValueRef::Text(t) | ValueRef::Blob(t) => Sql::Text(String::from_utf8_lossy(t).into_owned()),
        })
    }
}

/// No database is compiled into the WebAssembly build.
#[cfg(target_family = "wasm")]
impl Db {
    pub fn open(_file: &str) -> Result<Db, String> {
        Err("a database is not available in WebAssembly".to_string())
    }

    pub fn run(&self, _sql: &str, _params: &[Sql]) -> Result<usize, Refusal> {
        Err(Refusal::Other(String::new()))
    }

    pub fn insert(&self, _sql: &str, _params: &[Sql]) -> Result<i64, Refusal> {
        Err(Refusal::Other(String::new()))
    }

    pub fn rows(&self, _sql: &str, _params: &[Sql]) -> Result<Vec<Vec<Sql>>, Refusal> {
        Err(Refusal::Other(String::new()))
    }
}

impl Db {
    /// Waits until no other thread is inside a transaction; `take` makes this thread the one inside.
    fn turn(&self, take: bool) {
        let me = std::thread::current().id();
        let mut owner = self.owner.lock().unwrap();
        while owner.is_some_and(|o| o != me) {
            owner = self.free.wait(owner).unwrap();
        }
        if take {
            *owner = Some(me);
        }
    }

    pub fn begin(&self) -> Result<(), Refusal> {
        self.turn(true);
        self.run("BEGIN", &[]).map(|_| ()).inspect_err(|_| self.release())
    }

    /// Ends the transaction: written (`commit`) or undone.
    pub fn end(&self, commit: bool) -> Result<(), Refusal> {
        let done = self.run(if commit { "COMMIT" } else { "ROLLBACK" }, &[]).map(|_| ());
        self.release();
        done
    }

    fn release(&self) {
        *self.owner.lock().unwrap() = None;
        self.free.notify_all();
    }
}
