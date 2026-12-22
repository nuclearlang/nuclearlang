//! Entities and repositories: the tables of an app, the rows as objects, the queries a repository builds.

use super::db::{Db, Flavor, Refusal, Sql};
use super::{class_of, database, decorator, decorator_arg, error_of, put, snake};
use crate::interp::{Flow, Interp};
use crate::program::Class;
use crate::value::*;
use nuclear_syntax::ast::*;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

pub const BUILDERS: [&str; 5] = ["where", "orderBy", "limit", "offset", "relations"];
pub const RUNNERS: [&str; 7] = ["getOne", "getMany", "paginate", "count", "exists", "update", "delete"];
pub const CRUD: [&str; 4] = ["find", "findAll", "save", "remove"];

/// The most rows of a page.
const MAX_PAGE: i64 = 100;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Int,
    /// A text of at most that many characters.
    Text(i64),
    Bool,
    Double,
    Date,
    /// An exact number, kept as its text: a whole one of 64 bits, or a decimal of `precision` digits, `scale` of
    /// them decimals.
    Exact {
        whole: bool,
        precision: i64,
        scale: i64,
    },
}

#[derive(PartialEq)]
enum Clock {
    None,
    Created,
    Updated,
}

struct Col {
    name: &'static str,
    kind: Kind,
    nullable: bool,
    unique: bool,
    default: Option<&'static Expr>,
    clock: Clock,
}

#[derive(PartialEq)]
enum Way {
    ManyToOne,
    OneToMany,
    ManyToMany,
    OneToOne,
}

struct Rel {
    name: &'static str,
    way: Way,
    target: &'static Class,
    inverse: Option<String>,
    on_delete: Option<String>,
    /// The side with `@joinTable` or `@joinColumn`.
    owner: bool,
    /// The field that keeps the other row's key (`projectId` of `project`).
    column: Option<&'static str>,
}

impl Rel {
    /// This row points to one row of the target by its own column.
    fn points(&self) -> bool {
        self.way == Way::ManyToOne || (self.way == Way::OneToOne && self.owner)
    }
}

/// What the interpreter knows of an entity: its table, its columns, its relations.
pub struct Meta {
    class: &'static Class,
    table: String,
    key: &'static str,
    generated: bool,
    cols: Vec<Col>,
    rels: Vec<Rel>,
}

impl Meta {
    fn col(&self, name: &str) -> Option<&Col> {
        self.cols.iter().find(|c| c.name == name)
    }

    fn key_col(&self) -> &Col {
        self.col(self.key).unwrap_or(&self.cols[0])
    }

    /// The columns of a `SELECT`, each after `prefix`.
    fn columns(&self, prefix: &str, flavor: Flavor) -> String {
        // PostgreSQL gives each column as its text: one way to read every type
        let cast = if flavor == Flavor::Postgres { "::text" } else { "" };
        self.cols.iter().map(|c| format!("{prefix}\"{}\"{cast}", c.name)).collect::<Vec<_>>().join(", ")
    }

    fn object(&self, row: &[Sql]) -> Arc<Object> {
        let fields = self.cols.iter().zip(row).map(|(c, v)| (c.name, from_sql(c, v))).collect();
        Arc::new(Object { class: self.class, fields: RwLock::new(fields) })
    }
}

pub fn refused(it: &Interp, refusal: Refusal) -> Flow {
    match refusal {
        // never the database's own words: they name a constraint, a column, a value
        Refusal::Integrity => match error_of(it, "IntegrityViolation", "conflict") {
            Ok(error) => Flow::Throw(error),
            Err(flow) => flow,
        },
        // the transaction that holds this statement may run again (`super::transaction`)
        Refusal::Busy => match error_of(it, "TransactionConflict", "the database is busy") {
            Ok(error) => Flow::Throw(error),
            Err(flow) => flow,
        },
        Refusal::Other(message) => it.error(message),
    }
}

