//! `nuc migrate` on a real database: a project's entities change, and the rows are kept through the migrations
//! and their way back. On SQLite, or on the server `NUC_MIGRATE_DATABASE` names (db-check.sh, one per database).
#![cfg(not(target_family = "wasm"))]

use nuclear_interpreter::synapsis::db::{Db, Flavor, Sql};
use std::path::Path;
use std::process::Command;

const BEFORE: &str = r#"@entity("mshops")
Shop()
  @primary(generated = true)
  id: int
  @column(length = 40)
  name: string
  city?: string

@entity("morders")
Order()
  @primary(generated = true)
  id: int
  @manyToOne(onDelete = "cascade")
  shop?: Shop
  shopId: int
  total: double
"#;

// the shop is a store, its name a title that may be longer and is unique, the city goes, and two columns come
const AFTER: &str = r#"@entity("mstores")
Store()
  @primary(generated = true)
  id: int
  @column(length = 80, unique = true)
  title: string
  open: boolean = true
  @column(length = 20)
  status: string = "new"

@entity("morders")
Order()
  @primary(generated = true)
  id: int
  @manyToOne(onDelete = "cascade")
  store?: Store
  storeId: int
  total: double
  note?: string
"#;

fn nuc(project: &Path, args: &[&str]) -> (Option<i32>, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_nuc"))
        .arg("migrate")
        .args(args)
        .arg("--project")
        .arg(project)
        .output()
        .unwrap();
    // a server's connection says once how it is encrypted: not what the command answers
    let said = String::from_utf8_lossy(&out.stderr);
    let errors: String = said.lines().filter(|l| !l.starts_with("database: ")).map(|l| format!("{l}\n")).collect();
    (out.status.code(), format!("{}{errors}", String::from_utf8_lossy(&out.stdout)))
}

fn texts(db: &Db, sql: &str) -> Vec<String> {
    let rows = db.rows(sql, &[]).unwrap_or_else(|e| panic!("{sql}: {e:?}"));
    rows.into_iter()
        .map(|row| {
            let cells = row.into_iter().map(|cell| match cell {
                Sql::Text(t) => t,
                Sql::Int(i) => i.to_string(),
                other => format!("{other:?}"),
            });
            cells.collect::<Vec<_>>().join("|")
        })
        .collect()
}

