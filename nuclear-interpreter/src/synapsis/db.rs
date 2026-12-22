//! The database of an app: one connection to SQLite, PostgreSQL or MySQL (MariaDB), and the turn of the thread
//! that holds a transaction. The only place a database is spoken to.

#[cfg(not(target_family = "wasm"))]
use std::sync::{Condvar, Mutex};
#[cfg(not(target_family = "wasm"))]
use std::time::Instant;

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
    /// Refused only because another transaction ran at the same time: the transaction may run again.
    Busy,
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

/// How a connection to a server is encrypted: the rule of PostgreSQL's `sslmode`, the same for every server.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tls {
    /// Never encrypted.
    Disable,
    /// Encrypted when the server offers it; who the server is is not checked.
    Prefer,
    /// Encrypted, or no connection; who the server is is not checked.
    Require,
    /// Encrypted, and the server's certificate comes from a known authority.
    VerifyCa,
    /// Encrypted, the certificate comes from a known authority and names the host.
    VerifyFull,
}

/// Where a database is and how it is reached: what its address says.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    /// The address without the parameters that are the interpreter's.
    pub address: String,
    pub tls: Tls,
    /// The file of the authority's certificates (`sslrootcert`); without one, the public authorities.
    pub root: Option<String>,
    /// The app's own certificate and its key, for a server that asks for one (`sslcert`, `sslkey`).
    pub identity: Option<(String, String)>,
    /// The most connections of the pool (`pool`).
    pub pool: usize,
    /// The longest a call waits for a connection of the pool, in seconds (`pool_timeout`).
    pub wait: u64,
}

/// An exact number's text with exactly `scale` decimals, rounded half away from zero. None: it is not a number,
/// or it has more digits before the point than the column takes.
pub fn fit(text: &str, precision: i64, scale: i64) -> Option<String> {
    let (negative, body) = match text.strip_prefix('-') {
        Some(body) => (true, body),
        None => (false, text),
    };
    let (int, decimals) = body.split_once('.').unwrap_or((body, ""));
    if int.is_empty() || !int.bytes().chain(decimals.bytes()).all(|b| b.is_ascii_digit()) {
        return None;
    }
    let scale = scale.max(0) as usize;
    let mut digits: Vec<u8> = int.bytes().chain(decimals.bytes().chain(std::iter::repeat(b'0')).take(scale)).collect();
    if decimals.as_bytes().get(scale).is_some_and(|next| *next >= b'5') {
        let mut at = digits.len();
        loop {
            if at == 0 {
                digits.insert(0, b'1');
                break;
            }
            at -= 1;
            if digits[at] == b'9' {
                digits[at] = b'0';
            } else {
                digits[at] += 1;
                break;
            }
        }
    }
    let text = String::from_utf8(digits).ok()?;
    let (int, decimals) = text.split_at(text.len() - scale);
    let int = int.trim_start_matches('0');
    if int.len() as i64 > precision - scale as i64 {
        return None;
    }
    let int = if int.is_empty() { "0" } else { int };
    let sign = if negative && text.bytes().any(|b| b != b'0') { "-" } else { "" };
    Some(if scale == 0 { format!("{sign}{int}") } else { format!("{sign}{int}.{decimals}") })
}

