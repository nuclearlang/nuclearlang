//! The controllers of an app as routes: the guards, the parameters and the body of a request, the answer and the
//! one body of an error. Also the app as a test calls it (`appClient()`).

use super::model::{self, Reason, reason};
use super::{class_of, config, decorator, decorator_arg, inject, map_of};
use crate::interp::{Flow, Interp};
use crate::library::json;
use crate::program::{Class, ClassKind};
use crate::value::*;
use nuclear_syntax::ast::*;
use std::sync::Arc;

pub const CLIENT: [&str; 7] = ["get", "post", "put", "patch", "delete", "request", "socket"];

const VERBS: [&str; 5] = ["get", "post", "put", "patch", "delete"];
/// The largest body an app reads.
pub(crate) const MAX_BODY: i64 = 1 << 20;
/// The deepest JSON an app reads.
pub(crate) const MAX_DEPTH: usize = 512;

enum Segment {
    Fixed(String),
    Param(String),
}

pub struct Route {
    method: String,
    segments: Vec<Segment>,
    class: &'static Class,
    decl: &'static Decl,
    status: i64,
    guards: Vec<Value>,
}

/// What the app answers to one request.
pub struct Answer {
    pub status: i64,
    /// JSON, or nothing.
    pub body: Option<String>,
    pub headers: Vec<(String, String)>,
}

fn encoded(v: &Value) -> String {
    let mut out = String::new();
    json::encode(v, &mut out);
    out
}

/// The body of an error: the same on every target.
pub(crate) fn refuse(status: i64, message: &str, errors: Option<Value>) -> Answer {
    let mut body = vec![("status", Value::Int(status)), ("message", Value::str(message))];
    if let Some(errors) = errors {
        body.push(("errors", errors));
    }
    Answer { status, body: Some(encoded(&map_of(body))), headers: Vec::new() }
}

fn invalid(reasons: Vec<Reason>) -> Answer {
    refuse(400, "invalid", Some(model::listed(reasons)))
}

fn routes(it: &Interp) -> R<Arc<Vec<Route>>> {
    if let Some(routes) = &*it.app.routes.read().unwrap() {
        return Ok(routes.clone());
    }
    let mut routes = Vec::new();
    let parts = |path: &str| path.split('/').filter(|s| !s.is_empty()).map(str::to_string).collect::<Vec<_>>();
    for class in it.program.classes.values().filter(|c| c.word == "controller") {
        let controller = decorator(&class.decl.decorators, "controller");
        let prefix = controller.and_then(|d| decorator_arg(it, d, 0, "path")).map(|p| p.display()).unwrap_or_default();
        let guards = match controller.and_then(|d| decorator_arg(it, d, usize::MAX, "guards")) {
            Some(list) => it.items(&list)?,
            None => Vec::new(),
        };
        for decl in class.methods.values() {
            let Some(verb) = decl.decorators.iter().find(|d| VERBS.contains(&d.name.as_str())) else { continue };
            let path = decorator_arg(it, verb, 0, "path").map(|p| p.display()).unwrap_or_default();
            let segments = parts(&prefix)
                .into_iter()
                .chain(parts(&path))
                .map(|s| match s.strip_prefix('{').and_then(|s| s.strip_suffix('}')).or(s.strip_prefix(':')) {
                    Some(name) => Segment::Param(name.to_string()),
                    None => Segment::Fixed(s),
                })
                .collect();
            let status = match decorator(&decl.decorators, "status").and_then(|d| decorator_arg(it, d, 0, "code")) {
                Some(Value::Int(status)) => status,
                _ if verb.name == "post" => 201,
                _ => 200,
            };
            routes.push(Route {
                method: verb.name.to_uppercase(),
                segments,
                class,
                decl,
                status,
                guards: guards.clone(),
            });
        }
    }
    let routes = Arc::new(routes);
    *it.app.routes.write().unwrap() = Some(routes.clone());
    Ok(routes)
}

