//! `nuc migrate`: the migrations of a project's database. A migration is a file of Nuclear in `migrations/` whose
//! `up` does its steps and `down` undoes them; the database keeps one row per migration applied.

use super::db::{Db, Flavor, Sql};
use super::schema::{self, Column, Key, Rename, Schema, Step, Table};
use crate::interp::{Flow, Interp};
use crate::program::Program;
use crate::value::*;
use nuclear_syntax::ast::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

/// What `nuc migrate` was asked.
pub enum Command {
    Make { message: String, renames: Vec<String> },
    Up,
    Down,
    Status,
}

pub struct Asked {
    pub command: Command,
    /// The migration to stop at: its name or its timestamp.
    pub to: Option<String>,
    /// The history changes and nothing runs.
    pub fake: bool,
    /// `all`, `each` or `none`.
    pub transaction: String,
}

/// A migration of the folder.
struct Migration {
    /// `20261222103000_notes_on_tasks`
    name: String,
    timestamp: i64,
    path: PathBuf,
    up: Vec<Step>,
}

fn shown(flow: Flow) -> String {
    match flow {
        Flow::Throw(Value::Object(e)) => e.get("message").map(|m| m.display()).unwrap_or_default(),
        Flow::Throw(other) => other.display(),
        _ => "the migration stopped".to_string(),
    }
}

// ---------- a migration's steps ----------

fn text(v: Option<&Value>) -> String {
    v.map(|v| v.display()).unwrap_or_default()
}

fn column_of(v: &Value) -> Option<Column> {
    let Value::Object(o) = v else { return None };
    let number = |name: &str| match o.get(name) {
        Some(Value::Int(n)) => n,
        _ => 0,
    };
    let flag = |name: &str| o.get(name).is_some_and(|v| v.truthy());
    Some(Column {
        name: text(o.get("name").as_ref()),
        ty: text(o.get("type").as_ref()),
        length: number("length"),
        precision: number("precision"),
        scale: number("scale"),
        nullable: flag("nullable"),
        unique: flag("unique"),
        default: o.get("default").filter(|d| !d.is_null()).map(|d| d.display()),
        primary: flag("primary"),
        generated: flag("generated"),
        clock: flag("clock"),
        constraint: String::new(),
    })
    .map(|mut c| {
        // only what its type uses is kept: two columns that are the same compare the same
        if c.ty != "string" {
            c.length = 0;
        }
        if c.ty != "bigdouble" {
            (c.precision, c.scale) = (0, 0);
        }
        c
    })
}

fn key_of(v: &Value) -> Option<Key> {
    let Value::Object(o) = v else { return None };
    Some(Key {
        column: text(o.get("column").as_ref()),
        table: text(o.get("table").as_ref()),
        target: text(o.get("target").as_ref()),
        on_delete: o.get("onDelete").filter(|r| !r.is_null()).map(|r| r.display()),
        name: String::new(),
    })
}

/// `migrationStep(word, ...)`: what the functions of a migration call. The step is kept for who runs the migration.
pub fn step(it: &Interp, args: Args) -> R {
    let name = |i: usize| text(args.pos.get(i));
    let wrong = || it.error(format!("{} is not a step of a migration", name(0)));
    let step = match name(0).as_str() {
        "createTable" => {
            let list = |i: usize| args.pos.get(i).map(|v| it.items(v)).transpose().map(Option::unwrap_or_default);
            let columns = list(2)?.iter().map(column_of).collect::<Option<Vec<Column>>>().ok_or_else(wrong)?;
            let keys = list(3)?.iter().map(key_of).collect::<Option<Vec<Key>>>().ok_or_else(wrong)?;
            Step::CreateTable(Table { name: name(1), columns, keys })
        }
        "dropTable" => Step::DropTable(name(1)),
        "addColumn" => Step::AddColumn(name(1), args.pos.get(2).and_then(column_of).ok_or_else(wrong)?),
        "dropColumn" => Step::DropColumn(name(1), name(2)),
        "changeColumn" => Step::ChangeColumn(name(1), args.pos.get(2).and_then(column_of).ok_or_else(wrong)?),
        "renameTable" => Step::RenameTable(name(1), name(2)),
        "renameColumn" => Step::RenameColumn(name(1), name(2), name(3)),
        "addKey" => Step::AddKey(name(1), args.pos.get(2).and_then(key_of).ok_or_else(wrong)?),
        "dropKey" => Step::DropKey(name(1), name(2)),
        _ => return Err(wrong()),
    };
    it.app.steps.lock().unwrap().push(step);
    Ok(Value::Null)
}