impl Target {
    /// Reads `sslmode`, `sslrootcert`, `sslcert`, `sslkey`, `pool` and `pool_timeout` from the parameters of an address and takes them out of it.
    pub fn parse(address: &str) -> Result<Target, String> {
        let (base, query) = address.split_once('?').unwrap_or((address, ""));
        let mut target =
            Target { address: base.to_string(), tls: Tls::Prefer, root: None, identity: None, pool: 10, wait: 30 };
        let (mut cert, mut key) = (None, None);
        let mut kept = Vec::new();
        for pair in query.split('&').filter(|p| !p.is_empty()) {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            match name {
                "sslmode" => {
                    target.tls = match value {
                        "disable" => Tls::Disable,
                        "prefer" => Tls::Prefer,
                        "require" => Tls::Require,
                        "verify-ca" => Tls::VerifyCa,
                        "verify-full" => Tls::VerifyFull,
                        other => {
                            return Err(format!(
                                "sslmode={other} is not disable, prefer, require, verify-ca or verify-full"
                            ));
                        }
                    }
                }
                "sslrootcert" => target.root = Some(crate::library::decode(value)),
                "sslcert" => cert = Some(crate::library::decode(value)),
                "sslkey" => key = Some(crate::library::decode(value)),
                "pool_timeout" => match value.parse() {
                    Ok(seconds) if seconds > 0 => target.wait = seconds,
                    _ => return Err(format!("pool_timeout={value} is not a number of seconds")),
                },
                "pool" => match value.parse() {
                    Ok(most) if most > 0 => target.pool = most,
                    _ => return Err(format!("pool={value} is not a number of connections")),
                },
                _ => kept.push(pair),
            }
        }
        target.identity = match (cert, key) {
            (Some(cert), Some(key)) => Some((cert, key)),
            (None, None) => None,
            _ => return Err("sslcert and sslkey go together: the certificate and its key".to_string()),
        };
        if !kept.is_empty() {
            target.address = format!("{base}?{}", kept.join("&"));
        }
        Ok(target)
    }
}

pub struct Db {
    pub flavor: Flavor,
    /// How the first connection is encrypted, as the server says it (`TLSv1.3 TLS_AES_256_GCM_SHA384`); empty: it is not.
    pub secured: String,
    /// What tells this database's transaction from another's.
    #[cfg(not(target_family = "wasm"))]
    id: usize,
    #[cfg(not(target_family = "wasm"))]
    target: Target,
    #[cfg(not(target_family = "wasm"))]
    pool: Mutex<Pool>,
    #[cfg(not(target_family = "wasm"))]
    free: Condvar,
}

#[cfg(not(target_family = "wasm"))]
enum Conn {
    Sqlite(rusqlite::Connection),
    Postgres(Box<postgres::Client>),
    MySql(Box<mysql::Conn>),
}

/// The connections nobody uses, with when each was last used, and how many are open in all.
#[cfg(not(target_family = "wasm"))]
#[derive(Default)]
struct Pool {
    idle: Vec<(Conn, Instant)>,
    open: usize,
}

/// A connection idle for longer is asked whether it is still there before it is used.
#[cfg(not(target_family = "wasm"))]
const STALE: std::time::Duration = std::time::Duration::from_secs(30);

