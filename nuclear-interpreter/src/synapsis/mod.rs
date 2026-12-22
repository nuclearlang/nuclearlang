//! Synapsis, the framework, as a part of the interpreter: the kinds of the backend platform, their instances,
//! the app's database, its events and its transactions.

pub mod cache;
pub mod contract;
pub mod db;
mod entity;
pub mod migrate;
mod model;
pub mod remote;
pub mod schema;
pub mod socket;
pub mod web;

use crate::interp::{Flow, Interp};
use crate::program::Class;
use crate::value::*;
use indexmap::IndexMap;
use nuclear_syntax::ast::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};

/// What the framework keeps of a running app.
#[derive(Default)]
pub struct App {
    /// One instance of each kind, by its name.
    instances: Mutex<HashMap<&'static str, Arc<Object>>>,
    db: RwLock<Option<Arc<db::Db>>>,
    metas: RwLock<HashMap<&'static str, Arc<entity::Meta>>>,
    routes: RwLock<Option<Arc<Vec<web::Route>>>>,
    /// The environment a project's tests give (`testEnv`): read before the process's.
    pub env: RwLock<HashMap<String, String>>,
    /// Tests run: the database is in memory, with the tables of every entity.
    pub testing: AtomicBool,
    /// `nuc migrate` runs: the tables are the migrations' to make.
    pub migrating: AtomicBool,
    /// The steps a migration did, kept for who runs it.
    pub steps: Mutex<Vec<schema::Step>>,
    /// The folder of the project that runs.
    pub root: RwLock<std::path::PathBuf>,
    /// The project's contract and its OpenAPI document, made at the first request for one.
    pub documents: std::sync::OnceLock<(String, String)>,
    /// The app's connections to Redis, by their name.
    #[cfg(not(target_family = "wasm"))]
    pub caches: Mutex<HashMap<String, cache::Redis>>,
    /// The clients of the app's WebSocket.
    pub sockets: Mutex<Vec<Arc<socket::Client>>>,
    /// The sockets a test opened, with what each was pushed.
    pub test_sockets: socket::TestSockets,
}

impl App {
    /// Forgets the instances and the database: each test starts with a new app.
    pub fn reset(&self) {
        self.instances.lock().unwrap().clear();
        *self.db.write().unwrap() = None;
        self.sockets.lock().unwrap().clear();
        self.test_sockets.lock().unwrap().clear();
    }
}

thread_local! {
    /// The events published inside the transaction of this thread: sent when it commits.
    static TRANSACTION: RefCell<Option<Vec<(String, Value)>>> = const { RefCell::new(None) };
}

// ---------- the contract ----------

/// The kind a file's folder gives its declarations (`domain/models/` → `model`), read from the platform's contract.
pub fn folder_kind(path: &str) -> &'static str {
    static LAYOUT: std::sync::OnceLock<Vec<(&'static str, &'static str)>> = std::sync::OnceLock::new();
    let layout = LAYOUT.get_or_init(|| {
        let contract = include_str!("../../../nuclear-synapsis-framework/platforms/backend/platform.toml");
        let table: toml::Table = contract.parse().unwrap_or_default();
        let Some(toml::Value::Table(layout)) = table.get("layout") else { return Vec::new() };
        layout
            .iter()
            .filter_map(|(kind, place)| {
                let folder = place.as_str()?.strip_prefix("components/{component}/")?.strip_suffix("{file}.nuc")?;
                (!folder.is_empty()).then(|| (&*kind.clone().leak(), &*format!("/{folder}").leak()))
            })
            .collect()
    });
    // several kinds share a folder (`ai/`): there the word before the name says which
    let mut found = layout.iter().filter(|(_, folder)| path.replace('\\', "/").contains(folder));
    match (found.next(), found.next()) {
        (Some((kind, _)), None) => kind,
        _ => "",
    }
}

// ---------- small helpers ----------

pub(crate) fn snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.extend(c.to_lowercase());
    }
    out
}

pub(crate) fn map_of(pairs: Vec<(&str, Value)>) -> Value {
    let mut map: IndexMap<HKey, (Value, Value)> = IndexMap::new();
    for (k, v) in pairs {
        let key = Value::str(k);
        map.insert(key.key(), (key, v));
    }
    Value::map(map)
}