/// Runs `up` or `down` of a migration's file and gives the steps it did.
fn steps_of(path: &Path, function: &str, library: &[&'static File]) -> Result<Vec<Step>, String> {
    let src = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let file = crate::parse(&path.display().to_string(), &src)?;
    let words = crate::parse("migrations.nuc", include_str!("../../library/migrations.nuc"))?;
    let library: Vec<&'static File> = library.iter().copied().chain([words]).collect();
    // a migration is a program of its own: its `up` is not another's
    let program: &'static Program = Box::leak(Box::new(Program::load(&library, &[(file, "")])));
    let it = Interp::new(program);
    let Some(decl) = program.functions.get(function) else {
        return Err(format!("{}: the migration has no {function}", path.display()));
    };
    it.call_decl(decl, None, None, Args::default(), true).map_err(|e| format!("{}: {}", path.display(), shown(e)))?;
    Ok(std::mem::take(&mut *it.app.steps.lock().unwrap()))
}

/// The migrations of the folder, in the order of their timestamps.
fn folder(root: &Path, library: &[&'static File]) -> Result<Vec<Migration>, String> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(root.join("migrations")).into_iter().flatten().flatten() {
        let path = entry.path();
        let Some(name) = path.file_stem().and_then(|s| s.to_str()).map(str::to_string) else { continue };
        let timestamp = name.split('_').next().and_then(|t| t.parse::<i64>().ok());
        if let (Some(timestamp), true) = (timestamp, path.extension().is_some_and(|e| e == "nuc")) {
            let up = steps_of(&path, "up", library)?;
            found.push(Migration { name, timestamp, path, up });
        }
    }
    found.sort_by_key(|m| m.timestamp);
    Ok(found)
}

/// The tables as the migrations up to `count` of them leave them.
fn replay(migrations: &[Migration], count: usize) -> Result<Schema, String> {
    let mut schema = Schema::default();
    for migration in &migrations[..count] {
        for step in &migration.up {
            schema.apply(step).map_err(|e| format!("{}: {e}", migration.name))?;
        }
    }
    Ok(schema)
}

// ---------- the history ----------

fn history_table(flavor: Flavor) -> Table {
    let column =
        |name: &str, ty: &str| Column { name: name.to_string(), ty: ty.to_string(), length: 255, ..Column::default() };
    // fourteen digits: a whole number of SQLite holds them, the others need their long one
    let long = if flavor == Flavor::Sqlite { "int" } else { "bigint" };
    Table {
        name: "migrations".to_string(),
        columns: vec![
            Column { primary: true, generated: true, ..column("id", "int") },
            column("timestamp", long),
            column("name", "string"),
        ],
        keys: Vec::new(),
    }
}

/// The timestamps of the migrations applied, in the order they were applied.
fn applied(db: &Db) -> Result<Vec<i64>, String> {
    let failed = |e| format!("{e:?}");
    db.run(&schema::create(&history_table(db.flavor), "migrations", db.flavor, true), &[]).map_err(failed)?;
    let rows = db.rows("SELECT \"timestamp\" FROM \"migrations\" ORDER BY \"id\"", &[]).map_err(failed)?;
    Ok(rows
        .iter()
        .filter_map(|r| match r.first() {
            Some(Sql::Int(n)) => Some(*n),
            Some(Sql::Text(n)) => n.parse().ok(),
            _ => None,
        })
        .collect())
}

/// Runs the statements of some steps, which find the tables as `schema` and leave it as they made them.
fn execute(db: &Db, steps: &[Step], schema: &mut Schema) -> Result<(), String> {
    for step in steps {
        let before = schema.clone();
        schema.apply(step)?;
        for statement in schema::sql(step, &before, schema, db.flavor)? {
            db.run(&statement, &[]).map_err(|e| match e {
                super::db::Refusal::Other(said) => said,
                other => format!("{other:?}"),
            })?;
        }
    }
    Ok(())
}

/// One migration applied or reverted, in the transaction the command asked for.
struct Run<'a> {
    db: &'a Db,
    transaction: &'a str,
    open: bool,
}

