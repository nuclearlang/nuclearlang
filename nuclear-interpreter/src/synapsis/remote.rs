//! An HTTP repository: a repository whose methods have a verb (`@get`, `@post`, ...) and no body is another API,
//! called over the app's `Http(baseUrl)` connection (the backend's reference, "An HTTP repository").

use super::{decorator, decorator_arg, model};
use crate::interp::Interp;
use crate::library::json;
use crate::program::Class;
use crate::value::*;
use nuclear_syntax::ast::*;

const VERBS: [&str; 5] = ["get", "post", "put", "patch", "delete"];

/// The verb of a method that calls another API: it has one, and no body.
pub fn verb(decl: &'static Decl) -> Option<&'static Decorator> {
    match decl.body {
        Body::None => decl.decorators.iter().find(|d| VERBS.contains(&d.name.as_str())),
        _ => None,
    }
}

/// What a request carries of a value, in its path or its query.
fn text(v: &Value) -> String {
    match v {
        Value::Str(_) | Value::Int(_) | Value::Double(_) | Value::Bool(_) => v.display(),
        other => {
            let mut out = String::new();
            json::encode(other, &mut out);
            out.trim_matches('"').to_string()
        }
    }
}

/// A text as one piece of an address.
fn escaped(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// The repository's path, then the method's, with no doubled slash.
fn join(parts: &[&str]) -> String {
    parts.iter().map(|p| p.trim_matches('/')).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("/")
}

/// The `Ok` type of `Result<Error, T>`, or the type itself.
fn answered(ty: &'static Option<Type>) -> (bool, Option<&'static Type>) {
    match ty.as_ref().map(|t| (&t.kind, t)) {
        Some((TypeKind::Named { name, args }, _)) if name == "Result" => (true, args.get(1)),
        Some((TypeKind::Named { name, .. }, _)) if name == "void" => (false, None),
        Some((_, ty)) => (false, Some(ty)),
        None => (false, None),
    }
}

/// Calls the API: `given` are the method's parameters with their values.
pub fn call(
    it: &Interp,
    class: &'static Class,
    decl: &'static Decl,
    verb: &'static Decorator,
    given: Vec<(&'static str, Value)>,
) -> R {
    let method = verb.name.to_uppercase();
    let of_repository = |name: &str| {
        let found =
            decorator(&class.decl.decorators, "repository").and_then(|d| decorator_arg(it, d, usize::MAX, name));
        found.map(|v| v.display())
    };
    let base = of_repository("path").unwrap_or_default();
    let own = decorator_arg(it, verb, 0, "path").map(|p| p.display()).unwrap_or_default();
    // `:name` in the path takes the parameter of that name
    let mut used = Vec::new();
    let mut path = String::new();
    let template = join(&[&base, &own]);
    let mut rest = template.as_str();
    while let Some(at) = rest.find(':') {
        let name: String = rest[at + 1..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        path.push_str(&rest[..at]);
        match given.iter().find(|(n, _)| *n == name && !name.is_empty()) {
            Some((n, value)) => {
                used.push(*n);
                path.push_str(&escaped(&text(value)));
            }
            None => path.push_str(&rest[at..at + 1 + name.len()]),
        }
        rest = &rest[at + 1 + name.len()..];
    }
    path.push_str(rest);
    let others: Vec<&(&'static str, Value)> = given.iter().filter(|(n, v)| !used.contains(n) && !v.is_null()).collect();
    let mut body = None;
    if matches!(method.as_str(), "GET" | "DELETE") {
        let mut pairs = Vec::new();
        for (name, value) in &others {
            // a list is its name once per item
            let items = if matches!(value, Value::List(_)) { it.items(value)? } else { vec![value.clone()] };
            pairs.extend(items.iter().map(|item| format!("{}={}", escaped(name), escaped(&text(item)))));
        }
        if !pairs.is_empty() {
            path = format!("{path}?{}", pairs.join("&"));
        }
    } else if !others.is_empty() {
        // a single model is the body itself; anything else is an object of the parameters
        let mut out = String::new();
        match others.as_slice() {
            [(_, model @ Value::Object(_))] => json::encode(model, &mut out),
            _ => json::encode(&super::map_of(others.iter().map(|(n, v)| (*n, v.clone())).collect()), &mut out),
        }
        body = Some(out);
    }

    let (is_result, ty) = answered(&decl.ret);
    let error = |name: &str, message: String, status: i64| -> R {
        let class = it.program.classes.get(name).ok_or_else(|| it.error(format!("{name} is not defined")))?;
        let args =
            if name == "Error" { vec![Value::str(message), Value::Int(status)] } else { vec![Value::str(message)] };
        let error = it.construct(class, Args::of(args))?;
        // a method that answers no Result throws what the API refused
        if is_result { Ok(Value::err(error)) } else { Err(crate::interp::Flow::Throw(error)) }
    };
    let name = of_repository("connection").unwrap_or("default".to_string());
    let connections = match super::config(it)?.and_then(|c| c.get("connections")) {
        Some(list) => it.items(&list)?,
        None => Vec::new(),
    };
    let connection = connections.iter().find_map(|c| match c {
        Value::Object(o) if o.class.is_a("Http") && o.get("name").is_some_and(|n| n.display() == name) => {
            Some(o.clone())
        }
        _ => None,
    });
    let Some(connection) = connection else {
        return Err(it.error(format!("the Http connection '{name}' is not in the app's connections")));
    };
    let field = |name: &str| connection.get(name);
    let url = format!("{}/{path}", field("baseUrl").map(|u| u.display()).unwrap_or_default().trim_end_matches('/'));
    let mut headers: Vec<(String, String)> = match field("headers") {
        Some(Value::Map(map)) => map.read().unwrap().values().map(|(k, v)| (k.display(), v.display())).collect(),
        _ => Vec::new(),
    };
    if body.is_some() {
        headers.push(("content-type".to_string(), "application/json".to_string()));
    }
    let seconds = match field("timeout") {
        Some(Value::Int(s)) => s as f64,
        Some(Value::Double(s)) => s,
        _ => 30.0,
    };
    let (status, said) = match crate::library::fetch(&method, &url, &headers, body.as_deref(), seconds) {
        Ok(answer) => answer,
        // the address is not in the message: it may hold a key
        Err(why) => return error("Error", format!("{method} {path}: {why}"), 503),
    };
    let read = json::decode(it, &said).ok();
    if status >= 400 {
        let named = |key: &str| match &read {
            Some(Value::Map(map)) => {
                let found = map.read().unwrap().values().find(|(k, _)| k.display() == key).map(|(_, v)| v.clone());
                found.filter(|v| v.truthy()).map(|v| v.display())
            }
            _ => None,
        };
        let message = named("error").or_else(|| named("message")).unwrap_or(said);
        return match status {
            404 => error("NotFound", message, status),
            400 | 422 => error("Invalid", message, status),
            401 => error("Unauthorized", message, status),
            403 => error("Forbidden", message, status),
            409 => error("Conflict", message, status),
            _ => error("Error", message, status),
        };
    }
    let value = match (ty, read) {
        (Some(ty), Some(read)) if status != 204 && !said.is_empty() => model::read(it, ty, &read)?,
        _ => Value::Null,
    };
    Ok(if is_result { Value::ok(value) } else { value })
}