/// The first guard that refuses the request: its status and its message.
fn refusal(guards: &[Value], headers: &[(String, String)]) -> Option<(i64, String)> {
    for guard in guards {
        let Value::Object(guard) = guard else { continue };
        if guard.class.is_a("NoOrigin") && headers.iter().any(|(name, _)| name == "origin") {
            return Some((403, "requests from web pages are refused".to_string()));
        }
        if guard.class.is_a("Token") {
            let header = guard.get("header").map(|h| h.display()).unwrap_or_default();
            let wanted = guard.get("value").map(|v| v.display()).unwrap_or_default();
            let name = header.to_lowercase();
            // a header given more than once is not a token: which one counts would be the server's choice
            let mut given = headers.iter().filter(|(n, _)| *n == name).map(|(_, v)| v.trim());
            let mut sent = match (given.next(), given.next()) {
                (Some(one), None) => one,
                _ => "",
            };
            if name == "authorization" {
                sent = sent.strip_prefix("Bearer ").unwrap_or(sent);
            }
            // compared in the same time whatever the place of the first difference
            let same =
                sent.len() == wanted.len() && sent.bytes().zip(wanted.bytes()).fold(0, |d, (a, b)| d | (a ^ b)) == 0;
            // an empty value (a variable of the environment that is not set) refuses every request
            if wanted.is_empty() || !same {
                return Some((401, format!("a valid token in the header '{header}' is required")));
            }
        }
    }
    None
}

/// How deep the lists and objects of a JSON text go: a deeper one than `MAX_DEPTH` is never read.
pub(crate) fn depth(text: &str) -> usize {
    let (mut deep, mut most, mut quoted, mut escaped) = (0usize, 0usize, false, false);
    for b in text.bytes() {
        match b {
            _ if escaped => escaped = false,
            b'\\' if quoted => escaped = true,
            b'"' => quoted = !quoted,
            b'[' | b'{' if !quoted => {
                deep += 1;
                most = most.max(deep);
            }
            b']' | b'}' if !quoted => deep = deep.saturating_sub(1),
            _ => {}
        }
    }
    most
}

fn loose(name: &str) -> String {
    name.replace('_', "").to_lowercase()
}

/// Answers one request: `headers` with their names in lower case, `query` as the address has it.
pub fn handle(it: &Interp, method: &str, path: &str, query: &str, headers: &[(String, String)], body: &[u8]) -> Answer {
    let header = |name: &str| headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str());
    let origin = header("origin");
    let allowed = origin.is_some_and(|origin| allows(it, origin));
    // a browser's question before a request from another origin: answered before the guards, it carries no token
    let mut answer = match (method, origin, header("access-control-request-method")) {
        ("OPTIONS", Some(_), Some(_)) if !allowed => refuse(403, "origin not allowed", None),
        ("OPTIONS", Some(_), Some(_)) => {
            let mut headers = vec![
                (
                    "access-control-allow-methods".to_string(),
                    "GET, HEAD, POST, PUT, PATCH, DELETE, OPTIONS".to_string(),
                ),
                ("access-control-max-age".to_string(), "1800".to_string()),
                (
                    "vary".to_string(),
                    "Origin, Access-Control-Request-Method, Access-Control-Request-Headers".to_string(),
                ),
            ];
            if let Some(asked) = header("access-control-request-headers") {
                headers.push(("access-control-allow-headers".to_string(), asked.to_string()));
            }
            Answer { status: 200, body: None, headers }
        }
        _ => served(it, method, path, query, headers, body),
    };
    if let (true, Some(origin)) = (allowed, origin) {
        answer.headers.push(("access-control-allow-origin".to_string(), origin.to_string()));
        if !answer.headers.iter().any(|(name, _)| name == "vary") {
            answer.headers.push(("vary".to_string(), "Origin".to_string()));
        }
    }
    answer
}

