//! The database of an app: one connection to SQLite, PostgreSQL or MySQL (MariaDB), and the turn of the thread
//! that holds a transaction. The only place a database is spoken to.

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

/// Whose SQL a database speaks.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Flavor {
    Sqlite,
    Postgres,
    /// MySQL and MariaDB.
    MySql,
}

pub struct Db {
    pub flavor: Flavor,
    #[cfg(not(target_family = "wasm"))]
    conn: Mutex<Conn>,
    /// The thread inside a transaction: the others wait for it to end.
    owner: Mutex<Option<ThreadId>>,
    free: Condvar,
}

#[cfg(not(target_family = "wasm"))]
enum Conn {
    Sqlite(rusqlite::Connection),
    Postgres(Box<postgres::Client>),
    MySql(Box<mysql::Conn>),
}

/// What a statement gave: the rows it changed, the key of the row it inserted, the rows it read.
#[cfg(not(target_family = "wasm"))]
struct Done {
    changed: usize,
    key: Sql,
    rows: Vec<Vec<Sql>>,
}

#[cfg(not(target_family = "wasm"))]
impl Db {
    /// Opens a connection: a file of SQLite, or the address of a server (`postgres://user:pass@host/db`).
    pub fn open(flavor: Flavor, address: &str) -> Result<Db, String> {
        let conn = match flavor {
            Flavor::Sqlite => {
                let conn = rusqlite::Connection::open(address).map_err(|e| format!("{address}: {e}"))?;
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
                Conn::Sqlite(conn)
            }
            // the address is never in a message: it holds a password
            Flavor::Postgres => {
                let mut client = postgres::Client::connect(address, postgres::NoTls)
                    .map_err(|e| format!("the PostgreSQL connection failed: {e}"))?;
                client.batch_execute("SET TIME ZONE 'UTC'").map_err(|e| e.to_string())?;
                Conn::Postgres(Box::new(client))
            }
            Flavor::MySql => {
                let address = match address.strip_prefix("mariadb://") {
                    Some(rest) => format!("mysql://{rest}"),
                    None => address.to_string(),
                };
                let failed = |e: String| format!("the MySQL connection failed: {e}");
                let opts = mysql::Opts::from_url(&address).map_err(|e| failed(e.to_string()))?;
                // an update counts the rows it found, as the other databases count them
                let opts = mysql::OptsBuilder::from_opts(opts)
                    .additional_capabilities(mysql::consts::CapabilityFlags::CLIENT_FOUND_ROWS);
                let mut conn = mysql::Conn::new(opts).map_err(|e| failed(e.to_string()))?;
                use mysql::prelude::Queryable;
                conn.query_drop("SET SESSION sql_mode = CONCAT(@@sql_mode, ',ANSI_QUOTES'), time_zone = '+00:00'")
                    .map_err(|e| failed(e.to_string()))?;
                Conn::MySql(Box::new(conn))
            }
        };
        Ok(Db { flavor, conn: Mutex::new(conn), owner: Mutex::new(None), free: Condvar::new() })
    }

    /// Runs one statement, after the transaction of another thread. `key`: the key column of the row it inserts.
    fn statement(&self, sql: &str, params: &[Sql], key: Option<&str>) -> Result<Done, Refusal> {
        self.turn(false);
        match &mut *self.conn.lock().unwrap() {
            Conn::Sqlite(conn) => sqlite(conn, sql, params),
            Conn::Postgres(client) => postgres(client, sql, params, key),
            Conn::MySql(conn) => mysql(conn, sql, params),
        }
    }
}

#[cfg(not(target_family = "wasm"))]
fn sqlite(conn: &rusqlite::Connection, sql: &str, params: &[Sql]) -> Result<Done, Refusal> {
    let run = || -> rusqlite::Result<Done> {
        let mut statement = conn.prepare(sql)?;
        let width = statement.column_count();
        if width == 0 {
            let changed = statement.execute(rusqlite::params_from_iter(params))?;
            return Ok(Done { changed, key: Sql::Int(conn.last_insert_rowid()), rows: Vec::new() });
        }
        let mut found = statement.query(rusqlite::params_from_iter(params))?;
        let mut rows = Vec::new();
        while let Some(row) = found.next()? {
            rows.push((0..width).map(|i| row.get::<_, Sql>(i)).collect::<rusqlite::Result<Vec<Sql>>>()?);
        }
        Ok(Done { changed: 0, key: Sql::Null, rows })
    };
    run().map_err(|e| match e.sqlite_error_code() {
        Some(rusqlite::ErrorCode::ConstraintViolation) => Refusal::Integrity,
        _ => Refusal::Other(e.to_string()),
    })
}

