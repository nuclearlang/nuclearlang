//! The app's WebSocket: the same controllers over one socket, and the events the app publishes pushed to the
//! clients that follow their topic. A frame is JSON text (the backend's reference, "The app's WebSocket").

use super::web::{self, Answer};
use crate::interp::Interp;
use crate::library::json;
use crate::value::*;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

/// What the app sends on a socket.
pub enum Out {
    Text(String),
    /// The socket is closed with this code.
    Close(u16),
}

/// One client of the socket.
pub struct Client {
    id: usize,
    /// The headers of its upgrade, with their names in lower case.
    headers: Vec<(String, String)>,
    topics: Mutex<HashSet<String>>,
    /// Sends an event to it.
    push: Box<dyn Fn(Out) + Send + Sync>,
}

/// The headers of a connection: a frame never gives them.
const OF_THE_CONNECTION: [&str; 8] =
    ["host", "content-length", "transfer-encoding", "connection", "upgrade", "keep-alive", "te", "trailer"];
const METHODS: [&str; 6] = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE"];

/// The path of the app's socket (`WebSocketServer(path = "ws")` → `/ws`), when it has one.
pub fn path(it: &Interp) -> R<Option<String>> {
    let connections = match super::config(it)?.and_then(|c| c.get("connections")) {
        Some(list) => it.items(&list)?,
        None => Vec::new(),
    };
    Ok(connections.iter().find_map(|c| match c {
        Value::Object(o) if o.class.is_a("WebSocketServer") => {
            Some(format!("/{}", o.get("path").map(|p| p.display()).unwrap_or_default().trim_matches('/')))
        }
        _ => None,
    }))
}

/// A client that asks for the socket: it is one of the app's now, or the answer that refuses it.
pub fn open(
    it: &Interp,
    at: &str,
    headers: Vec<(String, String)>,
    push: Box<dyn Fn(Out) + Send + Sync>,
) -> R<Result<Arc<Client>, Answer>> {
    if path(it)?.as_deref() != Some(at) {
        return Ok(Err(web::refuse(404, "not found", None)));
    }
    if let Some((status, message)) = web::app_refusal(it, &headers)? {
        return Ok(Err(web::refuse(status, &message, None)));
    }
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
    let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let client = Arc::new(Client { id, headers, topics: Mutex::default(), push });
    it.app.sockets.lock().unwrap().push(client.clone());
    Ok(Ok(client))
}

pub fn close(it: &Interp, client: &Client) {
    it.app.sockets.lock().unwrap().retain(|c| c.id != client.id);
}

/// An event the app published: to every client that follows its topic.
pub fn publish(it: &Interp, topic: &str, data: &Value) {
    let clients: Vec<Arc<Client>> = it.app.sockets.lock().unwrap().clone();
    for client in clients.iter().filter(|c| c.topics.lock().unwrap().contains(topic)) {
        let mut frame = String::from("{\"event\":");
        json::encode(&Value::str(topic), &mut frame);
        frame.push_str(",\"data\":");
        json::encode(data, &mut frame);
        frame.push('}');
        (client.push)(Out::Text(frame));
    }
}