#[cfg(not(target_family = "wasm"))]
thread_local! {
    /// The connection of this thread's transaction, kept until it ends, with its database.
    static HELD: std::cell::RefCell<Option<(usize, Conn)>> = const { std::cell::RefCell::new(None) };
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
    /// Opens a database: a file of SQLite, or the address of a server (`postgres://user:pass@host/db?sslmode=require`).
    pub fn open(flavor: Flavor, address: &str) -> Result<Db, String> {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
        let mut target = match flavor {
            Flavor::Sqlite => Target {
                address: address.to_string(),
                tls: Tls::Disable,
                root: None,
                identity: None,
                pool: 1,
                wait: 30,
            },
            _ => Target::parse(address)?,
        };
        if flavor == Flavor::Sqlite {
            // a database in memory is one connection's; a file has one writer at a time
            target.pool = 1;
        }
        let mut first = connect(flavor, &target)?;
        let secured = secured(&mut first);
        let pool = Pool { idle: vec![(first, Instant::now())], open: 1 };
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(Db { flavor, secured, id, target, pool: Mutex::new(pool), free: Condvar::new() })
    }

    /// A connection of the pool: an idle one, a new one while the pool has room, or the next one given back.
    fn take(&self) -> Result<Conn, Refusal> {
        let mut pool = self.pool.lock().unwrap();
        loop {
            if let Some((mut conn, used)) = pool.idle.pop() {
                if used.elapsed() > STALE && !alive(&mut conn) {
                    pool.open -= 1;
                    continue;
                }
                return Ok(conn);
            }
            if pool.open < self.target.pool {
                pool.open += 1;
                drop(pool);
                return connect(self.flavor, &self.target).map_err(|e| {
                    self.pool.lock().unwrap().open -= 1;
                    self.free.notify_one();
                    Refusal::Other(e)
                });
            }
            let (waited, timed) =
                self.free.wait_timeout(pool, std::time::Duration::from_secs(self.target.wait)).unwrap();
            pool = waited;
            if timed.timed_out() && pool.idle.is_empty() && pool.open >= self.target.pool {
                let (most, wait) = (self.target.pool, self.target.wait);
                return Err(Refusal::Other(format!(
                    "none of the {most} connections of the pool was free in {wait} seconds"
                )));
            }
        }
    }

    fn give(&self, mut conn: Conn, failed: bool) {
        let mut pool = self.pool.lock().unwrap();
        // a connection that failed and does not answer is not used again
        if failed && !alive(&mut conn) {
            pool.open -= 1;
        } else {
            pool.idle.push((conn, Instant::now()));
        }
        self.free.notify_one();
    }

    fn held(&self) -> Option<Conn> {
        HELD.with(|h| {
            let mut held = h.borrow_mut();
            match &*held {
                Some((id, _)) if *id == self.id => held.take().map(|(_, conn)| conn),
                _ => None,
            }
        })
    }

    /// Runs one statement: on the connection of this thread's transaction, or on one of the pool.
    /// `key`: the key column of the row it inserts.
    fn statement(&self, sql: &str, params: &[Sql], key: Option<&str>) -> Result<Done, Refusal> {
        let (mut conn, was_held) = match self.held() {
            Some(conn) => (conn, true),
            None => (self.take()?, false),
        };
        let done = match &mut conn {
            Conn::Sqlite(conn) => sqlite(conn, sql, params),
            Conn::Postgres(client) => postgres(client, sql, params, key),
            Conn::MySql(conn) => mysql(conn, sql, params),
        };
        // a transaction's connection stays with its thread from its BEGIN to its end
        let keep = match sql {
            "BEGIN" => done.is_ok(),
            "COMMIT" | "ROLLBACK" => false,
            _ => was_held,
        };
        match keep {
            true => HELD.with(|h| *h.borrow_mut() = Some((self.id, conn))),
            false => self.give(conn, done.is_err()),
        }
        done
    }
}
/// Opens one connection.
#[cfg(not(target_family = "wasm"))]
fn connect(flavor: Flavor, target: &Target) -> Result<Conn, String> {
    match flavor {
        Flavor::Sqlite => {
            let address = &target.address;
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
            // a migration that changes an exact column's decimals rounds what the column holds
            let flags = rusqlite::functions::FunctionFlags::SQLITE_UTF8
                | rusqlite::functions::FunctionFlags::SQLITE_DETERMINISTIC;
            conn.create_scalar_function("exact_fit", 3, flags, |ctx| {
                let Some(text) = ctx.get::<Option<String>>(0)? else { return Ok(None) };
                match fit(&text, ctx.get(1)?, ctx.get(2)?) {
                    Some(fitted) => Ok(Some(fitted)),
                    None => Err(rusqlite::Error::UserFunctionError(format!("the column cannot hold {text}").into())),
                }
            })
            .map_err(|e| e.to_string())?;
            Ok(Conn::Sqlite(conn))
        }
        // the address is never in a message: it holds a password
        Flavor::Postgres => {
            let failed = |e: String| format!("the PostgreSQL connection failed: {e}");
            let mut config: postgres::Config =
                target.address.parse().map_err(|e: postgres::Error| failed(e.to_string()))?;
            config.ssl_mode(match target.tls {
                Tls::Disable => postgres::config::SslMode::Disable,
                Tls::Prefer => postgres::config::SslMode::Prefer,
                _ => postgres::config::SslMode::Require,
            });
            let connected = match target.tls {
                Tls::Disable => config.connect(postgres::NoTls),
                _ => config.connect(tokio_postgres_rustls::MakeRustlsConnect::new(tls::config(target)?)),
            };
            let mut client = connected.map_err(|e| failed(source_of(&e)))?;
            client.batch_execute("SET TIME ZONE 'UTC'").map_err(|e| failed(e.to_string()))?;
            Ok(Conn::Postgres(Box::new(client)))
        }
        Flavor::MySql => {
            use mysql::prelude::Queryable;
            let address = match target.address.strip_prefix("mariadb://") {
                Some(rest) => format!("mysql://{rest}"),
                None => target.address.clone(),
            };
            let failed = |e: String| format!("the MySQL connection failed: {e}");
            let opts = mysql::Opts::from_url(&address).map_err(|e| failed(e.to_string()))?;
            let open = |encrypted: bool| {
                let ssl = mysql::SslOpts::default();
                let ssl = match (&target.root, target.tls) {
                    (Some(root), Tls::VerifyCa | Tls::VerifyFull) => {
                        ssl.with_root_cert_path(Some(std::path::PathBuf::from(root)))
                    }
                    _ => ssl,
                };
                let ssl = match &target.identity {
                    Some((cert, key)) => ssl.with_client_identity(Some(mysql::ClientIdentity::new(
                        std::path::PathBuf::from(cert),
                        std::path::PathBuf::from(key),
                    ))),
                    None => ssl,
                };
                let ssl = match target.tls {
                    Tls::VerifyFull => ssl,
                    Tls::VerifyCa => ssl.with_danger_skip_domain_validation(true),
                    _ => ssl.with_danger_accept_invalid_certs(true),
                };
                // an update counts the rows it found, as the other databases count them
                let opts = mysql::OptsBuilder::from_opts(opts.clone())
                    .additional_capabilities(mysql::consts::CapabilityFlags::CLIENT_FOUND_ROWS)
                    .ssl_opts(encrypted.then_some(ssl));
                mysql::Conn::new(opts)
            };
            let connected = match (open(target.tls != Tls::Disable), target.tls) {
                // the server offers no encryption: `prefer` goes on without it
                (Err(mysql::Error::DriverError(mysql::DriverError::TlsNotSupported)), Tls::Prefer) => open(false),
                (connected, _) => connected,
            };
            let mut conn = connected.map_err(|e| failed(e.to_string()))?;
            conn.query_drop("SET SESSION sql_mode = CONCAT(@@sql_mode, ',ANSI_QUOTES'), time_zone = '+00:00'")
                .map_err(|e| failed(e.to_string()))?;
            Ok(Conn::MySql(Box::new(conn)))
        }
    }
}