/// `?` as PostgreSQL numbers its parameters (`$1`), outside the quotes of a text or a name.
#[cfg(not(target_family = "wasm"))]
fn numbered(sql: &str) -> String {
    let (mut out, mut n, mut quote) = (String::with_capacity(sql.len() + 8), 0, None);
    for c in sql.chars() {
        match (c, quote) {
            ('?', None) => {
                n += 1;
                out.push_str(&format!("${n}"));
                continue;
            }
            ('\'' | '"', None) => quote = Some(c),
            (_, Some(q)) if c == q => quote = None,
            _ => {}
        }
        out.push(c);
    }
    out
}

#[cfg(not(target_family = "wasm"))]
fn postgres(client: &mut postgres::Client, sql: &str, params: &[Sql], key: Option<&str>) -> Result<Done, Refusal> {
    use postgres::types::{ToSql, Type};
    let refused = |e: postgres::Error| match e.code() {
        // class 23: an integrity constraint
        Some(state) if state.code().starts_with("23") => Refusal::Integrity,
        // the server's own words, when it said any
        _ => Refusal::Other(e.as_db_error().map_or_else(|| e.to_string(), |server| server.message().to_string())),
    };
    let sql = match key {
        Some(key) => format!("{} RETURNING \"{key}\"::text", numbered(sql)),
        None => numbered(sql),
    };
    let params: Vec<&(dyn ToSql + Sync)> = params.iter().map(|p| p as &(dyn ToSql + Sync)).collect();
    if !sql.starts_with("SELECT") && key.is_none() {
        let changed = client.execute(&sql, &params).map_err(refused)? as usize;
        return Ok(Done { changed, key: Sql::Null, rows: Vec::new() });
    }
    let mut rows = Vec::new();
    for row in client.query(&sql, &params).map_err(refused)? {
        let mut values = Vec::with_capacity(row.len());
        for (i, column) in row.columns().iter().enumerate() {
            let read = match *column.type_() {
                Type::INT8 => row.try_get::<_, Option<i64>>(i).map(|v| v.map_or(Sql::Null, Sql::Int)),
                Type::INT4 => row.try_get::<_, Option<i32>>(i).map(|v| v.map_or(Sql::Null, |n| Sql::Int(n as i64))),
                Type::BOOL => row.try_get::<_, Option<bool>>(i).map(|v| v.map_or(Sql::Null, |b| Sql::Int(b as i64))),
                // the columns of an entity are read as their text
                _ => row.try_get::<_, Option<String>>(i).map(|v| v.map_or(Sql::Null, Sql::Text)),
            };
            values.push(read.map_err(refused)?);
        }
        rows.push(values);
    }
    let key = rows.first().and_then(|r| r.first()).cloned().unwrap_or(Sql::Null);
    Ok(Done { changed: rows.len(), key, rows })
}

/// A parameter goes to PostgreSQL as its text: the server reads it as the type of its place.
#[cfg(not(target_family = "wasm"))]
impl postgres::types::ToSql for Sql {
    fn to_sql(
        &self,
        _ty: &postgres::types::Type,
        out: &mut postgres::types::private::BytesMut,
    ) -> Result<postgres::types::IsNull, Box<dyn std::error::Error + Sync + Send>> {
        let text = match self {
            Sql::Null => return Ok(postgres::types::IsNull::Yes),
            Sql::Int(i) => i.to_string(),
            Sql::Real(d) => d.to_string(),
            Sql::Text(s) => s.clone(),
        };
        out.extend_from_slice(text.as_bytes());
        Ok(postgres::types::IsNull::No)
    }