/// One frame of a client: the answer to its request, nothing for a topic followed or left, or the close of a
/// frame that is not one of the socket's.
pub fn frame(it: &Interp, client: &Client, text: &str) -> Option<Out> {
    if text.len() as i64 > super::limit(it, "maxBodySize", web::MAX_BODY) {
        return Some(Out::Close(1009));
    }
    let read = if web::depth(text) <= web::MAX_DEPTH { json::decode(it, text).ok() } else { None };
    let Some(Value::Map(map)) = read else { return Some(Out::Close(1003)) };
    let get = |name: &str| map.read().unwrap().values().find(|(k, _)| k.display() == name).map(|(_, v)| v.clone());
    for (word, follow) in [("subscribe", true), ("unsubscribe", false)] {
        match get(word) {
            Some(Value::Str(topic)) => {
                let mut topics = client.topics.lock().unwrap();
                match follow {
                    true => topics.insert(topic.to_string()),
                    false => topics.remove(&*topic),
                };
                return None;
            }
            Some(_) => return Some(Out::Close(1003)),
            None => {}
        }
    }
    let (Some(Value::Str(method)), Some(Value::Str(address))) = (get("method"), get("path")) else {
        return Some(Out::Close(1003));
    };
    // a frame's own headers replace the upgrade's of the same name
    let mut headers = client.headers.clone();
    match get("headers") {
        None | Some(Value::Null) => {}
        Some(Value::Map(own)) => {
            for (name, value) in own.read().unwrap().values() {
                let (name, Value::Str(value)) = (name.display().to_lowercase(), value) else {
                    return Some(Out::Close(1003));
                };
                if OF_THE_CONNECTION.contains(&name.as_str())
                    || name.starts_with("sec-websocket-")
                    || name.starts_with("proxy-")
                {
                    continue;
                }
                headers.retain(|(n, _)| *n != name);
                headers.push((name, value.to_string()));
            }
        }
        Some(_) => return Some(Out::Close(1003)),
    }
    let body = match get("body") {
        None | Some(Value::Null) => Vec::new(),
        Some(body) => {
            headers.retain(|(n, _)| n != "content-type");
            headers.push(("content-type".to_string(), "application/json".to_string()));
            let mut text = String::new();
            json::encode(&body, &mut text);
            text.into_bytes()
        }
    };
    let (at, query) = address.split_once('?').unwrap_or((&address, ""));
    let answer = if !METHODS.contains(&&*method) {
        web::refuse(405, "method not allowed", None)
    } else if !at.starts_with('/') || at.starts_with("//") {
        // a path that leaves the app: nothing does
        web::refuse(404, "not found", None)
    } else {
        web::handle(it, &method, at, query, &headers, &body)
    };
    let mut out = String::from("{\"id\":");
    json::encode(&get("id").unwrap_or(Value::Null), &mut out);
    out.push_str(&format!(",\"status\":{},\"body\":{}}}", answer.status, answer.body.as_deref().unwrap_or("null")));
    Some(Out::Text(out))
}

// ---------- a test's socket ----------

pub const TEST_SOCKET: [&str; 5] = ["request", "subscribe", "unsubscribe", "next", "close"];

/// What a test's sockets were pushed, by the socket's id.
type Pushed = std::sync::mpsc::Receiver<Out>;

/// `app.socket(path = "/ws", headers)` of a test: `Ok` of an `AppSocket`, or `Err` with the status that refused it.
pub fn test_open(it: &Interp, args: &Args) -> R {
    let at = args.get(0, "path").map_or("/ws".to_string(), |p| p.display());
    let (push, pushed) = std::sync::mpsc::channel();
    let push = Box::new(move |out| {
        let _ = push.send(out);
    });
    match open(it, &at, web::header_list(args.get(usize::MAX, "headers")), push)? {
        Ok(client) => {
            let id = client.id as i64;
            it.app.test_sockets.lock().unwrap().insert(id, (client, pushed));
            let class = it.program.classes.get("AppSocket").ok_or_else(|| it.error("AppSocket is not defined"))?;
            Ok(Value::ok(it.construct(class, Args::of(vec![Value::Int(id)]))?))
        }
        Err(answer) => {
            let class = it.program.classes.get("Error").ok_or_else(|| it.error("Error is not defined"))?;
            let message = match answer.body.as_deref().map(|b| json::decode(it, b)) {
                Some(Ok(Value::Map(body))) => {
                    body.read().unwrap().values().find(|(k, _)| k.display() == "message").map(|(_, v)| v.display())
                }
                _ => None,
            };
            let error = it
                .construct(class, Args::of(vec![Value::str(message.unwrap_or_default()), Value::Int(answer.status)]))?;
            Ok(Value::err(error))
        }
    }
}