fn meta_of(it: &Interp, class: &'static Class) -> R<Arc<Meta>> {
    if let Some(meta) = it.app.metas.read().unwrap().get(class.name) {
        return Ok(meta.clone());
    }
    let table = decorator(&class.decl.decorators, "entity")
        .and_then(|d| decorator_arg(it, d, 0, "name"))
        .map_or_else(|| snake(class.name), |n| n.display());
    let mut meta = Meta { class, table, key: "", generated: false, cols: Vec::new(), rels: Vec::new() };
    let field_named = |name: &str| class.fields.iter().find(|f| f.name.name == name).map(|f| f.name.name.as_str());
    for f in &class.fields {
        let name = f.name.name.as_str();
        let ways = [
            ("manyToOne", Way::ManyToOne),
            ("oneToMany", Way::OneToMany),
            ("manyToMany", Way::ManyToMany),
            ("oneToOne", Way::OneToOne),
        ];
        if let Some((d, way)) = ways.into_iter().find_map(|(word, way)| Some((decorator(&f.decorators, word)?, way))) {
            let Some(target) = f.ty.as_ref().and_then(|t| class_of(it, t)) else {
                return Err(it.error(format!("{}.{name} is a relation to no entity", class.name)));
            };
            let text = |arg: &str| decorator_arg(it, d, usize::MAX, arg).map(|v| v.display());
            let owner = f.decorators.iter().any(|d| d.name == "joinTable" || d.name == "joinColumn");
            let mut rel =
                Rel { name, way, target, inverse: text("inverse"), on_delete: text("onDelete"), owner, column: None };
            if rel.points() {
                rel.column = field_named(&format!("{name}Id"));
                if rel.column.is_none() {
                    return Err(it.error(format!("{}.{name} needs the field {name}Id", class.name)));
                }
            }
            meta.rels.push(rel);
            continue;
        }
        let column = decorator(&f.decorators, "column");
        let primary = decorator(&f.decorators, "primary");
        let number =
            |d: Option<&'static Decorator>, arg: &str| match d.and_then(|d| decorator_arg(it, d, usize::MAX, arg)) {
                Some(Value::Int(n)) => Some(n),
                _ => None,
            };
        let flag = |d: Option<&'static Decorator>, arg: &str| {
            d.and_then(|d| decorator_arg(it, d, usize::MAX, arg)).is_some_and(|v| v.truthy())
        };
        let (ty, nullable) = match f.ty.as_ref().map(|t| &t.kind) {
            Some(TypeKind::Nullable(inner)) => (Some(&inner.kind), true),
            other => (other, f.optional),
        };
        let kind = match ty {
            Some(TypeKind::Named { name, .. }) => match name.as_str() {
                "int" => Kind::Int,
                "boolean" => Kind::Bool,
                "double" => Kind::Double,
                "DateTime" => Kind::Date,
                "bigint" => Kind::Exact { whole: true, precision: 0, scale: 0 },
                "bigdouble" => Kind::Exact {
                    whole: false,
                    precision: number(column, "precision").unwrap_or(30),
                    scale: number(column, "scale").unwrap_or(10),
                },
                "string" => Kind::Text(number(column, "length").or(number(primary, "length")).unwrap_or(255)),
                other => {
                    return Err(it.error(format!(
                        "{}.{name}: a column of type {other} is not built into the interpreter yet",
                        class.name
                    )));
                }
            },
            _ => return Err(it.error(format!("{}.{name} is not a column: its type is none of a column's", class.name))),
        };
        if primary.is_some() {
            meta.key = name;
            meta.generated = flag(primary, "generated");
        }
        let clock = match (decorator(&f.decorators, "created"), decorator(&f.decorators, "updated")) {
            (Some(_), _) => Clock::Created,
            (_, Some(_)) => Clock::Updated,
            _ => Clock::None,
        };
        let nullable = (nullable || flag(column, "nullable")) && primary.is_none() && clock == Clock::None;
        meta.cols.push(Col {
            name,
            kind,
            nullable,
            unique: flag(column, "unique"),
            default: f.default.as_ref(),
            clock,
        });
    }
    if meta.key.is_empty() {
        return Err(it.error(format!("the entity {} has no @primary field", class.name)));
    }
    let meta = Arc::new(meta);
    it.app.metas.write().unwrap().insert(class.name, meta.clone());
    Ok(meta)
}

// ---------- values ----------

const DATE: &str = "%Y-%m-%d %H:%M:%S%.6f";

/// The text an exact column keeps: a whole number of 64 bits, or a decimal with exactly the column's decimals.
/// None: the column cannot hold the value (it is never rounded or cut).
fn exact_text(kind: Kind, v: &Value) -> Option<String> {
    use crate::library::exact::coerce;
    let Kind::Exact { whole, precision, scale } = kind else { return None };
    if whole {
        return match coerce(v.clone(), "bigint") {
            Value::BigInt(n) => i64::try_from(&*n).ok().map(|n| n.to_string()),
            _ => None,
        };
    }
    let Value::BigDouble(d) = coerce(v.clone(), "bigdouble") else { return None };
    let text = d.text();
    let (int, decimals) = text.split_once('.').unwrap_or((&text, ""));
    let decimals = decimals.trim_end_matches('0');
    let digits = int.trim_start_matches('-').trim_start_matches('0').len() as i64;
    if decimals.len() as i64 > scale || digits > precision - scale {
        return None;
    }
    match scale {
        0 => Some(int.to_string()),
        _ => Some(format!("{int}.{decimals:0<width$}", width = scale as usize)),
    }
}

fn to_sql(col: &Col, v: &Value) -> Sql {
    match v {
        Value::Null => Sql::Null,
        _ if matches!(col.kind, Kind::Exact { .. }) => {
            Sql::Text(exact_text(col.kind, v).unwrap_or_else(|| v.display()))
        }
        Value::Bool(b) => Sql::Int(*b as i64),
        Value::Int(i) if col.kind == Kind::Double => Sql::Real(*i as f64),
        Value::Int(i) => Sql::Int(*i),
        Value::Double(d) => Sql::Real(*d),
        Value::Date { millis, .. } => match chrono::DateTime::from_timestamp_millis(*millis) {
            Some(instant) => Sql::Text(instant.format(DATE).to_string()),
            None => Sql::Null,
        },
        other => Sql::Text(other.display()),
    }
}