/// Whether the browsers of a web origin may call the app: the `origins` of the `appConfig`; in development also
/// the addresses `NUCLEAR_DEV_ORIGINS` lists and any port of this machine's own.
fn allows(it: &Interp, origin: &str) -> bool {
    let listed = match config(it).ok().flatten().and_then(|c| c.get("origins")) {
        Some(list) => it.items(&list).unwrap_or_default().iter().any(|o| o.display() == origin),
        None => false,
    };
    let set = |name: &str| it.app.env.read().unwrap().get(name).cloned().or_else(|| std::env::var(name).ok());
    if listed || set("NUCLEAR_ENV").as_deref() != Some("development") {
        return listed;
    }
    static LOOPBACK: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"^https?://(localhost|127\.0\.0\.1|\[::1\])(:[0-9]{1,5})?$").expect("a fixed pattern")
    });
    set("NUCLEAR_DEV_ORIGINS").is_some_and(|all| all.split(',').any(|o| o == origin)) || LOOPBACK.is_match(origin)
}

fn served(it: &Interp, method: &str, path: &str, query: &str, headers: &[(String, String)], body: &[u8]) -> Answer {
    match answer(it, method, path, query, headers, body) {
        Ok(answer) => answer,
        Err(flow) => {
            // what nothing handled: its cause is the app's log, never the client's
            if let Flow::Throw(error) = flow {
                eprintln!("{method} {path}: {}", error.display());
            }
            refuse(500, "error", None)
        }
    }
}

/// What the app's own guards refuse of a request or of the socket's upgrade.
pub(crate) fn app_refusal(it: &Interp, headers: &[(String, String)]) -> R<Option<(i64, String)>> {
    let guards = match config(it)?.and_then(|c| c.get("guards")) {
        Some(list) => it.items(&list)?,
        None => Vec::new(),
    };
    Ok(refusal(&guards, headers))
}