/// A method of a test's `AppSocket`.
pub fn test_method(it: &Interp, socket: &Object, name: &str, args: Args) -> R {
    let Some(Value::Int(id)) = socket.get("id") else { return Err(it.error("not a socket of the app")) };
    let closed = || it.error("the socket is closed");
    let client = it.app.test_sockets.lock().unwrap().get(&id).map(|(client, _)| client.clone()).ok_or_else(closed)?;
    let text = |i: usize| args.pos.get(i).map(|v| v.display()).unwrap_or_default();
    let sent = |frame: Value| {
        let mut out = String::new();
        json::encode(&frame, &mut out);
        match self::frame(it, &client, &out) {
            Some(Out::Close(code)) => Err(it.error(format!("the app closed the socket with {code}"))),
            Some(Out::Text(answer)) => json::decode(it, &answer),
            None => Ok(Value::Null),
        }
    };
    match name {
        "subscribe" | "unsubscribe" => sent(super::map_of(vec![(name, Value::str(text(0)))])),
        "request" => {
            let mut frame = vec![("id", Value::Int(1)), ("method", Value::str(text(0))), ("path", Value::str(text(1)))];
            for name in ["body", "headers"] {
                if let Some(value) = args.get(usize::MAX, name) {
                    frame.push((name, value.clone()));
                }
            }
            let Value::Map(answer) = sent(super::map_of(frame))? else {
                return Err(it.error("the app gave no answer"));
            };
            let get = |name: &str| {
                let found = answer.read().unwrap().values().find(|(k, _)| k.display() == name).map(|(_, v)| v.clone());
                found.unwrap_or(Value::Null)
            };
            let class = it.program.classes.get("HttpAnswer").ok_or_else(|| it.error("HttpAnswer is not defined"))?;
            it.construct(class, Args::of(vec![get("status"), get("body")]))
        }
        "next" => {
            let seconds = match args.get(0, "seconds") {
                Some(Value::Int(s)) => *s as f64,
                Some(Value::Double(s)) => *s,
                _ => 2.0,
            };
            // the lock is not held while it waits: the app pushes from other threads
            let wait = std::time::Duration::from_secs_f64(seconds.clamp(0.0, 3600.0));
            let until = std::time::Instant::now() + wait;
            loop {
                let got = match it.app.test_sockets.lock().unwrap().get(&id) {
                    Some((_, pushed)) => pushed.try_recv().ok(),
                    None => return Err(closed()),
                };
                match got {
                    Some(Out::Text(frame)) => {
                        let Value::Map(event) = json::decode(it, &frame)? else { continue };
                        let get = |name: &str| {
                            let found = event
                                .read()
                                .unwrap()
                                .values()
                                .find(|(k, _)| k.display() == name)
                                .map(|(_, v)| v.clone());
                            found.unwrap_or(Value::Null)
                        };
                        let class = it
                            .program
                            .classes
                            .get("SocketEvent")
                            .ok_or_else(|| it.error("SocketEvent is not defined"))?;
                        return it.construct(class, Args::of(vec![get("event"), get("data")]));
                    }
                    Some(Out::Close(_)) => return Ok(Value::Null),
                    None if std::time::Instant::now() >= until => return Ok(Value::Null),
                    None => std::thread::sleep(std::time::Duration::from_millis(5)),
                }
            }
        }
        _ => {
            close(it, &client);
            it.app.test_sockets.lock().unwrap().remove(&id);
            Ok(Value::Null)
        }
    }
}

pub type TestSockets = Mutex<std::collections::HashMap<i64, (Arc<Client>, Pushed)>>;

// ---------- the socket of a served app ----------

#[cfg(not(target_family = "wasm"))]
pub mod served {
    use super::*;
    use futures_util::{SinkExt, StreamExt};
    use http_body_util::Full;
    use hyper::body::{Bytes, Incoming};
    use hyper_util::rt::TokioIo;
    use tokio_tungstenite::WebSocketStream;
    use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
    use tokio_tungstenite::tungstenite::protocol::{CloseFrame, Role, WebSocketConfig};
    use tokio_tungstenite::tungstenite::{Error, Message, handshake::derive_accept_key};

    /// Whether a request asks for a WebSocket.
    pub fn asked(request: &hyper::Request<Incoming>) -> bool {
        let upgrade = request.headers().get(hyper::header::UPGRADE).and_then(|v| v.to_str().ok());
        upgrade.is_some_and(|v| v.eq_ignore_ascii_case("websocket"))
    }