fn from_sql(col: &Col, v: &Sql) -> Value {
    match (col.kind, v) {
        (_, Sql::Null) => Value::Null,
        (Kind::Exact { whole, .. }, _) => {
            let text = match v {
                Sql::Text(t) => t.clone(),
                Sql::Int(i) => i.to_string(),
                Sql::Real(d) => d.to_string(),
                Sql::Null => String::new(),
            };
            // the value as `toString()` writes it: no zeros after its last decimal, but one
            let text = match text.split_once('.') {
                Some((int, decimals)) if !whole => format!("{int}.{:0<1}", decimals.trim_end_matches('0')),
                _ => text,
            };
            let read = crate::library::exact::literal(&text, false, if whole { "bigint" } else { "bigdouble" });
            read.unwrap_or(Value::Null)
        }
        (Kind::Bool, Sql::Int(i)) => Value::Bool(*i != 0),
        (Kind::Bool, Sql::Text(t)) => Value::Bool(matches!(t.as_str(), "true" | "t" | "1")),
        (Kind::Int, Sql::Text(t)) => t.parse().map_or(Value::Null, Value::Int),
        (Kind::Double, Sql::Text(t)) => t.parse().map_or(Value::Null, Value::Double),
        (Kind::Double, Sql::Int(i)) => Value::Double(*i as f64),
        // the instant, read back as UTC (a row written by SQL has the database's clock, in whole seconds)
        (Kind::Date, Sql::Text(t)) => match chrono::NaiveDateTime::parse_from_str(
            t.trim_end_matches("+00:00").trim_end_matches("+00"),
            "%Y-%m-%d %H:%M:%S%.f",
        ) {
            Ok(instant) => Value::Date { millis: instant.and_utc().timestamp_millis(), utc: true },
            Err(_) => Value::Null,
        },
        (_, Sql::Int(i)) => Value::Int(*i),
        (_, Sql::Real(d)) => Value::Double(*d),
        (_, Sql::Text(t)) => Value::str(t),
    }
}

/// A default written in the entity, as SQL writes it.
fn literal(it: &Interp, col: &Col, flavor: Flavor) -> Option<String> {
    Some(match it.eval_const(col.default?).ok()? {
        Value::Bool(b) if flavor == Flavor::Postgres => b.to_string(),
        Value::Bool(b) => (b as i64).to_string(),
        Value::Int(i) => i.to_string(),
        Value::Double(d) => d.to_string(),
        Value::Str(s) => format!("'{}'", s.replace('\'', "''")),
        _ => return None,
    })
}

// ---------- the tables ----------

/// The join table of a many-to-many relation: its name, this side's column, the other side's.
fn join_of(it: &Interp, meta: &Meta, rel: &Rel) -> R<(String, String, String)> {
    let target = meta_of(it, rel.target)?;
    let table = match (&rel.inverse, rel.owner) {
        (_, true) => format!("{}_{}", meta.table, rel.name),
        (Some(inverse), false) => format!("{}_{inverse}", target.table),
        (None, false) => {
            return Err(it.error(format!("{}.{} needs @joinTable or an inverse", meta.class.name, rel.name)));
        }
    };
    Ok((table, format!("{}_id", snake(meta.class.name)), format!("{}_id", snake(target.class.name))))
}

/// The type of a column on each database (the backend's reference, §2.1).
fn sql_type(kind: Kind, flavor: Flavor) -> String {
    use Flavor::*;
    match (kind, flavor) {
        (Kind::Int, _) => "INTEGER".to_string(),
        // a VARCHAR while it holds that many characters of any alphabet, then the text type that does
        (Kind::Text(n), Postgres) if n > 10_485_760 => "TEXT".to_string(),
        (Kind::Text(n), MySql) if n > 4_194_303 => "LONGTEXT".to_string(),
        (Kind::Text(n), MySql) if n > 16_383 => "MEDIUMTEXT".to_string(),
        (Kind::Text(n), _) => format!("VARCHAR({n})"),
        (Kind::Bool, _) => "BOOLEAN".to_string(),
        (Kind::Double, Sqlite) => "FLOAT".to_string(),
        (Kind::Double, Postgres) => "DOUBLE PRECISION".to_string(),
        (Kind::Double, MySql) => "DOUBLE".to_string(),
        (Kind::Date, Postgres) => "TIMESTAMP WITH TIME ZONE".to_string(),
        (Kind::Date, _) => "DATETIME(6)".to_string(),
        (Kind::Exact { whole: true, .. }, Sqlite) => "EXACT TEXT".to_string(),
        (Kind::Exact { whole: true, .. }, _) => "BIGINT".to_string(),
        (Kind::Exact { precision, scale, .. }, Sqlite) => format!("EXACT TEXT({precision},{scale})"),
        (Kind::Exact { precision, scale, .. }, Postgres) => format!("NUMERIC({precision}, {scale})"),
        (Kind::Exact { precision, scale, .. }, MySql) => format!("DECIMAL({precision}, {scale})"),
    }
}

/// The entities in an order a database can create them: one after those it points to.
fn entities(it: &Interp) -> R<Vec<Arc<Meta>>> {
    let mut classes: Vec<&'static Class> = it.program.classes.values().filter(|c| c.word == "entity").collect();
    classes.sort_by_key(|c| c.name);
    let mut left = classes.into_iter().map(|c| meta_of(it, c)).collect::<R<Vec<Arc<Meta>>>>()?;
    let mut ordered: Vec<Arc<Meta>> = Vec::new();
    while !left.is_empty() {
        let ready = |m: &Arc<Meta>| {
            let placed =
                |r: &Rel| r.target.name == m.class.name || ordered.iter().any(|o| o.class.name == r.target.name);
            m.rels.iter().filter(|r| r.column.is_some()).all(placed)
        };
        // two entities that point to each other: the order written
        let next = left.iter().position(ready).unwrap_or(0);
        ordered.push(left.remove(next));
    }
    Ok(ordered)
}