impl Run<'_> {
    fn start(&mut self, every: bool) -> Result<(), String> {
        if (self.transaction == "all" && !self.open) || (self.transaction == "each" && every) {
            // SQLite makes a changed table again: no row of another table goes with the old one
            if self.db.flavor == Flavor::Sqlite {
                let _ = self.db.run("PRAGMA foreign_keys = OFF", &[]);
            }
            self.db.begin().map_err(|e| format!("{e:?}"))?;
            self.open = true;
        }
        Ok(())
    }

    fn end(&mut self, good: bool, last: bool) -> Result<(), String> {
        if self.open && (self.transaction == "each" || last || !good) {
            self.open = false;
            let ended = self.db.end(good).map_err(|e| format!("{e:?}"));
            if self.db.flavor == Flavor::Sqlite {
                let _ = self.db.run("PRAGMA foreign_keys = ON", &[]);
            }
            ended?;
        }
        Ok(())
    }

    /// What a failed migration left, said after its error.
    fn left(&self) -> &'static str {
        match (self.db.flavor, self.transaction) {
            (Flavor::MySql, _) => {
                "; MySQL and MariaDB keep the schema changes made before the failure: undo them by hand"
            }
            (_, "none") => "; without a transaction the changes made before the failure stay: undo them by hand",
            _ => "",
        }
    }
}

// ---------- the commands ----------

fn snake(message: &str) -> String {
    let mut out = String::new();
    for c in message.trim().chars() {
        match c {
            c if c.is_alphanumeric() => out.extend(c.to_lowercase()),
            _ if !out.ends_with('_') => out.push('_'),
            _ => {}
        }
    }
    out.trim_matches('_').to_string()
}

fn make(it: &Interp, root: &Path, migrations: &[Migration], message: &str, renames: &[String]) -> Result<(), String> {
    let mut parsed = Vec::new();
    for rename in renames {
        let wrong = || format!("--rename {rename}: write <table>=<new table> or <table>.<column>=<new column>");
        let (old, new) = rename.split_once('=').filter(|(a, b)| !a.is_empty() && !b.is_empty()).ok_or_else(wrong)?;
        parsed.push(match old.split_once('.') {
            Some((table, column)) => Rename::Column(table.to_string(), column.to_string(), new.to_string()),
            None => Rename::Table(old.to_string(), new.to_string()),
        });
    }
    let old = replay(migrations, migrations.len())?;
    let new = super::entity::schema(it).map_err(shown)?;
    let (up, warnings) = schema::steps(&old, &new, &parsed)?;
    if up.is_empty() {
        println!("no changes: the entities match the last migration");
        return Ok(());
    }
    let back: Vec<Rename> = parsed
        .iter()
        .map(|r| match r {
            Rename::Table(old, new) => Rename::Table(new.clone(), old.clone()),
            Rename::Column(table, old, new) => {
                let renamed = parsed.iter().find_map(|t| match t {
                    Rename::Table(was, becomes) if was == table => Some(becomes.clone()),
                    _ => None,
                });
                Rename::Column(renamed.unwrap_or(table.clone()), new.clone(), old.clone())
            }
        })
        .collect();
    let (down, _) = schema::steps(&new, &old, &back)?;
    // after every migration of the folder, also one made in this same second
    let now: i64 = chrono::Local::now().format("%Y%m%d%H%M%S").to_string().parse().unwrap_or(0);
    let timestamp = now.max(migrations.last().map_or(0, |m| m.timestamp + 1));
    let name = format!("{timestamp}_{}", snake(message));
    let folder = root.join("migrations");
    std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let path = folder.join(format!("{name}.nuc"));
    std::fs::write(&path, schema::file(&name, &up, &down)).map_err(|e| format!("{}: {e}", path.display()))?;
    println!("wrote migrations/{name}.nuc");
    for warning in warnings {
        println!("warning: {warning}");
    }
    Ok(())
}