    fn json(answer: Answer) -> hyper::Response<Full<Bytes>> {
        let mut out = hyper::Response::new(Full::new(Bytes::from(answer.body.unwrap_or_default())));
        *out.status_mut() = hyper::StatusCode::from_u16(answer.status as u16).unwrap_or(hyper::StatusCode::BAD_REQUEST);
        out.headers_mut()
            .insert(hyper::header::CONTENT_TYPE, hyper::header::HeaderValue::from_static("application/json"));
        out
    }

    /// Answers a request that asks for a WebSocket: the upgrade, or the refusal of a guard or of another path.
    pub async fn upgrade(it: Interp, mut request: hyper::Request<Incoming>) -> hyper::Response<Full<Bytes>> {
        let headers: Vec<(String, String)> = request
            .headers()
            .iter()
            .map(|(k, v)| (k.as_str().to_string(), String::from_utf8_lossy(v.as_bytes()).into_owned()))
            .collect();
        let at = request.uri().path().to_string();
        let key = headers.iter().find(|(n, _)| n == "sec-websocket-key").map(|(_, v)| derive_accept_key(v.as_bytes()));
        let Some(key) = key else { return json(web::refuse(400, "not a WebSocket upgrade", None)) };
        let (out, mut outbox) = tokio::sync::mpsc::unbounded_channel();
        let push = Box::new(move |frame| {
            let _ = out.send(frame);
        });
        // the guards are the project's code: on a thread of its own, not on the reactor
        let it2 = it.clone();
        let opened = tokio::task::spawn_blocking(move || {
            (open(&it2, &at, headers, push), super::super::limit(&it2, "maxBodySize", web::MAX_BODY) as usize)
        })
        .await;
        let (client, largest) = match opened {
            Ok((Ok(Ok(client)), largest)) => (client, largest),
            Ok((Ok(Err(refused)), _)) => return json(refused),
            _ => return json(web::refuse(500, "error", None)),
        };
        let upgraded = hyper::upgrade::on(&mut request);
        tokio::spawn(async move {
            if let Ok(io) = upgraded.await {
                // a frame somewhat too large is read whole and closed with 1009; a much larger one is cut
                let most = Some(4 * largest);
                let config = WebSocketConfig::default().max_message_size(most).max_frame_size(most);
                let socket = WebSocketStream::from_raw_socket(TokioIo::new(io), Role::Server, Some(config)).await;
                let (mut sink, mut stream) = socket.split();
                let closing =
                    |code: u16| Message::Close(Some(CloseFrame { code: CloseCode::from(code), reason: "".into() }));
                loop {
                    tokio::select! {
                        sent = outbox.recv() => match sent {
                            Some(Out::Text(text)) => {
                                if sink.send(Message::Text(text.into())).await.is_err() {
                                    break;
                                }
                            }
                            Some(Out::Close(code)) => {
                                let _ = sink.send(closing(code)).await;
                                break;
                            }
                            None => break,
                        },
                        got = stream.next() => match got {
                            Some(Ok(Message::Text(text))) => {
                                // each request runs on its own thread: a slow one does not hold the next
                                let (it, client) = (it.clone(), client.clone());
                                tokio::task::spawn_blocking(move || {
                                    if let Some(out) = frame(&it, &client, text.as_str()) {
                                        (client.push)(out);
                                    }
                                });
                            }
                            Some(Ok(Message::Binary(_))) => {
                                let _ = sink.send(closing(1003)).await;
                                break;
                            }
                            Some(Ok(Message::Close(_))) | None => break,
                            Some(Ok(_)) => {}
                            Some(Err(Error::Capacity(_))) => {
                                let _ = sink.send(closing(1009)).await;
                                break;
                            }
                            Some(Err(_)) => break,
                        },
                    }
                }
            }
            close(&it, &client);
        });
        let mut out = hyper::Response::new(Full::new(Bytes::new()));
        *out.status_mut() = hyper::StatusCode::SWITCHING_PROTOCOLS;
        let headers = out.headers_mut();
        headers.insert(hyper::header::UPGRADE, hyper::header::HeaderValue::from_static("websocket"));
        headers.insert(hyper::header::CONNECTION, hyper::header::HeaderValue::from_static("Upgrade"));
        if let Ok(key) = hyper::header::HeaderValue::from_str(&key) {
            headers.insert("sec-websocket-accept", key);
        }
        out
    }
}