#[test]
fn the_migrations_change_the_tables_and_keep_the_rows() {
    let project = std::env::temp_dir().join(format!("nuc-migrate-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&project);
    std::fs::create_dir_all(project.join("config")).unwrap();
    let server = std::env::var("NUC_MIGRATE_DATABASE").ok();
    let (flavor, address, connection) = match &server {
        Some(url) if url.starts_with("postgres") => {
            (Flavor::Postgres, url.clone(), format!("Postgres(url = \"{url}\")"))
        }
        Some(url) => (Flavor::MySql, url.clone(), format!("MySQL(url = \"{url}\")")),
        None => {
            let file = project.join("app.sqlite").display().to_string();
            (Flavor::Sqlite, file.clone(), format!("SQLite(file = \"{file}\")"))
        }
    };
    let write = |name: &str, text: &str| std::fs::write(project.join(name), text).unwrap();
    write("config.nuc", "synapsis(platform = \"backend\")\napp(name = \"shop\")\n");
    write(
        "config/project_config.nuc",
        &format!("appConfig ProjectConfig\n  connections: Connection[] = [\n    {connection},\n  ]\n"),
    );
    write("entities.nuc", BEFORE);
    let db = Db::open(flavor, &address).unwrap();
    for table in ["morders", "mshops", "mstores", "migrations"] {
        db.run(&format!("DROP TABLE IF EXISTS \"{table}\""), &[]).unwrap();
    }

    let (code, out) = nuc(&project, &["make", "the first tables"]);
    assert!(
        code == Some(0) && out.starts_with("wrote migrations/") && out.trim().ends_with("_the_first_tables.nuc"),
        "{out}"
    );
    assert_eq!(nuc(&project, &["make", "nothing"]).1, "no changes: the entities match the last migration\n");
    let (code, out) = nuc(&project, &[]);
    assert!(code == Some(0) && out.starts_with("applied ") && out.lines().count() == 1, "{out}");
    assert_eq!(nuc(&project, &[]), (Some(0), "the database is up to date\n".to_string()));
    db.run("INSERT INTO \"mshops\" (\"name\", \"city\") VALUES ('Corner', 'Cali')", &[]).unwrap();
    db.run("INSERT INTO \"morders\" (\"shopId\", \"total\") SELECT \"id\", 12.5 FROM \"mshops\"", &[]).unwrap();

    write("entities.nuc", AFTER);
    // without the renames it is a drop and an add: it warns, and nothing of it is kept
    let (code, out) = nuc(&project, &["make", "wrong", "--rename", "markets=mstores"]);
    assert_eq!((code, out.as_str()), (Some(1), "error: cannot rename markets: the migrations have no table markets\n"));
    let renames = ["--rename", "mshops=mstores", "--rename", "mshops.name=title", "--rename", "morders.shopId=storeId"];
    let (code, out) = nuc(&project, &[&["make", "mshops are mstores"], &renames[..]].concat());
    assert_eq!(code, Some(0), "{out}");
    assert_eq!(out.lines().filter(|l| l.starts_with("warning: ")).count(), 1, "{out}");
    assert!(out.contains("warning: the column mstores.city is dropped"), "{out}");
    let (code, out) = nuc(&project, &["--transaction", "each"]);
    assert!(code == Some(0) && out.contains("_mshops_are_mstores"), "{out}");
    assert_eq!(
        texts(&db, "SELECT \"title\", CASE WHEN \"open\" THEN 1 ELSE 0 END, \"status\" FROM \"mstores\""),
        ["Corner|1|new"]
    );
    let joined = "SELECT s.\"title\", o.\"note\" FROM \"morders\" o JOIN \"mstores\" s ON s.\"id\" = o.\"storeId\"";
    assert_eq!(texts(&db, joined), ["Corner|Null"]);
    // the title is unique now, and the order still goes with its store
    assert!(db.run("INSERT INTO \"mstores\" (\"title\") VALUES ('Corner')", &[]).is_err());
    let status = nuc(&project, &["status"]).1;
    assert!(status.lines().count() == 2 && status.lines().all(|l| l.starts_with("applied  ")), "{status}");

    let (code, out) = nuc(&project, &["down"]);
    assert!(code == Some(0) && out.starts_with("reverted ") && out.contains("_mshops_are_mstores"), "{out}");
    assert_eq!(
        texts(&db, "SELECT s.\"name\", s.\"city\" FROM \"morders\" o JOIN \"mshops\" s ON s.\"id\" = o.\"shopId\""),
        ["Corner|Null"]
    );
    db.run("DELETE FROM \"mshops\"", &[]).unwrap();
    assert_eq!(texts(&db, "SELECT COUNT(*) FROM \"morders\""), ["0"]);
    let status = nuc(&project, &["status"]).1;
    assert!(status.lines().nth(1).is_some_and(|l| l.starts_with("pending  ")), "{status}");

    // the history alone: nothing runs
    let (_, out) = nuc(&project, &["down", "--fake"]);
    assert!(out.starts_with("reverted ") && out.trim().ends_with("(fake)"), "{out}");
    assert_eq!(texts(&db, "SELECT COUNT(*) FROM \"mshops\""), ["0"]);
    // a table that is there is never taken as made by a migration: the run fails, and nothing of it stays applied
    let (code, out) = nuc(&project, &[]);
    assert!(code == Some(1) && out.starts_with("error: "), "{out}");
    assert_eq!(texts(&db, "SELECT COUNT(*) FROM \"migrations\""), ["0"]);
    let (code, out) = nuc(&project, &["--fake", "--to", "the_first_tables_is_not_its_name"]);
    assert!(code == Some(1) && out.starts_with("error: the folder has no migration"), "{out}");

    for table in ["morders", "mshops", "mstores", "migrations"] {
        db.run(&format!("DROP TABLE IF EXISTS \"{table}\""), &[]).unwrap();
    }
    let _ = std::fs::remove_dir_all(&project);
}
