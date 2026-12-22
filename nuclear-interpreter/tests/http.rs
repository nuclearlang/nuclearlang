//! `Http.serve`: a program that serves is asked over a real socket.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};

const PROGRAM: &str = r#"
Note(id: int, text: string)

main() void
  notes: Note[] = []
  server: Server? = null
  server = Http.serve(port = 0, handler = (request: Request) =>
    match request.path
      "/" -> Response("hello ${request.query["name"] ?? "nobody"}")
      "/notes" ->
        data = request.json()
        notes.add(Note(notes.length + 1, data["text"]))
        Response.json(notes, status = 201)
      "/agent" -> Response(request.headers["user-agent"] ?? "none", headers = { "x-method": request.method })
      "/slow" ->
        ~delay(300)
        Response("slow")
      "/broken" -> throw Error("on purpose")
      "/stop" ->
        server?.stop()
        Response("bye")
      _ -> Response("no ${request.path}", status = 404)
  )
  print(server.port)
"#;

/// The status line, the headers in lower case and the body of one request on its own connection.
fn ask(port: &str, request: &str) -> (String, String, String) {
    let mut stream = TcpStream::connect(format!("127.0.0.1:{port}")).unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((&answer, ""));
    let (status, headers) = head.split_once("\r\n").unwrap_or((head, ""));
    (status.to_string(), headers.to_lowercase(), body.to_string())
}

fn get(port: &str, path: &str) -> (String, String, String) {
    ask(port, &format!("GET {path} HTTP/1.1\r\nhost: test\r\nuser-agent: nuc-test\r\nconnection: close\r\n\r\n"))
}

#[test]
fn a_program_serves_until_its_server_stops() {
    let dir = std::env::temp_dir().join(format!("nuc-http-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("main.nuc");
    std::fs::write(&file, PROGRAM).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_nuc"))
        .arg(&file)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut port = String::new();
    BufReader::new(child.stdout.take().unwrap()).read_line(&mut port).unwrap();
    let port = port.trim();
    assert!(port.parse::<u16>().is_ok_and(|p| p > 0), "the program did not print its port: {port:?}");

    let (status, headers, body) = get(port, "/?name=Ana%20Mar%C3%ADa");
    assert_eq!((status.as_str(), body.as_str()), ("HTTP/1.1 200 OK", "hello Ana María"));
    assert!(headers.contains("content-type: text/plain; charset=utf-8"), "{headers}");

    let json = r#"{"text":"first"}"#;
    let post = format!(
        "POST /notes HTTP/1.1\r\nhost: test\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{json}",
        json.len()
    );
    let (status, headers, body) = ask(port, &post);
    assert_eq!((status.as_str(), body.as_str()), ("HTTP/1.1 201 Created", r#"[{"id":1,"text":"first"}]"#));
    assert!(headers.contains("content-type: application/json"), "{headers}");

    let (_, headers, body) = get(port, "/agent");
    assert_eq!(body, "nuc-test");
    assert!(headers.contains("x-method: get"), "{headers}");

    assert_eq!(get(port, "/nothing").0, "HTTP/1.1 404 Not Found");
    assert_eq!(get(port, "/broken").0, "HTTP/1.1 500 Internal Server Error");

    // requests are answered at the same time: four slow ones take about as long as one
    let started = std::time::Instant::now();
    std::thread::scope(|s| {
        let asked: Vec<_> = (0..4).map(|_| s.spawn(|| get(port, "/slow").2)).collect();
        for a in asked {
            assert_eq!(a.join().unwrap(), "slow");
        }
    });
    assert!(started.elapsed() < std::time::Duration::from_millis(900), "{:?}", started.elapsed());

    assert_eq!(get(port, "/stop").2, "bye");
    let out = child.wait_with_output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stderr).trim(), "Http.serve: on purpose");
}