/// Runs a command of `nuc migrate` on the project at `root`.
pub fn run(it: &Interp, root: &Path, library: &[&'static File], asked: &Asked) -> Result<(), String> {
    if !matches!(asked.transaction.as_str(), "all" | "each" | "none") {
        return Err(format!("--transaction {} is not all, each or none", asked.transaction));
    }
    let migrations = folder(root, library)?;
    if let Command::Make { message, renames } = &asked.command {
        return make(it, root, &migrations, message, renames);
    }
    // the tables are the migrations' to make: `createTables` makes none here
    it.app.migrating.store(true, Ordering::Relaxed);
    let db = super::database(it).map_err(shown)?;
    let history = applied(&db)?;
    let stop = |m: &Migration| asked.to.as_ref().is_some_and(|to| *to == m.name || *to == m.timestamp.to_string());
    if asked.to.is_some() && !migrations.iter().any(stop) {
        return Err(format!("the folder has no migration {}", asked.to.as_deref().unwrap_or("")));
    }
    let fake = if asked.fake { " (fake)" } else { "" };
    let mut run = Run { db: &db, transaction: &asked.transaction, open: false };
    match asked.command {
        Command::Status => {
            for m in &migrations {
                println!("{}  {}", if history.contains(&m.timestamp) { "applied" } else { "pending" }, m.name);
            }
        }
        Command::Up => {
            let mut pending: Vec<usize> =
                (0..migrations.len()).filter(|i| !history.contains(&migrations[*i].timestamp)).collect();
            if let Some(last) = pending.iter().position(|i| stop(&migrations[*i])) {
                pending.truncate(last + 1);
            } else if asked.to.is_some() {
                pending.clear();
            }
            if pending.is_empty() {
                println!("the database is up to date");
            }
            for (n, i) in pending.iter().enumerate() {
                let migration = &migrations[*i];
                let done = (|| {
                    run.start(true)?;
                    if !asked.fake {
                        execute(&db, &migration.up, &mut replay(&migrations, *i)?)?;
                    }
                    let row = [Sql::Int(migration.timestamp), Sql::Text(migration.name.clone())];
                    db.run("INSERT INTO \"migrations\" (\"timestamp\", \"name\") VALUES (?, ?)", &row)
                        .map_err(|e| format!("{e:?}"))?;
                    Ok::<(), String>(())
                })();
                let ended = run.end(done.is_ok(), n + 1 == pending.len());
                done.and(ended).map_err(|e| format!("{}: {e}{}", migration.name, run.left()))?;
                println!("applied {}{fake}", migration.name);
            }
        }
        Command::Down => {
            let mut history = history;
            if history.is_empty() {
                println!("no migration is applied: nothing to revert");
            }
            // the last one applied, whatever its timestamp; with --to, every one applied after that one
            while let Some(last) = history.last().copied() {
                let Some(i) = migrations.iter().position(|m| m.timestamp == last) else {
                    return Err(format!(
                        "the migration {last} is applied and is not in the folder: it cannot be reverted"
                    ));
                };
                let migration = &migrations[i];
                if stop(migration) {
                    break;
                }
                let done = (|| {
                    run.start(true)?;
                    if !asked.fake {
                        let down = steps_of(&migration.path, "down", library)?;
                        execute(&db, &down, &mut replay(&migrations, i + 1)?)?;
                    }
                    db.run("DELETE FROM \"migrations\" WHERE \"timestamp\" = ?", &[Sql::Int(last)])
                        .map_err(|e| format!("{e:?}"))?;
                    Ok::<(), String>(())
                })();
                history.pop();
                let ended = run.end(
                    done.is_ok(),
                    asked.to.is_none()
                        || history.is_empty()
                        || history.last().is_some_and(|t| migrations.iter().any(|m| m.timestamp == *t && stop(m))),
                );
                done.and(ended).map_err(|e| format!("{}: {e}{}", migration.name, run.left()))?;
                println!("reverted {}{fake}", migration.name);
                if asked.to.is_none() {
                    break;
                }
            }
        }
        Command::Make { .. } => {}
    }
    Ok(())
}
