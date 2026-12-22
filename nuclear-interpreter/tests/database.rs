//! A real database, on SQLite or on the server `NUC_DATABASE` names (db-check.sh, one per database): `nuc migrate`
//! changes the tables of a project whose entities change and keeps the rows, and two transactions that collide
//! both end well.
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

/// A project with nothing but its connection, and that database.
fn start(project: &Path, options: &str) -> Db {
    let _ = std::fs::remove_dir_all(project);
    std::fs::create_dir_all(project.join("config")).unwrap();
    let (flavor, address, connection) = match std::env::var("NUC_DATABASE").ok() {
        Some(url) if url.starts_with("postgres") => {
            (Flavor::Postgres, url.clone(), format!("Postgres(url = \"{url}\"{options})"))
        }
        Some(url) => (Flavor::MySql, url.clone(), format!("MySQL(url = \"{url}\"{options})")),
        None => {
            let file = project.join("app.sqlite").display().to_string();
            (Flavor::Sqlite, file.clone(), format!("SQLite(file = \"{file}\"{options})"))
        }
    };
    let write = |name: &str, text: &str| std::fs::write(project.join(name), text).unwrap();
    write("config.nuc", "synapsis(platform = \"backend\")\napp(name = \"shop\")\n");
    write(
        "config/project_config.nuc",
        &format!("appConfig ProjectConfig\n  connections: Connection[] = [\n    {connection},\n  ]\n"),
    );
    Db::open(flavor, &address).unwrap()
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
    let db = start(&project, "");
    let write = |name: &str, text: &str| std::fs::write(project.join(name), text).unwrap();
    write("entities.nuc", BEFORE);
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
    two_people_and_an_exact_column(&project, &db);
    let _ = std::fs::remove_dir_all(&project);
}

/// Two migrations made from the same one both count; `--to` stops at one; an exact column that loses decimals
/// rounds what it holds; no transaction around a run.
fn two_people_and_an_exact_column(project: &Path, db: &Db) {
    let _ = std::fs::remove_dir_all(project.join("migrations"));
    let _ = db.run("DROP TABLE IF EXISTS \"mrates\"", &[]);
    let entity = |column: &str, more: &str| {
        let text = format!(
            "@entity(\"mrates\")\nRate()\n  @primary(generated = true)\n  id: int\n  {column}\n  amount: bigdouble\n{more}"
        );
        std::fs::write(project.join("entities.nuc"), text).unwrap();
    };
    let made = |message: &str| {
        let (code, out) = nuc(project, &["make", message]);
        assert!(code == Some(0) && out.starts_with("wrote migrations/"), "{out}");
        out.trim().trim_start_matches("wrote migrations/").trim_end_matches(".nuc").to_string()
    };
    let (wide, narrow) = ("@column(precision = 12, scale = 4)", "@column(precision = 10, scale = 2)");
    entity(wide, "");
    let first = made("rates");
    // one person adds a note, another takes decimals away: neither has the other's migration
    entity(wide, "  note?: string\n");
    let note = made("a note");
    let aside = project.join("aside.txt");
    std::fs::rename(project.join(format!("migrations/{note}.nuc")), &aside).unwrap();
    std::thread::sleep(std::time::Duration::from_secs(2));
    entity(narrow, "");
    let decimals = made("two decimals");
    std::fs::rename(&aside, project.join(format!("migrations/{note}.nuc"))).unwrap();
    entity(narrow, "  note?: string\n");
    assert_eq!(nuc(project, &["make", "both"]).1, "no changes: the entities match the last migration\n");

    let stamp = first.split('_').next().unwrap();
    assert_eq!(nuc(project, &["--to", stamp]), (Some(0), format!("applied {first}\n")));
    db.run("INSERT INTO \"mrates\" (\"amount\") VALUES ('1.2350')", &[]).unwrap();
    db.run("INSERT INTO \"mrates\" (\"amount\") VALUES ('-7.1249')", &[]).unwrap();
    let (code, out) = nuc(project, &["--transaction", "none"]);
    assert_eq!((code, out), (Some(0), format!("applied {note}\napplied {decimals}\n")));
    let amounts = texts(db, "SELECT CAST(\"amount\" AS CHAR(20)), \"note\" FROM \"mrates\" ORDER BY \"id\"");
    let amounts: Vec<String> = amounts.iter().map(|a| a.replace(' ', "")).collect();
    assert_eq!(amounts, ["1.24|Null", "-7.12|Null"]);
    // every one applied after the first is reverted, the last one applied first
    let (code, out) = nuc(project, &["down", "--to", &first]);
    assert_eq!((code, out), (Some(0), format!("reverted {decimals}\nreverted {note}\n")));
    let status = nuc(project, &["status"]).1;
    assert_eq!(status, format!("applied  {first}\npending  {note}\npending  {decimals}\n"));
    for table in ["mrates", "migrations"] {
        db.run(&format!("DROP TABLE IF EXISTS \"{table}\""), &[]).unwrap();
    }
}