/// Removes the table of every entity: a test starts with none.
pub fn drop_tables(it: &Interp, db: &Db) -> R<()> {
    let mut statements = Vec::new();
    let cascade = if db.flavor == Flavor::Postgres { " CASCADE" } else { "" };
    for meta in entities(it)?.iter().rev() {
        for rel in meta.rels.iter().filter(|r| r.way == Way::ManyToMany && r.owner) {
            statements.insert(0, format!("DROP TABLE IF EXISTS \"{}\"{cascade}", join_of(it, meta, rel)?.0));
        }
        statements.push(format!("DROP TABLE IF EXISTS \"{}\"{cascade}", meta.table));
    }
    if db.flavor == Flavor::MySql {
        statements.insert(0, "SET FOREIGN_KEY_CHECKS = 0".to_string());
        statements.push("SET FOREIGN_KEY_CHECKS = 1".to_string());
    }
    statements.iter().try_for_each(|s| db.run(s, &[]).map(|_| ()).map_err(|e| refused(it, e)))
}

/// Creates the table of every entity that has none (`createTables`: development and tests).
pub fn create_tables(it: &Interp, db: &Db) -> R<()> {
    let flavor = db.flavor;
    let mut joins = Vec::new();
    for meta in entities(it)? {
        let mut lines = Vec::new();
        for c in &meta.cols {
            let mut line = format!("\"{}\" {}", c.name, sql_type(c.kind, flavor));
            if c.name == meta.key {
                line = match (meta.generated && c.kind == Kind::Int, flavor) {
                    (true, Flavor::Sqlite) => format!("{line} PRIMARY KEY AUTOINCREMENT"),
                    (true, Flavor::Postgres) => format!("\"{}\" SERIAL PRIMARY KEY", c.name),
                    (true, Flavor::MySql) => format!("{line} PRIMARY KEY AUTO_INCREMENT"),
                    (false, _) => format!("{line} PRIMARY KEY"),
                };
            } else {
                if !c.nullable {
                    line.push_str(" NOT NULL");
                }
                if c.unique {
                    line.push_str(" UNIQUE");
                }
                if c.clock != Clock::None {
                    line.push_str(if flavor == Flavor::MySql {
                        " DEFAULT CURRENT_TIMESTAMP(6)"
                    } else {
                        " DEFAULT CURRENT_TIMESTAMP"
                    });
                } else if let Some(default) = literal(it, c, flavor) {
                    line.push_str(&format!(" DEFAULT {default}"));
                }
            }
            lines.push(line);
        }
        for rel in &meta.rels {
            let target = meta_of(it, rel.target)?;
            if let Some(column) = rel.column {
                let mut line = format!("FOREIGN KEY(\"{column}\") REFERENCES \"{}\"(\"{}\")", target.table, target.key);
                match rel.on_delete.as_deref() {
                    Some(rule @ ("cascade" | "set null" | "restrict")) => {
                        line.push_str(&format!(" ON DELETE {}", rule.to_uppercase()))
                    }
                    Some(other) => return Err(it.error(format!("onDelete = \"{other}\" is not a rule"))),
                    None => {}
                }
                lines.push(line);
            }
            if rel.way == Way::ManyToMany && rel.owner {
                let (table, mine, theirs) = join_of(it, &meta, rel)?;
                // MySQL reads a key written beside its column and does not keep it: each is a line of its own
                let side =
                    |column: &str, m: &Meta| format!("\"{column}\" {} NOT NULL", sql_type(m.key_col().kind, flavor));
                let points = |column: &str, m: &Meta| {
                    format!("FOREIGN KEY(\"{column}\") REFERENCES \"{}\"(\"{}\") ON DELETE CASCADE", m.table, m.key)
                };
                joins.push(format!(
                    "CREATE TABLE IF NOT EXISTS \"{table}\" ({}, {}, PRIMARY KEY(\"{mine}\", \"{theirs}\"), {}, {})",
                    side(&mine, &meta),
                    side(&theirs, &target),
                    points(&mine, &meta),
                    points(&theirs, &target)
                ));
            }
        }
        let create = format!("CREATE TABLE IF NOT EXISTS \"{}\" ({})", meta.table, lines.join(", "));
        db.run(&create, &[]).map_err(|e| refused(it, e))?;
    }
    // a join table points to two tables: after every entity's
    joins.iter().try_for_each(|join| db.run(join, &[]).map(|_| ()).map_err(|e| refused(it, e)))
}

// ---------- reading ----------

fn marks(n: usize) -> String {
    vec!["?"; n].join(", ")
}

fn fetch(it: &Interp, db: &Db, meta: &Meta, tail: &str, params: &[Sql]) -> R<Vec<Arc<Object>>> {
    let sql = format!("SELECT {} FROM \"{}\"{tail}", meta.columns("", db.flavor), meta.table);
    let rows = db.rows(&sql, params).map_err(|e| refused(it, e))?;
    Ok(rows.iter().map(|r| meta.object(r)).collect())
}

fn key_of(o: &Object, field: &str) -> Value {
    o.get(field).unwrap_or(Value::Null)
}

