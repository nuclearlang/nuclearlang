//! The HTTP server (`Http.serve`): the network is read by an asynchronous reactor, and each request is answered by
//! a thread that runs the program's handler, on every core. The values a program sees (`Request`, `Response`,
//! `Server`) are written in Nuclear: `library/http.nuc`.

use super::{int, value};
use crate::interp::{Flow, Interp, STACK};
use crate::value::*;
use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use indexmap::IndexMap;
use std::convert::Infallible;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use tokio::sync::watch;

/// The largest body a request may bring.
const MAX_BODY: usize = 16 << 20;

struct Running {
    port: i64,
    stop: watch::Sender<bool>,
    /// Whether it stopped, and who waits for it.
    done: Arc<(Mutex<bool>, Condvar)>,
}

static SERVERS: Mutex<Vec<Running>> = Mutex::new(Vec::new());

fn runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            // the threads that run handlers need the room the program's calls need
            .thread_stack_size(STACK)
            .build()
            .expect("the network runtime")
    })
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex =
            |at: usize| std::str::from_utf8(bytes.get(at..at + 2)?).ok().and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], hex(i + 1)) {
            (b'%', Some(byte)) => {
                out.push(byte);
                i += 2;
            }
            (b'+', _) => out.push(b' '),
            (b, _) => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn text_map(pairs: impl Iterator<Item = (String, String)>) -> Value {
    let mut map: IndexMap<HKey, (Value, Value)> = IndexMap::new();
    for (k, v) in pairs {
        let key = Value::str(&k);
        // a name given twice keeps both values
        let v = match map.get(&key.key()) {
            Some((_, Value::Str(old))) => format!("{old}, {v}"),
            _ => v,
        };
        map.insert(key.key(), (key, Value::str(v)));
    }
    Value::map(map)
}

type Answer = hyper::Response<Full<Bytes>>;

fn plain(status: u16, text: &str) -> Answer {
    let mut answer = hyper::Response::new(Full::new(Bytes::from(text.to_string())));
    *answer.status_mut() = hyper::StatusCode::from_u16(status).unwrap_or(hyper::StatusCode::INTERNAL_SERVER_ERROR);
    answer
}

/// Runs the program's handler for one request and turns what it gives into the answer.
fn answer(it: &Interp, handler: &Value, head: hyper::http::request::Parts, host: &str, body: Bytes) -> Answer {
    let path = head.uri.path().to_string();
    let query = head.uri.query().unwrap_or("");
    let pairs = query.split('&').filter(|p| !p.is_empty()).map(|p| {
        let (k, v) = p.split_once('=').unwrap_or((p, ""));
        (decode(k), decode(v))
    });
    let headers =
        head.headers.iter().map(|(k, v)| (k.as_str().to_string(), String::from_utf8_lossy(v.as_bytes()).into_owned()));
    let url = format!("http://{host}{}", head.uri.path_and_query().map(|p| p.as_str()).unwrap_or("/"));
    let Some(class) = it.program.classes.get("Request") else { return plain(500, "Internal Server Error") };
    let request = it.construct(
        class,
        Args::of(vec![
            Value::str(head.method.as_str()),
            Value::str(url),
            Value::str(path),
            text_map(pairs),
            text_map(headers),
            Value::Bytes(Arc::new(body.to_vec())),
        ]),
    );
    let given = request.and_then(|r| it.call(handler, vec![r])).and_then(|v| it.wait(v));
    let response = match given {
        Ok(Value::Object(o)) if o.class.is_a("Response") => o,
        Ok(other) => {
            eprintln!("Http.serve: the handler gave {} and not a Response", other.display());
            return plain(500, "Internal Server Error");
        }
        Err(flow) => {
            if let Flow::Throw(e) = flow {
                eprintln!("Http.serve: {}", e.display());
            }
            return plain(500, "Internal Server Error");
        }
    };
    let (bytes, kind) = match response.get("body") {
        Some(Value::Bytes(b)) => (b.to_vec(), "application/octet-stream"),
        Some(Value::Null) | None => (Vec::new(), "text/plain; charset=utf-8"),
        Some(other) => (other.display().into_bytes(), "text/plain; charset=utf-8"),
    };
    let status = match response.get("status") {
        Some(Value::Int(s)) => s as u16,
        _ => 200,
    };
    let mut out = plain(status, "");
    *out.body_mut() = Full::new(Bytes::from(bytes));
    let mut typed = false;
    if let Some(Value::Map(headers)) = response.get("headers") {
        for (k, v) in headers.read().unwrap().values() {
            let name = hyper::header::HeaderName::from_bytes(k.display().to_lowercase().as_bytes());
            if let (Ok(name), Ok(value)) = (name, hyper::header::HeaderValue::from_str(&v.display())) {
                typed |= name == hyper::header::CONTENT_TYPE;
                out.headers_mut().append(name, value);
            }
        }
    }
    if !typed {
        out.headers_mut().insert(hyper::header::CONTENT_TYPE, hyper::header::HeaderValue::from_static(kind));
    }
    out
}

/// `Http.serve(handler, port = 8000, host = "127.0.0.1")`: a `Server` that is already listening.
fn serve(it: &Interp, args: Args) -> R {
    let handler = value(it, &args, 0, "handler")?;
    let port = if args.get(1, "port").is_some() { int(it, &args, 1, "port")? } else { 8000 };
    let host = match args.get(2, "host") {
        Some(Value::Str(h)) => h.to_string(),
        _ => "127.0.0.1".to_string(),
    };
    let fail = |e: std::io::Error| it.error(format!("{host}:{port}: {e}"));
    let listener = std::net::TcpListener::bind((host.as_str(), port as u16)).map_err(fail)?;
    listener.set_nonblocking(true).map_err(fail)?;
    let port = listener.local_addr().map_err(fail)?.port() as i64;
    let (stop, mut stopped) = watch::channel(false);
    let done = Arc::new((Mutex::new(false), Condvar::new()));
    SERVERS.lock().unwrap().push(Running { port, stop, done: done.clone() });
    let (it2, authority) = (it.clone(), format!("{host}:{port}"));
    let _in_runtime = runtime().enter();
    let listener = tokio::net::TcpListener::from_std(listener).map_err(fail)?;
    runtime().spawn(async move {
        loop {
            let stream = tokio::select! {
                _ = stopped.changed() => break,
                accepted = listener.accept() => match accepted {
                    Ok((stream, _)) => stream,
                    Err(_) => continue,
                },
            };
            let (it, handler, authority) = (it2.clone(), handler.clone(), authority.clone());
            tokio::spawn(async move {
                let service = service_fn(move |request: hyper::Request<Incoming>| {
                    let (it, handler, authority) = (it.clone(), handler.clone(), authority.clone());
                    async move {
                        let (head, body) = request.into_parts();
                        let host = head
                            .headers
                            .get(hyper::header::HOST)
                            .and_then(|h| h.to_str().ok())
                            .unwrap_or(&authority)
                            .to_string();
                        let body = match http_body_util::Limited::new(body, MAX_BODY).collect().await {
                            Ok(body) => body.to_bytes(),
                            Err(_) => return Ok::<_, Infallible>(plain(413, "Payload Too Large")),
                        };
                        // the handler is the program's code: it runs on a thread of its own, not on the reactor
                        let run = tokio::task::spawn_blocking(move || answer(&it, &handler, head, &host, body));
                        Ok(run.await.unwrap_or_else(|_| plain(500, "Internal Server Error")))
                    }
                });
                let _ =
                    hyper::server::conn::http1::Builder::new().serve_connection(TokioIo::new(stream), service).await;
            });
        }
        let (flag, waiters) = &*done;
        *flag.lock().unwrap() = true;
        waiters.notify_all();
    });
    let Some(class) = it.program.classes.get("Server") else { return Err(it.error("Server is not defined")) };
    it.construct(class, Args::of(vec![Value::str(host), Value::Int(port)]))
}

fn wait(port: Option<i64>) {
    let waiting: Vec<Arc<(Mutex<bool>, Condvar)>> =
        SERVERS.lock().unwrap().iter().filter(|s| port.is_none_or(|p| p == s.port)).map(|s| s.done.clone()).collect();
    for done in waiting {
        let (flag, waiters) = &*done;
        let mut stopped = flag.lock().unwrap();
        while !*stopped {
            stopped = waiters.wait(stopped).unwrap();
        }
    }
}

/// A program ends when its last server stops.
pub fn wait_all() {
    wait(None);
}

pub fn static_call(it: &Interp, name: &str, args: Args) -> R {
    match name {
        "serve" => serve(it, args),
        "stop" => {
            let port = int(it, &args, 0, "port")?;
            for s in SERVERS.lock().unwrap().iter().filter(|s| s.port == port) {
                let _ = s.stop.send(true);
            }
            Ok(Value::Null)
        }
        "wait" => {
            wait(Some(int(it, &args, 0, "port")?));
            Ok(Value::Null)
        }
        _ => Err(it.error(format!("Http has no method {name}"))),
    }
}