const ACCOUNTS: &str = r#"@entity("maccounts")
Account()
  @primary(generated = true)
  id: int
  balance: int

repository AccountRepository

usecase Open(repository: AccountRepository)
  exec() Result<Error, Account>
    Ok(~repository.save(Account(balance = 10)))

// Takes one from an account, waits, and gives it to another: two of them in opposite directions lock each other.
usecase Transfer(repository: AccountRepository)
  @transactional
  exec(first: int, second: int) Result<Error, Account>
    print("transfer")
    giver = ~repository.find(first)
    giver.balance = giver.balance - 1
    ~repository.save(giver)
    delay(400)
    taker = ~repository.find(second)
    taker.balance = taker.balance + 1
    Ok(~repository.save(taker))

appcomponent Bank
  open() = Open.exec
  transfer() = Transfer.exec

@controller("accounts")
controller AccountsController(app: Bank)
  @post
  open() Result<Error, Account>
    ~app.open()

  @get("transfer")
  transfer(first: int, second: int) Result<Error, Account>
    ~app.transfer(first, second)
"#;

/// Two transactions that lock each other: the server refuses one, and it runs again. Both requests end well.
#[test]
fn a_transaction_a_server_refused_runs_again() {
    use std::io::{BufRead, BufReader, Read, Write};
    let project = std::env::temp_dir().join(format!("nuc-conflict-{}", std::process::id()));
    let db = start(&project, ", createTables = true");
    let _ = db.run("DROP TABLE IF EXISTS \"maccounts\"", &[]);
    std::fs::write(project.join("bank.nuc"), ACCOUNTS).unwrap();
    let mut app = Command::new(env!("CARGO_BIN_EXE_nuc"))
        .args(["run", "--port", "0"])
        .arg(&project)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let mut said = BufReader::new(app.stdout.take().unwrap());
    let mut line = String::new();
    said.read_line(&mut line).unwrap();
    let port = line.trim().rsplit(':').next().unwrap().to_string();
    let ask = |request: String| {
        let mut stream = std::net::TcpStream::connect(format!("127.0.0.1:{port}")).unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    };
    let open = "POST /accounts HTTP/1.1\r\nhost: x\r\nconnection: close\r\ncontent-length: 0\r\n\r\n".to_string();
    let transfer = |a: i64, b: i64| {
        format!("GET /accounts/transfer?first={a}&second={b} HTTP/1.1\r\nhost: x\r\nconnection: close\r\n\r\n")
    };
    let opened = [ask(open.clone()), ask(open)];
    let answers = std::thread::scope(|scope| {
        let one = scope.spawn(|| ask(transfer(1, 2)));
        let other = scope.spawn(|| ask(transfer(2, 1)));
        [one.join().unwrap(), other.join().unwrap()]
    });
    app.kill().unwrap();
    let _ = app.wait();
    let mut rest = String::new();
    said.read_to_string(&mut rest).unwrap();
    let runs = rest.matches("transfer").count();
    let balances = db.rows("SELECT \"balance\" FROM \"maccounts\" ORDER BY \"id\"", &[]).map(|r| r.len());
    let _ = db.run("DROP TABLE IF EXISTS \"maccounts\"", &[]);
    let _ = std::fs::remove_dir_all(&project);
    assert!(opened.iter().all(|a| a.starts_with("HTTP/1.1 201")), "{opened:?}");
    assert!(answers.iter().all(|a| a.starts_with("HTTP/1.1 200")), "{answers:?}");
    assert_eq!(balances.ok(), Some(2));
    // a server has a connection per request, so the two lock each other and a refused one runs again; SQLite has
    // one writer, so each runs once
    match std::env::var("NUC_DATABASE") {
        Ok(_) => assert!((3..=6).contains(&runs), "{rest}"),
        Err(_) => assert_eq!(runs, 2, "{rest}"),
    }
}