/// Loads a relation of `rows` (`"tasks"`, `"tasks.tags"`): the other relations stay out of them.
fn load(it: &Interp, db: &Db, meta: &Meta, rows: &[Arc<Object>], path: &str) -> R<()> {
    if rows.is_empty() {
        return Ok(());
    }
    let (part, rest) = path.split_once('.').map_or((path, None), |(a, b)| (a, Some(b)));
    let Some(rel) = meta.rels.iter().find(|r| r.name == part) else {
        return Err(it.error(format!("{} has no relation '{part}'", meta.class.name)));
    };
    let target = meta_of(it, rel.target)?;
    let keys_of = |field: &str| {
        let mut seen = HashMap::new();
        for row in rows {
            let key = key_of(row, field);
            if !key.is_null() {
                seen.entry(key.display()).or_insert(key);
            }
        }
        seen.into_values().collect::<Vec<Value>>()
    };
    let children: Vec<Arc<Object>> = if let Some(column) = rel.column.filter(|_| rel.points()) {
        let keys = keys_of(column);
        let params: Vec<Sql> = keys.iter().map(|k| to_sql(target.key_col(), k)).collect();
        let found = fetch(it, db, &target, &format!(" WHERE \"{}\" IN ({})", target.key, marks(keys.len())), &params)?;
        let by_key: HashMap<String, &Arc<Object>> =
            found.iter().map(|o| (key_of(o, target.key).display(), o)).collect();
        for row in rows {
            let one = by_key.get(&key_of(row, column).display()).map(|o| Value::Object((*o).clone()));
            put(row, rel.name, one.unwrap_or(Value::Null));
        }
        found
    } else if rel.way == Way::ManyToMany {
        let (table, mine, theirs) = join_of(it, meta, rel)?;
        let keys = keys_of(meta.key);
        let params: Vec<Sql> = keys.iter().map(|k| to_sql(meta.key_col(), k)).collect();
        let sql = format!(
            "SELECT j.\"{mine}\", {} FROM \"{}\" t JOIN \"{table}\" j ON j.\"{theirs}\" = t.\"{}\" WHERE j.\"{mine}\" IN ({}) ORDER BY t.\"{}\"",
            target.columns("t.", db.flavor),
            target.table,
            target.key,
            marks(keys.len()),
            target.key
        );
        let found = db.rows(&sql, &params).map_err(|e| refused(it, e))?;
        let mut groups: HashMap<String, Vec<Value>> = HashMap::new();
        let mut children = Vec::new();
        for row in &found {
            let child = target.object(&row[1..]);
            groups.entry(from_sql(meta.key_col(), &row[0]).display()).or_default().push(Value::Object(child.clone()));
            children.push(child);
        }
        for row in rows {
            let list = groups.get(&key_of(row, meta.key).display()).cloned().unwrap_or_default();
            put(row, rel.name, Value::list(list));
        }
        children
    } else {
        // the rows of the target whose relation `inverse` points here
        let inverse = rel.inverse.as_deref().unwrap_or("");
        let Some(column) = target.rels.iter().find(|r| r.name == inverse).and_then(|r| r.column) else {
            return Err(it.error(format!("{}.{} has no inverse in {}", meta.class.name, rel.name, target.class.name)));
        };
        let keys = keys_of(meta.key);
        let params: Vec<Sql> = keys.iter().map(|k| to_sql(meta.key_col(), k)).collect();
        let tail = format!(" WHERE \"{column}\" IN ({}) ORDER BY \"{}\"", marks(keys.len()), target.key);
        let found = fetch(it, db, &target, &tail, &params)?;
        for row in rows {
            let mine = key_of(row, meta.key).display();
            let mut own =
                found.iter().filter(|o| key_of(o, column).display() == mine).map(|o| Value::Object(o.clone()));
            let value =
                if rel.way == Way::OneToOne { own.next().unwrap_or(Value::Null) } else { Value::list(own.collect()) };
            put(row, rel.name, value);
        }
        found
    };
    match rest {
        Some(rest) => load(it, db, &target, &children, rest),
        None => Ok(()),
    }
}

// ---------- the query ----------

/// What the lines of a query said.
struct Asked {
    filters: Vec<(String, Value)>,
    orders: Vec<(String, bool)>,
    loads: Vec<String>,
    max: Option<i64>,
    skip: Option<i64>,
}

fn asked(it: &Interp, query: &Object) -> R<Asked> {
    let list = |name: &str| it.items(&query.get(name).unwrap_or(Value::Null));
    let pairs = |name: &str| -> R<Vec<(String, Value)>> {
        let mut out = Vec::new();
        for pair in list(name)? {
            let pair = it.items(&pair)?;
            out.push((pair[0].display(), pair[1].clone()));
        }
        Ok(out)
    };
    let number = |name: &str| match query.get(name) {
        Some(Value::Int(n)) => Some(n),
        _ => None,
    };
    Ok(Asked {
        filters: pairs("filters")?,
        orders: pairs("orders")?.into_iter().map(|(field, desc)| (field, desc.truthy())).collect(),
        loads: list("loads")?.iter().map(|l| l.display()).collect(),
        max: number("max"),
        skip: number("skip"),
    })
}

/// A column of the entity by the name the program wrote: never a relation, never another text.
fn column<'a>(it: &Interp, meta: &'a Meta, field: &str) -> R<&'a Col> {
    // the name is not in the message: it may be a client's text
    meta.col(field).ok_or_else(|| it.error(format!("{} has no column of that name", meta.class.name)))
}

/// A column where it is compared or sorted: an exact one by its value.
fn ordered(col: &Col, flavor: Flavor) -> String {
    match (col.kind, flavor) {
        // SQLite keeps it as a text: the interpreter's collation compares its value
        (Kind::Exact { .. }, Flavor::Sqlite) => format!("\"{}\" COLLATE EXACT", col.name),
        _ => format!("\"{}\"", col.name),
    }
}