pub(crate) fn put(object: &Object, name: &'static str, value: Value) {
    if !object.set(name, value.clone()) {
        object.fields.write().unwrap().push((name, value));
    }
}

/// One of the framework's errors (`NotFound`, `Conflict`...), with its message.
pub(crate) fn error_of(it: &Interp, class: &str, message: impl AsRef<str>) -> R {
    match it.program.classes.get(class) {
        Some(class) => it.construct(class, Args::of(vec![Value::str(message)])),
        None => Err(it.error(message)),
    }
}

/// The class a type names, under `?` and `[]`.
pub(crate) fn class_of(it: &Interp, ty: &Type) -> Option<&'static Class> {
    match &ty.kind {
        TypeKind::Named { name, .. } => it.program.classes.get(name.as_str()),
        TypeKind::Nullable(inner) | TypeKind::List(inner) => class_of(it, inner),
        _ => None,
    }
}

/// An argument of a decorator: the one named `name`, or the `position`-th written without a name.
pub(crate) fn decorator_arg(it: &Interp, d: &'static Decorator, position: usize, name: &str) -> Option<Value> {
    let args = d.args.as_ref()?;
    let found = args
        .iter()
        .find(|a| a.name.as_ref().is_some_and(|n| n.name == name))
        .or_else(|| args.iter().filter(|a| a.name.is_none()).nth(position))?;
    it.eval_const(&found.value).ok()
}

pub(crate) fn decorator<'a>(decorators: &'a [Decorator], name: &str) -> Option<&'a Decorator> {
    decorators.iter().find(|d| d.name == name)
}

// ---------- the instances ----------

/// `create() = CreateTask.exec` in a facade: the kind and its method.
pub fn alias(
    it: &Interp,
    class: Option<&'static Class>,
    decl: &'static Decl,
) -> Option<(&'static Class, &'static Decl)> {
    if class?.word != "appcomponent" {
        return None;
    }
    let Body::Expr(Expr { kind: ExprKind::Member { object, name, .. }, .. }) = &decl.body else { return None };
    let ExprKind::Name(target) = &object.kind else { return None };
    let target = it.program.classes.get(target.as_str())?;
    it.program.method(target, &name.name).map(|(method, _)| (target, method))
}

/// The instance of a kind: made once, with the instances its header asks for by their type.
pub fn inject(it: &Interp, class: &'static Class) -> R<Arc<Object>> {
    if let Some(found) = it.app.instances.lock().unwrap().get(class.name) {
        return Ok(found.clone());
    }
    let mut args = Args::default();
    for p in class.params {
        if let Some(needed) = p.ty.as_ref().and_then(|t| class_of(it, t))
            && !needed.word.is_empty()
        {
            args.named.push((p.name.name.as_str(), Value::Object(inject(it, needed)?)));
        }
    }
    let Value::Object(made) = it.construct(class, args)? else { return Err(it.error("not an object")) };
    // no lock is held while the program's code runs: of two threads that made it, the first one's is kept
    Ok(it.app.instances.lock().unwrap().entry(class.name).or_insert(made).clone())
}

/// The app's configuration: the instance of its `appConfig`.
pub(crate) fn config(it: &Interp) -> R<Option<Arc<Object>>> {
    match it.program.classes.values().find(|c| c.word == "appConfig") {
        Some(class) => inject(it, class).map(Some),
        None => Ok(None),
    }
}

/// A number of the `appConfig` that changes one of the platform's limits (`maxBodySize`, `maxPageSize`).
pub(crate) fn limit(it: &Interp, name: &str, default: i64) -> i64 {
    match config(it).ok().flatten().and_then(|c| c.get(name)) {
        Some(Value::Int(most)) if most > 0 => most,
        _ => default,
    }
}

