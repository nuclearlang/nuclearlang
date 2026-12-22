//! The backend platform: the examples of Synapsis run their own tests here, and one is served over a real socket.
//! `tests/backend-pending.txt` names the tests that do not pass yet; it only shrinks.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn example(path: &str) -> PathBuf {
    let examples = "../nuclear-synapsis-framework/platforms/backend/examples";
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(examples).join(path)
}

#[test]
fn the_examples_pass_their_own_tests() {
    let pending = include_str!("backend-pending.txt");
    let mut problems = Vec::new();
    let projects = [
        "onboarding/todos_api",
        "examples-fastapi/rick_api",
        "examples-backend/store_api",
        "examples-backend/tasks_api",
    ];
    for project in projects {
        let name = project.rsplit('/').next().unwrap();
        let run = Command::new(env!("CARGO_BIN_EXE_nuc")).arg("test").arg(example(project)).output().unwrap();
        let out = String::from_utf8_lossy(&run.stdout);
        let mut ran = 0;
        for line in out.lines() {
            let (passed, test) = match (line.strip_prefix("ok    "), line.strip_prefix("FAIL  ")) {
                (Some(test), _) => (true, test.to_string()),
                // a failed test's line ends with its error
                (_, Some(test)) => (false, test.to_string()),
                _ => continue,
            };
            ran += 1;
            let listed =
                pending.lines().find(|p| p.strip_prefix(&format!("{name}: ")).is_some_and(|p| test.starts_with(p)));
            match (passed, listed) {
                (false, None) => problems.push(format!("{name}: FAIL {test}")),
                (true, Some(listed)) => {
                    problems.push(format!("passes now, remove it from backend-pending.txt: {listed}"))
                }
                _ => {}
            }
        }
        if ran == 0 {
            problems.push(format!("{name}: no test ran: {}", String::from_utf8_lossy(&run.stderr)));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The status and the body of one request on its own connection.
fn ask(port: &str, request: &str) -> (String, String) {
    let mut stream = TcpStream::connect(format!("127.0.0.1:{port}")).unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((&answer, ""));
    (head.lines().next().unwrap_or("").to_string(), body.to_string())
}

#[test]
fn an_app_is_served_and_keeps_its_rows() {
    let database = std::env::temp_dir().join(format!("nuc-backend-{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&database);
    let mut app = Command::new(env!("CARGO_BIN_EXE_nuc"))
        .args(["run", "--port", "0"])
        .arg(example("examples-backend/tasks_api"))
        .env("DATABASE", &database)
        .env("TASKS_TOKEN", "secret")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(app.stdout.take().unwrap()).read_line(&mut line).unwrap();
    let port = line.trim().rsplit(':').next().unwrap().to_string();
    let post = |body: &str| {
        format!(
            "POST /tasks HTTP/1.1\r\nhost: x\r\nconnection: close\r\nx-tasks-token: secret\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
            body.len()
        )
    };
    let get = |path: &str, token: &str| {
        format!("GET {path} HTTP/1.1\r\nhost: x\r\nconnection: close\r\nx-tasks-token: {token}\r\n\r\n")
    };
    let answers = [
        ask(&port, &get("/tasks", "wrong")),
        ask(&port, &post(r#"{"title":"buy milk","priority":9}"#)),
        ask(&port, &post(r#"{"title":"buy milk"}"#)),
        ask(&port, &post(r#"{"title":"buy milk"}"#)),
        ask(&port, &get("/tasks/1", "secret")),
        ask(&port, &get("/tasks/9", "secret")),
        ask(&port, &get("/tasks/", "secret")),
    ];
    app.kill().unwrap();
    let _ = app.wait();
    let _ = std::fs::remove_file(&database);
    let expected = [
        ("401", r#"{"status":401,"message":"a valid token in the header 'X-Tasks-Token' is required"}"#),
        (
            "400",
            r#"{"status":400,"message":"invalid","errors":[{"field":"priority","rule":"max","message":"priority must be at most 3"}]}"#,
        ),
        ("201", r#""title":"buy milk","done":false,"priority":2"#),
        ("409", r#"{"status":409,"message":"there is already a task 'buy milk'"}"#),
        ("200", r#"{"id":1,"title":"buy milk""#),
        ("404", r#"{"status":404,"message":"Task 9 not found"}"#),
        ("404", r#"{"status":404,"message":"not found"}"#),
    ];
    for ((status, body), (wanted_status, wanted_body)) in answers.iter().zip(expected) {
        assert!(status.contains(wanted_status), "{status} is not {wanted_status}: {body}");
        assert!(body.contains(wanted_body), "{body} has no {wanted_body}");
    }
}

/// The app's WebSocket over a real socket: the guards at the upgrade, a request, an event pushed, and the frames
/// that close it.
#[test]
fn the_socket_of_a_served_app_answers_and_pushes() {
    use tungstenite::{Error, Message, client::ClientRequestBuilder};
    let database = std::env::temp_dir().join(format!("nuc-socket-{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&database);
    let mut app = Command::new(env!("CARGO_BIN_EXE_nuc"))
        .args(["run", "--port", "0"])
        .arg(example("examples-backend/tasks_api"))
        .env("DATABASE", &database)
        .env("TASKS_TOKEN", "secret")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(app.stdout.take().unwrap()).read_line(&mut line).unwrap();
    let port = line.trim().rsplit(':').next().unwrap().to_string();
    let connect = |path: &str, token: Option<&str>| {
        let request = ClientRequestBuilder::new(format!("ws://127.0.0.1:{port}{path}").parse().unwrap());
        let request = match token {
            Some(token) => request.with_header("X-Tasks-Token", token),
            None => request,
        };
        tungstenite::connect(request).map_err(Box::new)
    };
    let refused = |path: &str, token: Option<&str>| match connect(path, token) {
        Err(error) if matches!(*error, Error::Http(_)) => match *error {
            Error::Http(response) => response.status().as_u16(),
            _ => 0,
        },
        other => panic!("{path}: not refused: {:?}", other.map(|_| ())),
    };
    let checks = || {
        assert_eq!(refused("/ws", None), 401);
        assert_eq!(refused("/elsewhere", Some("secret")), 404);
        let (mut ws, _) = connect("/ws", Some("secret")).unwrap();
        let mut ask = |frame: &str| {
            ws.send(Message::text(frame)).unwrap();
            ws.read().unwrap().into_text().unwrap().to_string()
        };
        let made = ask(r#"{"id": 7, "method": "POST", "path": "/tasks", "body": {"title": "call mom"}}"#);
        assert!(
            made.starts_with(r#"{"id":7,"status":201,"body":{"#) && made.contains(r#""title":"call mom""#),
            "{made}"
        );
        assert_eq!(
            ask(r#"{"id": "a", "method": "GET", "path": "/tasks/99"}"#),
            r#"{"id":"a","status":404,"body":{"status":404,"message":"Task 99 not found"}}"#
        );
        assert!(ask(r#"{"id": 1, "method": "TRACE", "path": "/tasks"}"#).starts_with(r#"{"id":1,"status":405"#));
        assert!(
            ask(r#"{"id": 1, "method": "GET", "path": "//other.example/tasks"}"#)
                .starts_with(r#"{"id":1,"status":404"#)
        );
        // a frame's own header replaces the upgrade's: the wrong token is refused
        let wrong = ask(r#"{"id": 2, "method": "GET", "path": "/tasks", "headers": {"X-Tasks-Token": "wrong"}}"#);
        assert!(wrong.starts_with(r#"{"id":2,"status":401"#), "{wrong}");
        // an event published by a request reaches who follows its topic, and nobody after they leave it
        ws.send(Message::text(r#"{"subscribe": "tasks.created"}"#)).unwrap();
        ws.send(Message::text(r#"{"id": 3, "method": "POST", "path": "/tasks", "body": {"title": "buy bread"}}"#))
            .unwrap();
        let mut got =
            [ws.read().unwrap().into_text().unwrap().to_string(), ws.read().unwrap().into_text().unwrap().to_string()];
        got.sort();
        assert!(got[0].starts_with(r#"{"event":"tasks.created","data":{"#) && got[0].contains("buy bread"), "{got:?}");
        assert!(got[1].starts_with(r#"{"id":3,"status":201"#), "{got:?}");
        // what is not a frame of the socket closes it
        ws.send(Message::text("[1, 2]")).unwrap();
        match ws.read() {
            Ok(Message::Close(Some(frame))) => assert_eq!(u16::from(frame.code), 1003),
            other => panic!("not closed: {other:?}"),
        }
        let (mut ws, _) = connect("/ws", Some("secret")).unwrap();
        ws.send(Message::binary(vec![1u8, 2])).unwrap();
        match ws.read() {
            Ok(Message::Close(Some(frame))) => assert_eq!(u16::from(frame.code), 1003),
            other => panic!("not closed: {other:?}"),
        }
        let (mut ws, _) = connect("/ws", Some("secret")).unwrap();
        ws.send(Message::text(format!(
            r#"{{"id": 1, "method": "POST", "path": "/tasks", "body": "{}"}}"#,
            "x".repeat(1 << 20)
        )))
        .unwrap();
        match ws.read() {
            Ok(Message::Close(Some(frame))) => assert_eq!(u16::from(frame.code), 1009),
            other => panic!("not closed: {other:?}"),
        }
    };
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(checks));
    app.kill().unwrap();
    let _ = app.wait();
    let _ = std::fs::remove_file(&database);
    if let Err(panic) = outcome {
        std::panic::resume_unwind(panic);
    }
}

const NOTES: &str = r#"@entity("notes")
Note()
  @primary(generated = true)
  id: int
  text: string

model NewNote
  text: string

// its field has another name in JSON, read and written
model Echo
  @key("note_text")
  text: string

repository NoteRepository
  page(page: int, size: int) Page<Note>
    orderBy("id")
    paginate(page, size)

@controller("notes")
controller NotesController(notes: NoteRepository)
  @post
  create(input: NewNote) Result<Error, Note>
    Ok(~notes.save(Note(text = input.text)))

  @get
  list(page: int = 1, size: int = 20) Result<Error, Page<Note>>
    Ok(~notes.page(page, size))

  @post("echo")
  echo(input: Echo) Result<Error, Echo>
    Ok(Echo(text = input.text.upper()))
"#;

/// The limits of the `appConfig` (the largest body, the largest page) and the web origins that may call the app.
#[test]
fn an_app_keeps_its_limits_and_answers_its_web_origins() {
    let project = std::env::temp_dir().join(format!("nuc-limits-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&project);
    std::fs::create_dir_all(project.join("config")).unwrap();
    let config = format!(
        "appConfig ProjectConfig\n  connections: Connection[] = [SQLite(file = \"{}\", createTables = true)]\n  origins: string[] = [\"http://app.example\"]\n  maxBodySize: int = 64\n  maxPageSize: int = 2\n",
        project.join("app.sqlite").display()
    );
    std::fs::write(project.join("config.nuc"), "synapsis(platform = \"backend\")\napp(name = \"notes\")\n").unwrap();
    std::fs::write(project.join("config/project_config.nuc"), config).unwrap();
    std::fs::write(project.join("notes.nuc"), NOTES).unwrap();
    let serve = |development: bool| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_nuc"));
        command.args(["run", "--port", "0"]).arg(&project).stdout(Stdio::piped()).stderr(Stdio::null());
        command.env_remove("NUCLEAR_ENV").env_remove("NUCLEAR_DEV_ORIGINS");
        if development {
            command
                .env("NUCLEAR_ENV", "development")
                .env("NUCLEAR_DEV_ORIGINS", "http://other.example,http://dev.example");
        }
        let mut app = command.spawn().unwrap();
        let mut line = String::new();
        BufReader::new(app.stdout.take().unwrap()).read_line(&mut line).unwrap();
        (app, line.trim().rsplit(':').next().unwrap().to_string())
    };
    // the whole answer, its headers in lower case
    let whole = |port: &str, request: String| {
        let mut stream = TcpStream::connect(format!("127.0.0.1:{port}")).unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((&answer, ""));
        (head.to_lowercase(), body.to_string())
    };
    let post = |text: &str| {
        let body = format!(r#"{{"text":"{text}"}}"#);
        format!(
            "POST /notes HTTP/1.1\r\nhost: x\r\nconnection: close\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
            body.len()
        )
    };
    let get = |origin: &str| {
        format!("GET /notes?size=50 HTTP/1.1\r\nhost: x\r\nconnection: close\r\norigin: {origin}\r\n\r\n")
    };
    let preflight = |origin: &str| {
        format!(
            "OPTIONS /notes HTTP/1.1\r\nhost: x\r\nconnection: close\r\norigin: {origin}\r\naccess-control-request-method: POST\r\naccess-control-request-headers: content-type\r\n\r\n"
        )
    };

    let (mut app, port) = serve(false);
    let checks = || {
        for text in ["a", "b", "c"] {
            assert!(whole(&port, post(text)).0.starts_with("http/1.1 201"));
        }
        let (head, body) = whole(&port, post(&"x".repeat(80)));
        assert!(
            head.starts_with("http/1.1 413") && body == r#"{"status":413,"message":"content too large"}"#,
            "{head} {body}"
        );
        let echo = r#"{"note_text":"hi"}"#;
        let request = format!(
            "POST /notes/echo HTTP/1.1\r\nhost: x\r\nconnection: close\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{echo}",
            echo.len()
        );
        assert_eq!(whole(&port, request).1, r#"{"note_text":"HI"}"#);
        // a larger size is answered with the largest page, and the page says so
        let (head, body) = whole(&port, get("http://app.example"));
        assert!(body.contains(r#""size":2,"total":3,"pages":2"#), "{body}");
        assert!(
            head.contains("access-control-allow-origin: http://app.example") && head.contains("vary: origin"),
            "{head}"
        );
        let (head, _) = whole(&port, get("http://other.example"));
        assert!(head.starts_with("http/1.1 200") && !head.contains("access-control-allow-origin"), "{head}");
        let (head, _) = whole(&port, preflight("http://app.example"));
        assert!(head.starts_with("http/1.1 200"), "{head}");
        for header in [
            "access-control-allow-origin: http://app.example",
            "access-control-allow-methods: get, head, post, put, patch, delete, options",
            "access-control-allow-headers: content-type",
            "access-control-max-age: 1800",
        ] {
            assert!(head.contains(header), "{head} has no {header}");
        }
        let (head, body) = whole(&port, preflight("http://other.example"));
        assert!(
            head.starts_with("http/1.1 403") && body == r#"{"status":403,"message":"origin not allowed"}"#,
            "{head} {body}"
        );
        assert!(whole(&port, preflight("http://localhost:5173")).0.starts_with("http/1.1 403"));
    };
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(checks));
    app.kill().unwrap();
    let _ = app.wait();
    // in development: the addresses the registry gives, and any port of this machine's own
    let (mut app, port) = serve(true);
    let development = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        for origin in ["http://dev.example", "http://localhost:5173", "http://127.0.0.1", "http://app.example"] {
            assert!(whole(&port, preflight(origin)).0.starts_with("http/1.1 200"), "{origin}");
        }
        for origin in ["http://localhost.evil.example", "http://elsewhere.example"] {
            assert!(whole(&port, preflight(origin)).0.starts_with("http/1.1 403"), "{origin}");
        }
    }));
    app.kill().unwrap();
    let _ = app.wait();
    let _ = std::fs::remove_dir_all(&project);
    for outcome in [outcome, development] {
        if let Err(panic) = outcome {
            std::panic::resume_unwind(panic);
        }
    }
}

const REMOTE: &str = r#"model NewNote
  text: string

model Note
  id: int
  text: string

model NotePage
  items: Note[]
  total: int

// The notes of another app.
@repository(path = "notes")
repository NoteRepository
  @post
  create(input: NewNote) Result<Error, Note>

  @get
  page(page: int, size: int) Result<Error, NotePage>

  @get(path = ":id")
  one(id: int) Result<Error, Note>

  @post(path = "echo")
  refused(text: int) Result<Error, Note>
"#;

const REMOTE_TEST: &str = r#"tests Remote
  @test("an HTTP repository calls another app")
  calls() void
    notes = inject<NoteRepository>()
    made = ~notes.create(NewNote(text = "hello"))
    expect(made.isOk)
    expect(made.value.text == "hello")
    expect(made.value.id == 1)
    page = ~notes.page(1, 10)
    expect(page.value.total == 1)
    expect(page.value.items[0].text == "hello")
    missing = ~notes.one(99)
    expect(missing.isErr)
    expect(missing.error.status == 404)
    expect(missing.error.message == "not found")
    wrong = ~notes.refused(5)
    expect(wrong.error.status == 400)
    expect(wrong.error.message == "invalid")
"#;

/// An HTTP repository: a project calls the routes of another app, served here, and reads its answers and errors.
#[test]
fn an_http_repository_calls_another_app() {
    let root = std::env::temp_dir().join(format!("nuc-remote-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (served, caller) = (root.join("served"), root.join("caller"));
    for project in [&served, &caller] {
        std::fs::create_dir_all(project.join("config")).unwrap();
        std::fs::write(project.join("config.nuc"), "synapsis(platform = \"backend\")\napp(name = \"notes\")\n")
            .unwrap();
    }
    let database = format!("SQLite(file = \"{}\", createTables = true)", root.join("app.sqlite").display());
    let config = |connection: &str| format!("appConfig ProjectConfig\n  connections: Connection[] = [{connection}]\n");
    std::fs::write(served.join("config/project_config.nuc"), config(&database)).unwrap();
    std::fs::write(served.join("notes.nuc"), NOTES).unwrap();
    let mut app = Command::new(env!("CARGO_BIN_EXE_nuc"))
        .args(["run", "--port", "0"])
        .arg(&served)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(app.stdout.take().unwrap()).read_line(&mut line).unwrap();
    let port = line.trim().rsplit(':').next().unwrap().to_string();
    let other = format!("Http(baseUrl = \"http://127.0.0.1:{port}/\", headers = {{ \"X-From\": \"caller\" }})");
    std::fs::write(caller.join("config/project_config.nuc"), config(&other)).unwrap();
    std::fs::write(caller.join("notes.nuc"), REMOTE).unwrap();
    std::fs::create_dir_all(caller.join("test")).unwrap();
    std::fs::write(caller.join("test/remote_test.nuc"), REMOTE_TEST).unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_nuc")).arg("test").arg(&caller).output().unwrap();
    app.kill().unwrap();
    let _ = app.wait();
    // nobody answers now: the error of a call that reached no server, not a crash
    let alone = Command::new(env!("CARGO_BIN_EXE_nuc")).arg("test").arg(&caller).output().unwrap();
    let _ = std::fs::remove_dir_all(&root);
    let said = |run: &std::process::Output| {
        format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr))
    };
    assert!(run.status.success() && said(&run).contains("1 passed, 0 failed"), "{}", said(&run));
    assert!(said(&alone).contains("FAIL  Remote: an HTTP repository calls another app"), "{}", said(&alone));
}

/// The contract and the OpenAPI document the interpreter makes with no dialect are the ones the build of the
/// project's dialect writes, and a served app answers them.
#[test]
fn the_contract_and_the_openapi_document_are_the_builds() {
    use nuclear_transpile::contract::{contract, openapi};
    use nuclear_transpile::project::Manifest;
    let loader = nuclear_dialect::Loader::of(Vec::new(), &[nuclear_dialect::Home::tree()]);
    let projects = [
        "onboarding/todos_api",
        "examples-fastapi/rick_api",
        "examples-backend/store_api",
        "examples-backend/tasks_api",
    ];
    for project in projects {
        let root = example(project);
        let manifest = Manifest::read(&root).unwrap();
        let dialect = loader.load(&manifest.dialect).0.unwrap();
        let mut built = contract(&root, &manifest, &dialect);
        built["dialect"] = serde_json::Value::Null;
        let own = nuclear_interpreter::synapsis::contract::of(&root);
        assert_eq!(own, built, "{project}");
        assert_eq!(openapi(&own), openapi(&built), "{project}");
    }

    // store_api has no guard: its three documents are served; tasks_api has guards: they ask for its token, and
    // it has no /openapi.json
    let serve = |project: &str| {
        let database =
            std::env::temp_dir().join(format!("nuc-contract-{}-{}.sqlite", std::process::id(), project.len()));
        let _ = std::fs::remove_file(&database);
        let mut app = Command::new(env!("CARGO_BIN_EXE_nuc"))
            .args(["run", "--port", "0"])
            .arg(example(project))
            .env("DATABASE", &database)
            .env("TASKS_TOKEN", "secret")
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(app.stdout.take().unwrap()).read_line(&mut line).unwrap();
        (app, line.trim().rsplit(':').next().unwrap().to_string(), database)
    };
    let get = |path: &str, token: &str| {
        format!("GET {path} HTTP/1.1\r\nhost: x\r\nconnection: close\r\nx-tasks-token: {token}\r\n\r\n")
    };
    let (mut open, port, database) = serve("examples-backend/store_api");
    let answers = [
        ask(&port, &get("/.nuclear/contract.json", "")),
        ask(&port, &get("/.nuclear/openapi.json", "")),
        ask(&port, &get("/openapi.json", "")),
    ];
    open.kill().unwrap();
    let _ = open.wait();
    let _ = std::fs::remove_file(&database);
    let (mut guarded, port, database) = serve("examples-backend/tasks_api");
    let refused = [
        ask(&port, &get("/.nuclear/contract.json", "wrong")),
        ask(&port, &get("/.nuclear/contract.json", "secret")),
        ask(&port, &get("/openapi.json", "secret")),
    ];
    guarded.kill().unwrap();
    let _ = guarded.wait();
    let _ = std::fs::remove_file(&database);

    let own = nuclear_interpreter::synapsis::contract::of(&example("examples-backend/store_api"));
    let read = |body: &str| serde_json::from_str::<serde_json::Value>(body).unwrap();
    assert!(answers.iter().all(|(status, _)| status.contains("200")), "{answers:?}");
    assert_eq!(read(&answers[0].1), own);
    assert_eq!(read(&answers[1].1), openapi(&own));
    assert_eq!(answers[2].1, answers[1].1);
    assert!(read(&answers[1].1)["paths"]["/customers/{id}"]["get"].is_object());
    let statuses: Vec<&str> = refused.iter().map(|(status, _)| status.split(' ').nth(1).unwrap_or("")).collect();
    assert_eq!(statuses, ["401", "200", "404"]);
}