fn answer(it: &Interp, method: &str, path: &str, query: &str, headers: &[(String, String)], body: &[u8]) -> R<Answer> {
    #[cfg(not(target_family = "wasm"))]
    let guarded = config(it)?.and_then(|c| c.get("guards")).is_some_and(|g| it.items(&g).is_ok_and(|g| !g.is_empty()));
    if let Some((status, message)) = app_refusal(it, headers)? {
        return Ok(refuse(status, &message, None));
    }
    // the project's contract and its OpenAPI document, behind the app's guards; a guarded app has no /openapi.json
    #[cfg(not(target_family = "wasm"))]
    if let ("GET" | "HEAD", "/.nuclear/contract.json" | "/.nuclear/openapi.json" | "/openapi.json") = (method, path)
        && !(guarded && path == "/openapi.json")
    {
        let (contract, openapi) =
            it.app.documents.get_or_init(|| super::contract::documents(&it.app.root.read().unwrap()));
        let body = if path.ends_with("contract.json") { contract } else { openapi };
        return Ok(Answer { status: 200, body: (method == "GET").then(|| body.clone()), headers: Vec::new() });
    }
    // a path is matched as it is written; an encoded `/` or `\` matches no route
    let given: Vec<String> = path.split('/').skip(1).map(|s| crate::library::decode(&s.replace('+', "%2B"))).collect();
    let routes = routes(it)?;
    let fits = |r: &&Route| {
        r.segments.len() == given.len()
            && r.segments.iter().zip(&given).all(|(s, g)| match s {
                Segment::Fixed(text) => text == g,
                Segment::Param(_) => !g.is_empty() && !g.contains(['/', '\\']),
            })
    };
    let found: Vec<&Route> = if path.starts_with('/') { routes.iter().filter(fits).collect() } else { Vec::new() };
    if found.is_empty() {
        return Ok(refuse(404, "not found", None));
    }
    let mut allowed: Vec<&str> = found.iter().map(|r| r.method.as_str()).collect();
    if allowed.contains(&"GET") {
        allowed.push("HEAD");
    }
    allowed.sort();
    allowed.dedup();
    let allow = ("allow".to_string(), allowed.join(", "));
    if method == "OPTIONS" {
        return Ok(Answer { status: 200, body: None, headers: vec![allow] });
    }
    let wanted = if method == "HEAD" { "GET" } else { method };
    // a fixed segment wins over a parameter
    let fixed = |r: &&&Route| r.segments.iter().map(|s| matches!(s, Segment::Fixed(_))).collect::<Vec<bool>>();
    let Some(route) = found.iter().filter(|r| r.method == wanted).max_by_key(fixed) else {
        let mut refused = refuse(405, "method not allowed", None);
        refused.headers.push(allow);
        return Ok(refused);
    };
    if let Some((status, message)) = refusal(&route.guards, headers) {
        return Ok(refuse(status, &message, None));
    }

    // the parameters are checked before the body
    let pairs: Vec<(String, String)> = query
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|p| p.split_once('=').unwrap_or((p, "")))
        .map(|(k, v)| (crate::library::decode(k), crate::library::decode(v)))
        .collect();
    let params = route.decl.params.as_ref().map(|p| p.list.as_slice()).unwrap_or(&[]);
    let mut values: Vec<Value> = Vec::new();
    let mut reasons = Vec::new();
    let mut from_body = None;
    for (i, p) in params.iter().enumerate() {
        let name = p.name.name.as_str();
        let in_path = route.segments.iter().zip(&given).find_map(|(s, g)| match s {
            Segment::Param(param) if loose(param) == loose(name) => Some(g),
            _ => None,
        });
        let value = match (&p.ty, in_path) {
            (Some(ty), Some(text)) => model::from_text(it, ty, text, name, &mut reasons),
            (None, Some(text)) => Value::str(text),
            (Some(ty), None) if class_of(it, ty).is_some_and(|c| c.kind == ClassKind::Module) => {
                from_body = Some((i, ty));
                Value::Null
            }
            (ty, None) => {
                let mut sent = pairs.iter().filter(|(k, _)| k == name).map(|(_, v)| v.trim());
                match (sent.next(), sent.next(), ty) {
                    // a parameter given twice is none
                    (Some(_), Some(_), Some(ty)) => model::from_text(it, ty, "\0", name, &mut reasons),
                    (Some(text), _, Some(ty)) if !text.is_empty() => model::from_text(it, ty, text, name, &mut reasons),
                    (Some(text), _, None) if !text.is_empty() => Value::str(text),
                    // an empty one is not given: the default, null when it is optional
                    _ => match &p.default {
                        Some(default) => it.eval_const(default)?,
                        None if p.optional || matches!(ty.as_ref().map(|t| &t.kind), Some(TypeKind::Nullable(_))) => {
                            Value::Null
                        }
                        None => {
                            reasons.push(reason(name, "required", ""));
                            Value::Null
                        }
                    },
                }
            }
        };
        values.push(value);
    }
    if !reasons.is_empty() {
        return Ok(invalid(reasons));
    }
    if let Some((i, ty)) = from_body {
        let read = if body.is_empty() {
            Value::Null
        } else {
            let kind = headers.iter().find(|(n, _)| n == "content-type").map(|(_, v)| v.as_str()).unwrap_or("");
            let kind = kind.split(';').next().unwrap_or("").trim().to_lowercase();
            if kind != "application/json" && !(kind.starts_with("application/") && kind.ends_with("+json")) {
                return Ok(refuse(415, "unsupported media type", None));
            }
            if body.len() as i64 > super::limit(it, "maxBodySize", MAX_BODY) {
                return Ok(refuse(413, "content too large", None));
            }
            let read = std::str::from_utf8(body)
                .ok()
                .filter(|text| depth(text) <= MAX_DEPTH)
                .map(|text| json::decode(it, text));
            match read {
                Some(Ok(value)) => value,
                _ => return Ok(invalid(vec![reason("", "json", "")])),
            }
        };
        values[i] = model::from_json(it, ty, false, &read, "", &mut reasons);
        if !reasons.is_empty() {
            return Ok(invalid(reasons));
        }
    }

    let controller = inject(it, route.class)?;
    let called = it.call_decl(route.decl, Some(controller), Some(route.class), Args::of(values), true);
    let given = match called.and_then(|v| it.wait(v)) {
        // what a database refuses for integrity answers 409, on every database
        Err(Flow::Throw(Value::Object(e))) if e.class.is_a("IntegrityViolation") => {
            return Ok(refuse(409, "conflict", None));
        }
        other => other?,
    };
    let mut answer = match &given {
        Value::Result(r) if !r.0 => {
            let (status, message, errors) = match &r.1 {
                Value::Object(e) => (
                    match e.get("status") {
                        Some(Value::Int(status)) => status,
                        _ => 500,
                    },
                    e.get("message").map(|m| m.display()).unwrap_or_default(),
                    e.get("errors").filter(|list| matches!(list, Value::List(l) if !l.read().unwrap().is_empty())),
                ),
                other => (500, other.display(), None),
            };
            refuse(status, &message, errors)
        }
        Value::Result(r) => Answer { status: route.status, body: Some(encoded(&r.1)), headers: Vec::new() },
        value => Answer { status: route.status, body: Some(encoded(value)), headers: Vec::new() },
    };
    if method == "HEAD" {
        answer.body = None;
    }
    Ok(answer)
}