/// An error with what caused it: the client says "error performing TLS handshake", its cause says why.
#[cfg(not(target_family = "wasm"))]
fn source_of(e: &dyn std::error::Error) -> String {
    match e.source() {
        Some(cause) => format!("{e}: {}", source_of(cause)),
        None => e.to_string(),
    }
}

/// Whether a connection still answers.
#[cfg(not(target_family = "wasm"))]
fn alive(conn: &mut Conn) -> bool {
    match conn {
        Conn::Sqlite(_) => true,
        Conn::Postgres(client) => !client.is_closed() && client.batch_execute("").is_ok(),
        Conn::MySql(conn) => conn.ping().is_ok(),
    }
}

/// How the server says this connection is encrypted; empty when it is not.
#[cfg(not(target_family = "wasm"))]
fn secured(conn: &mut Conn) -> String {
    let server = matches!(conn, Conn::Postgres(_));
    let mut value = |sql: &str, column: usize| {
        let asked = match conn {
            Conn::Sqlite(_) => return String::new(),
            Conn::Postgres(client) => postgres(client, sql, &[], None),
            Conn::MySql(conn) => mysql(conn, sql, &[]),
        };
        match asked.ok().and_then(|done| done.rows.into_iter().next()).and_then(|row| row.into_iter().nth(column)) {
            Some(Sql::Text(said)) => said,
            _ => String::new(),
        }
    };
    if server {
        return value("SELECT version || ' ' || cipher FROM pg_stat_ssl WHERE ssl AND pid = pg_backend_pid()", 0);
    }
    // MySQL and MariaDB: a row of a name and its value
    let cipher = value("SHOW SESSION STATUS LIKE 'Ssl_cipher'", 1);
    match cipher.is_empty() {
        true => cipher,
        false => format!("{} {cipher}", value("SHOW SESSION STATUS LIKE 'Ssl_version'", 1)),
    }
}