    fn accepts(_ty: &postgres::types::Type) -> bool {
        true
    }

    fn encode_format(&self, _ty: &postgres::types::Type) -> postgres::types::Format {
        postgres::types::Format::Text
    }

    postgres::types::to_sql_checked!();
}

#[cfg(not(target_family = "wasm"))]
fn mysql(conn: &mut mysql::Conn, sql: &str, params: &[Sql]) -> Result<Done, Refusal> {
    use mysql::Value;
    use mysql::prelude::Queryable;
    // a repeated key, a row others point to, a key that points at no row, a null or no value in a required
    // column, a text longer than its column, a check
    const INTEGRITY: [u16; 9] = [1062, 1451, 1452, 1048, 1364, 1406, 1216, 1217, 3819];
    let refused = |e: mysql::Error| match &e {
        mysql::Error::MySqlError(server) if INTEGRITY.contains(&server.code) => Refusal::Integrity,
        _ => Refusal::Other(e.to_string()),
    };
    let read = |v: Value| match v {
        Value::NULL => Sql::Null,
        Value::Bytes(bytes) => Sql::Text(String::from_utf8_lossy(&bytes).into_owned()),
        Value::Int(i) => Sql::Int(i),
        Value::UInt(u) => Sql::Int(u as i64),
        Value::Float(f) => Sql::Real(f as f64),
        Value::Double(d) => Sql::Real(d),
        Value::Date(y, mo, d, h, mi, s, micro) => {
            Sql::Text(format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}.{micro:06}"))
        }
        Value::Time(..) => Sql::Null,
    };
    if params.is_empty() {
        // a statement of a transaction and the tables' are not prepared
        let mut result = conn.query_iter(sql).map_err(refused)?;
        let (changed, key) = (result.affected_rows() as usize, result.last_insert_id());
        let mut rows = Vec::new();
        if let Some(set) = result.iter() {
            for row in set {
                rows.push(row.map_err(refused)?.unwrap().into_iter().map(read).collect());
            }
        }
        return Ok(Done { changed, key: key.map_or(Sql::Null, |k| Sql::Int(k as i64)), rows });
    }
    let params: Vec<Value> = params
        .iter()
        .map(|p| match p {
            Sql::Null => Value::NULL,
            Sql::Int(i) => Value::Int(*i),
            Sql::Real(d) => Value::Double(*d),
            Sql::Text(s) => Value::Bytes(s.clone().into_bytes()),
        })
        .collect();
    let mut result = conn.exec_iter(sql, mysql::Params::Positional(params)).map_err(refused)?;
    let (changed, key) = (result.affected_rows() as usize, result.last_insert_id());
    let mut rows = Vec::new();
    if let Some(set) = result.iter() {
        for row in set {
            rows.push(row.map_err(refused)?.unwrap().into_iter().map(read).collect());
        }
    }
    Ok(Done { changed, key: key.map_or(Sql::Null, |k| Sql::Int(k as i64)), rows })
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
struct Done {
    changed: usize,
    key: Sql,
    rows: Vec<Vec<Sql>>,
}

#[cfg(target_family = "wasm")]
impl Db {
    pub fn open(_flavor: Flavor, _address: &str) -> Result<Db, String> {
        Err("a database is not available in WebAssembly".to_string())
    }

    fn statement(&self, _sql: &str, _params: &[Sql], _key: Option<&str>) -> Result<Done, Refusal> {
        Err(Refusal::Other(String::new()))
    }
}

impl Db {
    /// The rows a statement changed.
    pub fn run(&self, sql: &str, params: &[Sql]) -> Result<usize, Refusal> {
        self.statement(sql, params, None).map(|done| done.changed)
    }

    /// Inserts one row: the value the database gave its key column `key`.
    pub fn insert(&self, sql: &str, params: &[Sql], key: &str) -> Result<Sql, Refusal> {
        self.statement(sql, params, Some(key)).map(|done| done.key)
    }

    pub fn rows(&self, sql: &str, params: &[Sql]) -> Result<Vec<Vec<Sql>>, Refusal> {
        self.statement(sql, params, None).map(|done| done.rows)
    }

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