pub(crate) fn header_list(headers: Option<&Value>) -> Vec<(String, String)> {
    match headers {
        Some(Value::Map(map)) => {
            map.read().unwrap().values().map(|(k, v)| (k.display().to_lowercase(), v.display())).collect()
        }
        _ => Vec::new(),
    }
}

/// Serves the app's controllers: a `Server` that is already listening.
#[cfg(not(target_family = "wasm"))]
pub fn serve(it: &Interp, port: i64, host: &str) -> R {
    routes(it)?;
    let handler = Value::native(|it, args| {
        let Some(Value::Object(request)) = args.pos.first() else { return Err(it.error("not a request")) };
        let text = |name: &str| request.get(name).map(|v| v.display()).unwrap_or_default();
        let url = text("url");
        let query = url.split_once('?').map_or("", |(_, q)| q);
        let body = match request.get("body") {
            Some(Value::Bytes(bytes)) => bytes,
            _ => Arc::default(),
        };
        let answer =
            handle(it, &text("method"), &text("path"), query, &header_list(request.get("headers").as_ref()), &body);
        let mut headers = vec![("content-type", Value::str("application/json"))];
        headers.extend(answer.headers.iter().map(|(name, value)| (name.as_str(), Value::str(value))));
        let Some(class) = it.program.classes.get("Response") else { return Err(it.error("Response is not defined")) };
        let body = answer.body.map_or(Value::Null, Value::str);
        it.construct(class, Args::of(vec![body, Value::Int(answer.status), map_of(headers)]))
    });
    crate::library::http::static_call(it, "serve", Args::of(vec![handler, Value::Int(port), Value::str(host)]))
}

/// A request of a test's `appClient()`: the same way in as a client's, with no socket between.
pub fn client(it: &Interp, name: &str, args: Args) -> R {
    if name == "socket" {
        return super::socket::test_open(it, &args);
    }
    let (method, at) = if name == "request" {
        (args.pos.first().map(|m| m.display()).unwrap_or_default(), 1)
    } else {
        (name.to_uppercase(), 0)
    };
    let address = args.pos.get(at).map(|p| p.display()).unwrap_or_default();
    let (path, query) = address.split_once('?').unwrap_or((&address, ""));
    let mut headers = header_list(args.get(usize::MAX, "headers"));
    let body = match args.get(usize::MAX, "body") {
        Some(body) => {
            if !headers.iter().any(|(name, _)| name == "content-type") {
                headers.push(("content-type".to_string(), "application/json".to_string()));
            }
            encoded(body).into_bytes()
        }
        None => Vec::new(),
    };
    let answer = handle(it, &method, path, query, &headers, &body);
    let body = match &answer.body {
        Some(text) => json::decode(it, text)?,
        None => Value::Null,
    };
    match it.program.classes.get("HttpAnswer") {
        Some(class) => it.construct(class, Args::of(vec![Value::Int(answer.status), body])),
        None => Err(it.error("HttpAnswer is not defined")),
    }
}
