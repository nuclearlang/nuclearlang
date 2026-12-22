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