/// The place of a value compared with a column.
fn mark(col: &Col, flavor: Flavor) -> &'static str {
    match (col.kind, flavor) {
        // MySQL would compare a text and a decimal as two rounded numbers
        (Kind::Exact { whole: false, .. }, Flavor::MySql) => "CAST(? AS DECIMAL(65, 30))",
        _ => "?",
    }
}

fn filter(it: &Interp, meta: &Meta, filters: &[(String, Value)], flavor: Flavor) -> R<(String, Vec<Sql>)> {
    let (mut parts, mut params) = (Vec::new(), Vec::new());
    for (field, value) in filters {
        let col = column(it, meta, field)?;
        let (name, q) = (ordered(col, flavor), mark(col, flavor));
        let (op, value, other) = match value {
            Value::Object(o) if o.class.name == "Condition" => (
                o.get("op").map(|v| v.display()).unwrap_or_default(),
                o.get("value").unwrap_or(Value::Null),
                o.get("other").unwrap_or(Value::Null),
            ),
            plain => ("eq".to_string(), plain.clone(), Value::Null),
        };
        // `%`, `_` and `/` of a text a client sent are characters, never wildcards
        let held = || {
            let text = value.display().replace('/', "//").replace('%', "/%").replace('_', "/_");
            Sql::Text(format!("%{text}%"))
        };
        let part = match op.as_str() {
            "eq" | "ne" if value.is_null() => format!("{name} IS {}NULL", if op == "ne" { "NOT " } else { "" }),
            "isNull" => format!("{name} IS NULL"),
            "eq" | "ne" | "gt" | "gte" | "lt" | "lte" => {
                params.push(to_sql(col, &value));
                let sign = match op.as_str() {
                    "eq" => "=",
                    "ne" => "<>",
                    "gt" => ">",
                    "gte" => ">=",
                    "lt" => "<",
                    _ => "<=",
                };
                format!("{name} {sign} {q}")
            }
            "like" => {
                params.push(to_sql(col, &value));
                format!("{name} LIKE ?")
            }
            "ilike" => {
                params.push(to_sql(col, &value));
                format!("lower({name}) LIKE lower(?)")
            }
            "contains" => {
                params.push(held());
                format!("{name} LIKE ? ESCAPE '/'")
            }
            "icontains" => {
                params.push(held());
                format!("lower({name}) LIKE lower(?) ESCAPE '/'")
            }
            "oneOf" => {
                let values = it.items(&value)?;
                params.extend(values.iter().map(|v| to_sql(col, v)));
                format!("{name} IN ({})", vec![q; values.len()].join(", "))
            }
            "between" => {
                params.push(to_sql(col, &value));
                params.push(to_sql(col, &other));
                format!("{name} BETWEEN {q} AND {q}")
            }
            other => return Err(it.error(format!("{other} is not a condition of where"))),
        };
        parts.push(part);
    }
    let sql = if parts.is_empty() { String::new() } else { format!(" WHERE {}", parts.join(" AND ")) };
    Ok((sql, params))
}