/// The app's database, opened at its first use.
pub(crate) fn database(it: &Interp) -> R<Arc<db::Db>> {
    if let Some(db) = &*it.app.db.read().unwrap() {
        return Ok(db.clone());
    }
    let connections = match config(it)?.and_then(|c| c.get("connections")) {
        Some(list) => it.items(&list)?,
        None => Vec::new(),
    };
    let found = connections.iter().find_map(|c| match c {
        Value::Object(o) if o.get("name").is_some_and(|n| n.display() == "default") => {
            ["SQLite", "Postgres", "MySQL", "MariaDB"].iter().find(|k| o.class.is_a(k)).map(|k| (*k, o.clone()))
        }
        _ => None,
    });
    let Some((kind, connection)) = found else { return Err(it.error("the app has no database connection")) };
    let testing = it.app.testing.load(Ordering::Relaxed);
    let field = |name: &str| connection.get(name).map(|f| f.display()).unwrap_or_default();
    // a test's database is in memory; NUC_TEST_DATABASE names a server to run the same tests on, emptied first
    let (flavor, address) = match (testing, std::env::var("NUC_TEST_DATABASE")) {
        (true, Ok(server)) if server.starts_with("postgres") => (db::Flavor::Postgres, server),
        (true, Ok(server)) => (db::Flavor::MySql, server),
        (true, Err(_)) => (db::Flavor::Sqlite, ":memory:".to_string()),
        (false, _) if kind == "SQLite" => (db::Flavor::Sqlite, field("file")),
        (false, _) if kind == "Postgres" => (db::Flavor::Postgres, field("url")),
        (false, _) => (db::Flavor::MySql, field("url")),
    };
    let mut slot = it.app.db.write().unwrap();
    if let Some(db) = &*slot {
        return Ok(db.clone());
    }
    let db = Arc::new(db::Db::open(flavor, &address).map_err(|e| it.error(e))?);
    // said once: whether what the app and its database say to each other is encrypted
    static SAID: AtomicBool = AtomicBool::new(false);
    if flavor != db::Flavor::Sqlite && !SAID.swap(true, Ordering::Relaxed) {
        let how = if db.secured.is_empty() { "not encrypted" } else { db.secured.as_str() };
        eprintln!("database: {flavor:?}, {how}");
    }
    if testing && flavor != db::Flavor::Sqlite {
        entity::drop_tables(it, &db)?;
    }
    let migrating = it.app.migrating.load(Ordering::Relaxed);
    if !migrating && (testing || connection.get("createTables").is_some_and(|c| c.truthy())) {
        entity::create_tables(it, &db)?;
    }
    *slot = Some(db.clone());
    Ok(db)
}

// ---------- transactions and events ----------

/// Runs a `@transactional` method: an `Ok` writes what its repositories did, an `Err` or an error undoes it.
/// A transactional call inside another joins it. One the database refuses only because another ran at the same
/// time runs again from its start, up to three times.
pub fn transaction(it: &Interp, run: impl Fn() -> R) -> R {
    if TRANSACTION.with(|t| t.borrow().is_some()) {
        return run();
    }
    let db = database(it)?;
    let mut attempt = 1;
    loop {
        db.begin().map_err(|e| entity::refused(it, e))?;
        TRANSACTION.with(|t| *t.borrow_mut() = Some(Vec::new()));
        let done = run();
        let events = TRANSACTION.with(|t| t.borrow_mut().take()).unwrap_or_default();
        let good = match &done {
            Ok(Value::Result(r)) => r.0,
            Ok(_) => true,
            Err(_) => false,
        };
        let busy = matches!(&done, Err(Flow::Throw(Value::Object(e))) if e.class.is_a("TransactionConflict"));
        let ended = db.end(good);
        if (busy || matches!(ended, Err(db::Refusal::Busy))) && attempt < 3 {
            // two that refused each other do not start again at the same instant
            let nanos =
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
            std::thread::sleep(std::time::Duration::from_millis(10 * attempt + u64::from(nanos % 40)));
            attempt += 1;
            continue;
        }
        ended.map_err(|e| entity::refused(it, e))?;
        if good {
            // the events of a transaction leave after its commit: never for one undone, once for one run again
            for (topic, value) in events {
                send(it, &topic, value)?;
            }
        }
        return done;
    }
}