/// The encryption of a connection to PostgreSQL: TLS 1.3 and 1.2 with the suites of `rustls` (AES-GCM and
/// ChaCha20-Poly1305, keys agreed with X25519 or P-256), compiled in; nothing of the machine.
/// The TLS of a connection to a server, as its address asks for it.
#[cfg(not(target_family = "wasm"))]
pub(crate) fn tls_config(target: &Target) -> Result<rustls::ClientConfig, String> {
    tls::config(target)
}

#[cfg(not(target_family = "wasm"))]
mod tls {
    use super::{Target, Tls};
    use rustls::client::WebPkiServerVerifier;
    use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
    use rustls::crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature};
    use rustls::pki_types::pem::PemObject;
    use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
    use rustls::{CertificateError, DigitallySignedStruct, Error, RootCertStore, SignatureScheme};
    use std::sync::Arc;

    /// Checks less than everything: with no `inner`, nothing of the certificate (`prefer`, `require`); with one,
    /// that it comes from a known authority but not the host it names (`verify-ca`).
    #[derive(Debug)]
    struct Lenient {
        inner: Option<Arc<WebPkiServerVerifier>>,
        provider: Arc<CryptoProvider>,
    }

    impl ServerCertVerifier for Lenient {
        fn verify_server_cert(
            &self,
            end_entity: &CertificateDer<'_>,
            intermediates: &[CertificateDer<'_>],
            server_name: &ServerName<'_>,
            ocsp_response: &[u8],
            now: UnixTime,
        ) -> Result<ServerCertVerified, Error> {
            let Some(inner) = &self.inner else { return Ok(ServerCertVerified::assertion()) };
            match inner.verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now) {
                Err(Error::InvalidCertificate(
                    CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. },
                )) => Ok(ServerCertVerified::assertion()),
                other => other,
            }
        }

        fn verify_tls12_signature(
            &self,
            message: &[u8],
            cert: &CertificateDer<'_>,
            dss: &DigitallySignedStruct,
        ) -> Result<HandshakeSignatureValid, Error> {
            verify_tls12_signature(message, cert, dss, &self.provider.signature_verification_algorithms)
        }

        fn verify_tls13_signature(
            &self,
            message: &[u8],
            cert: &CertificateDer<'_>,
            dss: &DigitallySignedStruct,
        ) -> Result<HandshakeSignatureValid, Error> {
            verify_tls13_signature(message, cert, dss, &self.provider.signature_verification_algorithms)
        }

        fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
            self.provider.signature_verification_algorithms.supported_schemes()
        }
    }

    /// The authorities a certificate may come from: the file of `sslrootcert`, or the public ones compiled in.
    fn roots(target: &Target) -> Result<RootCertStore, String> {
        let mut roots = RootCertStore::empty();
        match &target.root {
            Some(file) => {
                let failed = |e: String| format!("sslrootcert {file}: {e}");
                for cert in CertificateDer::pem_file_iter(file).map_err(|e| failed(e.to_string()))? {
                    roots.add(cert.map_err(|e| failed(e.to_string()))?).map_err(|e| failed(e.to_string()))?;
                }
            }
            None => roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned()),
        }
        Ok(roots)
    }

    pub fn config(target: &Target) -> Result<rustls::ClientConfig, String> {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let builder = rustls::ClientConfig::builder_with_provider(provider.clone())
            .with_safe_default_protocol_versions()
            .map_err(|e| e.to_string())?;
        let known = || -> Result<Arc<WebPkiServerVerifier>, String> {
            WebPkiServerVerifier::builder_with_provider(Arc::new(roots(target)?), provider.clone())
                .build()
                .map_err(|e| e.to_string())
        };
        let verifier: Arc<dyn ServerCertVerifier> = match target.tls {
            Tls::VerifyFull => known()?,
            Tls::VerifyCa => Arc::new(Lenient { inner: Some(known()?), provider: provider.clone() }),
            _ => Arc::new(Lenient { inner: None, provider: provider.clone() }),
        };
        let builder = builder.dangerous().with_custom_certificate_verifier(verifier);
        let Some((cert, key)) = &target.identity else { return Ok(builder.with_no_client_auth()) };
        let chain = CertificateDer::pem_file_iter(cert)
            .and_then(|certs| certs.collect::<Result<Vec<_>, _>>())
            .map_err(|e| format!("sslcert {cert}: {e}"))?;
        let key = rustls::pki_types::PrivateKeyDer::from_pem_file(key).map_err(|e| format!("sslkey {key}: {e}"))?;
        builder.with_client_auth_cert(chain, key).map_err(|e| format!("sslcert {cert}: {e}"))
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
        Some(rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked) => Refusal::Busy,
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
        // a serialization failure, a deadlock: another transaction ran at the same time
        Some(state) if matches!(state.code(), "40001" | "40P01") => Refusal::Busy,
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
        // a deadlock, a lock waited for too long
        // a deadlock, a lock waited for too long, and MariaDB's row another transaction changed since it was read
        mysql::Error::MySqlError(server) if matches!(server.code, 1213 | 1205 | 1020) => Refusal::Busy,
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

    /// Starts a transaction of this thread: its statements run on one connection until `end`.
    pub fn begin(&self) -> Result<(), Refusal> {
        self.run("BEGIN", &[]).map(|_| ())
    }

    /// Ends the transaction: written (`commit`) or undone.
    pub fn end(&self, commit: bool) -> Result<(), Refusal> {
        self.run(if commit { "COMMIT" } else { "ROLLBACK" }, &[]).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_gives_its_encryption_its_authority_and_its_pool() {
        let plain = Target::parse("postgres://u:p@host:5432/db").unwrap();
        assert_eq!((plain.address.as_str(), plain.tls, plain.pool), ("postgres://u:p@host:5432/db", Tls::Prefer, 10));
        let full = Target::parse(
            "mysql://u:p@host/db?sslmode=verify-full&connect_timeout=5&sslrootcert=%2Fetc%2Fca.pem&pool=3",
        )
        .unwrap();
        assert_eq!(full.address, "mysql://u:p@host/db?connect_timeout=5");
        assert_eq!((full.tls, full.root.as_deref(), full.pool), (Tls::VerifyFull, Some("/etc/ca.pem"), 3));
        assert!(Target::parse("postgres://host/db?sslmode=maybe").is_err());
        assert!(Target::parse("postgres://host/db?pool=0").is_err());
        assert!(Target::parse("postgres://host/db?sslcert=a.pem").is_err());
        let own = Target::parse("postgres://host/db?sslcert=a.pem&sslkey=a.key&pool_timeout=5").unwrap();
        assert_eq!((own.identity, own.wait), (Some(("a.pem".to_string(), "a.key".to_string())), 5));
    }

    #[test]
    fn an_exact_number_is_rounded_half_away_from_zero_to_the_column() {
        assert_eq!(fit("1.005", 10, 2).as_deref(), Some("1.01"));
        assert_eq!(fit("-1.005", 10, 2).as_deref(), Some("-1.01"));
        assert_eq!(fit("1.004", 10, 2).as_deref(), Some("1.00"));
        assert_eq!(fit("99.995", 5, 2).as_deref(), Some("100.00"));
        assert_eq!(fit("999.995", 5, 2), None);
        assert_eq!(fit("7", 5, 2).as_deref(), Some("7.00"));
        assert_eq!(fit("-0.004", 5, 2).as_deref(), Some("0.00"));
        assert_eq!(fit("12.5", 5, 0).as_deref(), Some("13"));
        assert_eq!(fit("abc", 5, 2), None);
    }
}