fn entity_of(it: &Interp, repository: &'static Class) -> R<&'static Class> {
    let named = decorator(&repository.decl.decorators, "repository").and_then(|d| decorator_arg(it, d, 0, "entity"));
    let class = match named {
        Some(Value::Class(class)) => Some(class),
        _ => repository.name.strip_suffix("Repository").and_then(|name| it.program.classes.get(name)),
    };
    match class {
        Some(class) if class.word == "entity" => Ok(class),
        _ => Err(it.error(format!("the repository {} works on no entity of the project", repository.name))),
    }
}

fn append(it: &Interp, query: &Object, list: &str, items: Vec<Value>) -> R<()> {
    match query.get(list) {
        Some(Value::List(l)) => {
            l.write().unwrap().extend(items);
            Ok(())
        }
        _ => Err(it.error("not a query")),
    }
}

pub fn query_method(it: &Interp, query: &Arc<Object>, name: &str, args: Args) -> R {
    let Some(Value::Object(repository)) = query.get("repository") else { return Err(it.error("not a query")) };
    if CRUD.contains(&name) {
        return repository_method(it, &repository, name, args);
    }
    let first = args.pos.first().cloned().unwrap_or(Value::Null);
    match name {
        "where" => {
            let Value::Map(conditions) = &first else { return Err(it.error("where takes a map of conditions")) };
            let pairs =
                conditions.read().unwrap().values().map(|(k, v)| Value::list(vec![k.clone(), v.clone()])).collect();
            append(it, query, "filters", pairs)?;
        }
        "orderBy" => {
            let desc = args.get(1, "desc").is_some_and(|d| d.truthy());
            append(it, query, "orders", vec![Value::list(vec![first, Value::Bool(desc)])])?;
        }
        "limit" => put(query, "max", first),
        "offset" => put(query, "skip", first),
        "relations" => append(it, query, "loads", args.pos)?,
        _ => return run(it, query, repository.class, name, args),
    }
    Ok(Value::Object(query.clone()))
}

fn run(it: &Interp, query: &Object, repository: &'static Class, name: &str, args: Args) -> R {
    let meta = meta_of(it, entity_of(it, repository)?)?;
    let db = database(it)?;
    let mut asked = asked(it, query)?;
    let (condition, params) = filter(it, &meta, &asked.filters, db.flavor)?;
    let count = |db: &Db| -> R<i64> {
        let sql = format!("SELECT count(*) FROM \"{}\"{condition}", meta.table);
        match db.rows(&sql, &params).map_err(|e| refused(it, e))?.first().and_then(|r| r.first()) {
            Some(Sql::Int(n)) => Ok(*n),
            Some(Sql::Text(n)) => Ok(n.parse().unwrap_or(0)),
            _ => Ok(0),
        }
    };
    let many = |db: &Db, asked: &Asked| -> R<Vec<Arc<Object>>> {
        let mut tail = condition.clone();
        let mut orders = Vec::new();
        for (field, desc) in &asked.orders {
            orders.push(format!(
                "{}{}",
                ordered(column(it, &meta, field)?, db.flavor),
                if *desc { " DESC" } else { "" }
            ));
        }
        if !orders.is_empty() {
            tail.push_str(&format!(" ORDER BY {}", orders.join(", ")));
        }
        if asked.max.is_some() || asked.skip.is_some() {
            let skip = asked.skip.unwrap_or(0);
            tail.push_str(&match (asked.max, db.flavor) {
                (Some(max), _) => format!(" LIMIT {max} OFFSET {skip}"),
                (None, Flavor::Sqlite) => format!(" LIMIT -1 OFFSET {skip}"),
                (None, Flavor::Postgres) => format!(" OFFSET {skip}"),
                (None, Flavor::MySql) => format!(" LIMIT 18446744073709551615 OFFSET {skip}"),
            });
        }
        let rows = fetch(it, db, &meta, &tail, &params)?;
        for path in &asked.loads {
            load(it, db, &meta, &rows, path)?;
        }
        Ok(rows)
    };
    let objects = |rows: Vec<Arc<Object>>| Value::list(rows.into_iter().map(Value::Object).collect());
    match name {
        "getMany" => Ok(objects(many(&db, &asked)?)),
        "getOne" => {
            asked.max = Some(1);
            match many(&db, &asked)?.into_iter().next() {
                Some(found) => Ok(Value::ok(Value::Object(found))),
                None => Ok(Value::err(error_of(it, "NotFound", format!("{} not found", meta.class.name))?)),
            }
        }
        "count" => count(&db).map(Value::Int),
        "exists" => Ok(Value::Bool(count(&db)? > 0)),
        "paginate" => {
            let number = |i: usize, name: &str, default: i64| match args.get(i, name) {
                Some(Value::Int(n)) => *n,
                _ => default,
            };
            let (page, size) = (number(0, "page", 1).max(1), number(1, "size", 20).clamp(1, MAX_PAGE));
            let total = count(&db)?;
            (asked.max, asked.skip) = (Some(size), Some((page - 1) * size));
            let items = objects(many(&db, &asked)?);
            let pages = (total + size - 1) / size;
            let Some(class) = it.program.classes.get("Page") else { return Err(it.error("Page is not defined")) };
            let numbers = [page, size, total, pages].into_iter().map(Value::Int);
            it.construct(class, Args::of(std::iter::once(items).chain(numbers).collect()))
        }
        "update" => {
            let Some(Value::Map(values)) = args.pos.first() else {
                return Err(it.error("update takes a map of values"));
            };
            let (mut sets, mut all) = (Vec::new(), Vec::new());
            for (field, value) in values.read().unwrap().values() {
                let col = column(it, &meta, &field.display())?;
                fits(it, col, value)?;
                sets.push(format!("\"{}\" = ?", col.name));
                all.push(to_sql(col, value));
            }
            all.extend(params.iter().cloned());
            let sql = format!("UPDATE \"{}\" SET {}{condition}", meta.table, sets.join(", "));
            db.run(&sql, &all).map(|n| Value::Int(n as i64)).map_err(|e| refused(it, e))
        }
        "delete" => {
            let sql = format!("DELETE FROM \"{}\"{condition}", meta.table);
            db.run(&sql, &params).map(|n| Value::Int(n as i64)).map_err(|e| refused(it, e))
        }
        _ => Err(it.error(format!("a query has no method {name}"))),
    }
}

// ---------- the repository ----------

/// A text longer than its column is never written, on any database: characters are counted, not bytes.
fn fits(it: &Interp, col: &Col, value: &Value) -> R<()> {
    match (col.kind, value) {
        (Kind::Text(max), Value::Str(s)) if s.chars().count() as i64 > max => Err(refused(it, Refusal::Integrity)),
        (Kind::Exact { .. }, v) if !v.is_null() && exact_text(col.kind, v).is_none() => {
            Err(refused(it, Refusal::Integrity))
        }
        _ => Ok(()),
    }
}

pub fn repository_method(it: &Interp, repository: &Arc<Object>, name: &str, args: Args) -> R {
    if !CRUD.contains(&name) {
        let Value::Object(query) = super::query(it, repository)? else { return Err(it.error("not a query")) };
        return query_method(it, &query, name, args);
    }
    let meta = meta_of(it, entity_of(it, repository.class)?)?;
    let db = database(it)?;
    let first = args.pos.first().cloned().unwrap_or(Value::Null);
    let by_key =
        |key: &Value| fetch(it, &db, &meta, &format!(" WHERE \"{}\" = ?", meta.key), &[to_sql(meta.key_col(), key)]);
    match name {
        "find" => match by_key(&first)?.into_iter().next() {
            Some(found) => Ok(Value::ok(Value::Object(found))),
            None => {
                let message = format!("{} {} not found", meta.class.name, first.display());
                Ok(Value::err(error_of(it, "NotFound", message)?))
            }
        },
        "findAll" => Ok(Value::list(fetch(it, &db, &meta, "", &[])?.into_iter().map(Value::Object).collect())),
        "save" => {
            let Value::Object(entity) = &first else { return Err(it.error("save takes an entity")) };
            // the row and the rows of its lists are written together or not at all
            super::transaction(it, || {
                let key = save(it, &db, &meta, entity, true)?;
                match by_key(&key)?.into_iter().next() {
                    Some(saved) => Ok(Value::Object(saved)),
                    None => Err(it.error("the saved row is gone")),
                }
            })
        }
        _ => {
            let sql = format!("DELETE FROM \"{}\" WHERE \"{}\" = ?", meta.table, meta.key);
            let removed = db.run(&sql, &[to_sql(meta.key_col(), &first)]).map_err(|e| refused(it, e))?;
            Ok(Value::Bool(removed > 0))
        }
    }
}

/// Writes a row, new or changed; `lists`: also the rows of its many-to-many lists. Gives the row's key.
fn save(it: &Interp, db: &Db, meta: &Meta, entity: &Arc<Object>, lists: bool) -> R<Value> {
    for col in &meta.cols {
        fits(it, col, &key_of(entity, col.name))?;
    }
    let key_col = meta.key_col();
    let mut key = key_of(entity, meta.key);
    let exists = !key.is_null() && {
        let sql = format!("SELECT 1 FROM \"{}\" WHERE \"{}\" = ?", meta.table, meta.key);
        !db.rows(&sql, &[to_sql(key_col, &key)]).map_err(|e| refused(it, e))?.is_empty()
    };
    // the app's clock, with its milliseconds: the same instant for a new row's two
    let now = Value::Date { millis: chrono::Utc::now().timestamp_millis(), utc: true };
    if exists {
        let written: Vec<&Col> = meta.cols.iter().filter(|c| c.name != meta.key && c.clock != Clock::Created).collect();
        let sets: Vec<String> = written.iter().map(|c| format!("\"{}\" = ?", c.name)).collect();
        let mut params: Vec<Sql> = written
            .iter()
            .map(|c| to_sql(c, &if c.clock == Clock::Updated { now.clone() } else { key_of(entity, c.name) }))
            .collect();
        params.push(to_sql(key_col, &key));
        let sql = format!("UPDATE \"{}\" SET {} WHERE \"{}\" = ?", meta.table, sets.join(", "), meta.key);
        if !sets.is_empty() {
            db.run(&sql, &params).map_err(|e| refused(it, e))?;
        }
    } else {
        if key.is_null() && meta.generated && matches!(key_col.kind, Kind::Text(_)) {
            let random = match db.flavor {
                Flavor::Sqlite => "SELECT lower(hex(randomblob(16)))",
                Flavor::Postgres => "SELECT replace(gen_random_uuid()::text, '-', '')",
                Flavor::MySql => "SELECT replace(uuid(), '-', '')",
            };
            let random = db.rows(random, &[]).map_err(|e| refused(it, e))?;
            if let Some(Sql::Text(h)) = random.first().and_then(|r| r.first()) {
                key = Value::str(format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..]));
            }
        }
        let (mut names, mut params) = (Vec::new(), Vec::new());
        for c in &meta.cols {
            let value = match (c.name == meta.key, &c.clock) {
                (true, _) if key.is_null() => continue,
                (true, _) => key.clone(),
                (_, Clock::None) => key_of(entity, c.name),
                _ => now.clone(),
            };
            names.push(format!("\"{}\"", c.name));
            params.push(to_sql(c, &value));
        }
        let sql = match names.is_empty() {
            true if db.flavor == Flavor::MySql => format!("INSERT INTO \"{}\" () VALUES ()", meta.table),
            true => format!("INSERT INTO \"{}\" DEFAULT VALUES", meta.table),
            false => format!("INSERT INTO \"{}\" ({}) VALUES ({})", meta.table, names.join(", "), marks(names.len())),
        };
        let given = db.insert(&sql, &params, meta.key).map_err(|e| refused(it, e))?;
        if key.is_null() {
            key = from_sql(key_col, &given);
        }
    }
    if !lists {
        return Ok(key);
    }
    // a many-to-many list set on the row replaces its rows of the join table
    for rel in meta.rels.iter().filter(|r| r.way == Way::ManyToMany) {
        let Some(Value::List(related)) = entity.get(rel.name) else { continue };
        let related = related.read().unwrap().clone();
        let (table, mine, theirs) = join_of(it, meta, rel)?;
        let target = meta_of(it, rel.target)?;
        let own = to_sql(key_col, &key);
        db.run(&format!("DELETE FROM \"{table}\" WHERE \"{mine}\" = ?"), std::slice::from_ref(&own))
            .map_err(|e| refused(it, e))?;
        for other in related {
            let Value::Object(other) = other else { continue };
            let other_key = save(it, db, &target, &other, false)?;
            let pair = [own.clone(), to_sql(target.key_col(), &other_key)];
            db.run(&format!("INSERT INTO \"{table}\" (\"{mine}\", \"{theirs}\") VALUES (?, ?)"), &pair)
                .map_err(|e| refused(it, e))?;
        }
    }
    Ok(key)
}