/// `publish(topic, value)`: to the listeners of the app, as the data a client would read.
fn publish(it: &Interp, topic: &str, value: &Value) -> R {
    let mut text = String::new();
    crate::library::json::encode(value, &mut text);
    let value = crate::library::json::decode(it, &text)?;
    let held = TRANSACTION.with(|t| match &mut *t.borrow_mut() {
        Some(events) => {
            events.push((topic.to_string(), value.clone()));
            true
        }
        None => false,
    });
    if !held {
        send(it, topic, value)?;
    }
    Ok(Value::Null)
}

fn send(it: &Interp, topic: &str, value: Value) -> R<()> {
    socket::publish(it, topic, &value);
    for class in it.program.classes.values().filter(|c| c.word == "listener") {
        for decl in class.methods.values() {
            let consumes = decorator(&decl.decorators, "consumer")
                .and_then(|d| decorator_arg(it, d, 0, "topic"))
                .is_some_and(|t| t.display() == topic);
            if !consumes {
                continue;
            }
            // a consumer that takes a model gets the event read as that model
            let param = decl.params.as_ref().and_then(|p| p.list.first()).and_then(|p| p.ty.as_ref());
            let given = match param {
                Some(ty) if class_of(it, ty).is_some() => model::read(it, ty, &value)?,
                _ => value.clone(),
            };
            let listener = inject(it, class)?;
            let done = it.call_decl(decl, Some(listener), Some(class), Args::of(vec![given]), true)?;
            it.wait(done)?;
        }
    }
    Ok(())
}

// ---------- what a project calls without declaring it ----------

pub fn is_global(name: &str) -> bool {
    matches!(name, "inject" | "expect" | "env" | "publish" | "appClient" | "migrationStep" | "cacheGet" | "cacheSet")
}

pub fn global(it: &Interp, name: &str, types: &'static [Type], args: Args) -> R {
    match name {
        "inject" => match types.first().and_then(|t| class_of(it, t)) {
            Some(class) => inject(it, class).map(Value::Object),
            None => Err(it.error("inject<Kind>() names a kind of the project")),
        },
        "expect" => match args.pos.first() {
            Some(v) if v.truthy() => Ok(Value::Null),
            _ => Err(it.error("an expectation is not met")),
        },
        "env" => {
            let name = args.pos.first().map(|v| v.display()).unwrap_or_default();
            let set = it.app.env.read().unwrap().get(&name).cloned().or_else(|| std::env::var(&name).ok());
            Ok(match (set, args.get(1, "default")) {
                (Some(value), _) => Value::str(value),
                (None, Some(default)) => default.clone(),
                (None, None) => Value::str(""),
            })
        }
        "migrationStep" => migrate::step(it, args),
        #[cfg(not(target_family = "wasm"))]
        "cacheGet" => cache::get(it, &args),
        #[cfg(not(target_family = "wasm"))]
        "cacheSet" => cache::set(it, &args),
        #[cfg(target_family = "wasm")]
        "cacheGet" | "cacheSet" => Err(it.error("there is no network here")),
        "publish" => match (args.pos.first(), args.pos.get(1)) {
            (Some(topic), Some(value)) => publish(it, &topic.display(), value),
            _ => Err(it.error("publish(topic, value) takes a topic and a value")),
        },
        _ => match it.program.classes.get("AppClient") {
            Some(class) => it.construct(class, Args::default()),
            None => Err(it.error("appClient is not defined")),
        },
    }
}

/// The words that build and run a query, in a repository's method or after one.
pub fn is_query_word(name: &str) -> bool {
    entity::BUILDERS.contains(&name) || entity::RUNNERS.contains(&name)
}

/// Whether the framework gives `object` the method `name`.
pub fn has_method(object: &Object, name: &str) -> bool {
    match object.class.name {
        "Query" => is_query_word(name) || entity::CRUD.contains(&name),
        "AppClient" => web::CLIENT.contains(&name),
        "AppSocket" => socket::TEST_SOCKET.contains(&name),
        _ => object.class.word == "repository" && (is_query_word(name) || entity::CRUD.contains(&name)),
    }
}

pub fn method(it: &Interp, object: &Arc<Object>, name: &str, args: Args) -> R {
    match object.class.name {
        "AppClient" => web::client(it, name, args),
        "AppSocket" => socket::test_method(it, object, name, args),
        "Query" => entity::query_method(it, object, name, args),
        _ => entity::repository_method(it, object, name, args),
    }
}

/// A new query of a repository.
pub fn query(it: &Interp, repository: &Arc<Object>) -> R {
    match it.program.classes.get("Query") {
        Some(class) => it.construct(class, Args::of(vec![Value::Object(repository.clone())])),
        None => Err(it.error("Query is not defined")),
    }
}

/// A model built in code is checked as a body is: what breaks a rule of its fields is thrown.
pub fn built(it: &Interp, object: &Arc<Object>) -> R<()> {
    if object.class.fields.iter().all(|f| f.decorators.is_empty()) {
        return Ok(());
    }
    let mut reasons = Vec::new();
    model::check(it, object, "", &mut reasons);
    match reasons.is_empty() {
        true => Ok(()),
        false => Err(Flow::Throw(model::invalid(it, reasons)?)),
    }
}

// ---------- a project ----------

/// `testEnv(NAME = "value")` of a project's `config.nuc`: the environment its tests run with.
pub fn test_env(it: &Interp, config: &'static File) {
    for item in &config.items {
        if let Item::Stmt(Stmt::Expr(Expr { kind: ExprKind::Call { callee, args, .. }, .. })) = item
            && matches!(&callee.kind, ExprKind::Name(name) if name == "testEnv")
        {
            for arg in args {
                if let (Some(name), Ok(value)) = (&arg.name, it.eval_const(&arg.value)) {
                    it.app.env.write().unwrap().insert(name.name.clone(), value.display());
                }
            }
        }
    }
}

/// Runs the project's tests, each with a new app and its database in memory; whether all passed.
pub fn run_tests(it: &Interp) -> bool {
    it.app.testing.store(true, Ordering::Relaxed);
    let mut suites: Vec<&'static Class> = it.program.classes.values().filter(|c| c.word == "tests").collect();
    suites.sort_by_key(|c| c.name);
    let (mut passed, mut failed) = (0, 0);
    for class in suites {
        let mut tests: Vec<&'static Decl> =
            class.methods.values().copied().filter(|d| decorator(&d.decorators, "test").is_some()).collect();
        tests.sort_by_key(|d| d.span.start);
        for decl in tests {
            let what = decorator(&decl.decorators, "test")
                .and_then(|d| decorator_arg(it, d, 0, "name"))
                .map_or(decl.name.name.clone(), |n| n.display());
            it.app.reset();
            let done = it
                .construct(class, Args::default())
                .and_then(|suite| match suite {
                    Value::Object(suite) => it.call_decl(decl, Some(suite), Some(class), Args::default(), true),
                    other => Ok(other),
                })
                .and_then(|v| it.wait(v));
            match done {
                Err(Flow::Throw(error)) => {
                    failed += 1;
                    let message = match &error {
                        Value::Object(e) => e.get("message").map(|m| m.display()).unwrap_or_default(),
                        other => other.display(),
                    };
                    println!("FAIL  {}: {what}: {message}", class.name);
                }
                _ => {
                    passed += 1;
                    println!("ok    {}: {what}", class.name);
                }
            }
        }
    }
    println!("{passed} passed, {failed} failed");
    failed == 0
}

/// Starts the project's app and serves it until its server stops.
#[cfg(not(target_family = "wasm"))]
pub fn start(it: &Interp, port: i64, host: &str) -> Result<(), Value> {
    let served = (|| {
        // the connections are opened at start: a wrong one stops the app here, not at its first request
        if config(it)?.is_some_and(|c| c.get("connections").is_some()) {
            let has_database = it.program.classes.values().any(|c| c.word == "entity");
            if has_database {
                database(it)?;
            }
        }
        web::serve(it, port, host)
    })();
    match served {
        Ok(Value::Object(server)) => {
            let port = server.get("port").map(|p| p.display()).unwrap_or_default();
            println!("listening on http://{host}:{port}");
            crate::library::http::wait_all();
            Ok(())
        }
        Err(Flow::Throw(error)) => Err(error),
        _ => Ok(()),
    }
}
