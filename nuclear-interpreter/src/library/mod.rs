//! The standard library (library.md): each member is found by the receiver's value. Only Nuclear's names.

mod bytes;
pub mod dates;
pub mod exact;
#[cfg(not(target_family = "wasm"))]
pub mod http;
mod io;
pub mod json;

/// One request to another server, answered whole: its status and its body as text. An error status is an answer.
#[cfg(not(target_family = "wasm"))]
pub fn fetch(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: Option<&str>,
    seconds: f64,
) -> Result<(i64, String), String> {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs_f64(seconds.clamp(0.001, 86_400.0))))
        .http_status_as_error(false)
        .build();
    let agent = ureq::Agent::new_with_config(config);
    let mut request = ureq::http::Request::builder().method(method).uri(url);
    for (name, value) in headers {
        request = request.header(name.as_str(), value.as_str());
    }
    let request = request.body(body.unwrap_or("").to_string()).map_err(|e| e.to_string())?;
    let mut answer = agent.run(request).map_err(|e| e.to_string())?;
    let text = answer.body_mut().read_to_string().map_err(|e| e.to_string())?;
    Ok((i64::from(answer.status().as_u16()), text))
}

/// WebAssembly has no network of its own.
#[cfg(target_family = "wasm")]
pub fn fetch(_: &str, _: &str, _: &[(String, String)], _: Option<&str>, _: f64) -> Result<(i64, String), String> {
    Err("there is no network here".to_string())
}
mod list;
mod map;
mod number;
pub mod ops;
mod regex;
pub mod text;

use crate::interp::Interp;
use crate::value::*;
use nuclear_syntax::ast::BinaryOp;
use std::cmp::Ordering;
use std::io::Write;
use std::sync::Arc;

const NAMESPACES: &[&str] =
    &["Math", "String", "Set", "Json", "Console", "Files", "Program", "Bytes", "DateTime", "Http"];
const GLOBALS: &[&str] = &["print", "delay", "awaitAll", "Ok", "Err", "Set", "Regex", "DateTime", "Duration"];

/// An object of the library: `Math`, `String`.
pub fn namespace(name: &str) -> Option<&'static str> {
    NAMESPACES.iter().copied().find(|n| *n == name)
}

/// A function every program has.
pub fn global_name(name: &str) -> Option<&'static str> {
    GLOBALS.iter().copied().find(|n| *n == name)
}

pub fn global(it: &Interp, name: &str, args: Args) -> R {
    match name {
        "print" => {
            let line: Vec<String> = args.pos.iter().map(Value::display).collect();
            let mut out = std::io::stdout().lock();
            let _ = writeln!(out, "{}", line.join(" "));
            Ok(Value::Null)
        }
        "delay" => {
            let ms = int(it, &args, 0, "ms")?;
            std::thread::sleep(std::time::Duration::from_millis(ms.max(0) as u64));
            Ok(Value::Null)
        }
        "awaitAll" => {
            let all = it.items(args.pos.first().unwrap_or(&Value::Null))?;
            Ok(Value::list(all.into_iter().map(|f| it.wait(f)).collect::<R<Vec<_>>>()?))
        }
        "Ok" => Ok(Value::ok(args.pos.into_iter().next().unwrap_or(Value::Null))),
        "Err" => Ok(Value::err(args.pos.into_iter().next().unwrap_or(Value::Null))),
        "Set" => Ok(Value::set(Default::default())),
        "Regex" => regex::new(it, args),
        "DateTime" => dates::local(it, &args),
        "Duration" => dates::duration(it, &args),
        _ => Err(it.error(format!("{name} is not defined"))),
    }
}

pub fn static_get(it: &Interp, ns: &str, name: &str) -> R {
    match ns {
        "Math" => number::math_get(it, name),
        _ => Err(it.error(format!("{ns} has no member {name}"))),
    }
}

pub fn static_call(it: &Interp, ns: &str, name: &str, args: Args) -> R {
    match (ns, name) {
        ("Math", _) => number::math_call(it, name, args),
        ("Set", "of") => map::set_of(it, args),
        ("String", "fromCodes") => text::from_codes(it, args),
        ("Console", _) => io::console(it, name, args),
        ("Files", _) => io::files(it, name, args),
        ("Program", _) => io::program(it, name, args),
        ("Bytes", _) => bytes::static_call(it, name, args),
        ("DateTime", _) => dates::static_call(it, name, args),
        #[cfg(not(target_family = "wasm"))]
        ("Http", _) => http::static_call(it, name, args),
        ("Json", "encode") => {
            let mut out = String::new();
            json::encode(&value(it, &args, 0, "value")?, &mut out);
            Ok(Value::str(out))
        }
        ("Json", "decode") => json::decode(it, &string(it, &args, 0, "text")?),
        _ => Err(it.error(format!("{ns} has no method {name}"))),
    }
}

/// A property (no parentheses) of a value of the library; `None` when it has none of that name.
pub fn property(it: &Interp, v: &Value, name: &str) -> Option<R> {
    match v {
        Value::Str(s) => text::property(s, name),
        Value::List(l) => list::property(it, l, name),
        Value::Map(m) => map::property(m, name),
        Value::Set(s) => map::set_property(s, name),
        Value::Int(_) | Value::Double(_) => number::property(v, name),
        Value::Bytes(b) => bytes::property(b, name),
        Value::Match(m) => regex::match_property(m, name),
        Value::Date { .. } | Value::Duration(_) => dates::property(v, name),
        _ => None,
    }
}

pub fn method(it: &Interp, v: &Value, name: &str, args: Args) -> R {
    let found = match v {
        Value::Str(s) => text::method(it, s, name, &args),
        Value::List(l) => list::method(it, l, name, &args),
        Value::Map(m) => map::method(it, m, name, &args),
        Value::Set(s) => map::set_method(it, s, name, &args),
        Value::Int(_) | Value::Double(_) => {
            number::method(it, v, name, &args).or_else(|| exact::from_number(it, v, name))
        }
        Value::Bytes(b) => bytes::method(it, b, name, &args),
        Value::Regex(re) => regex::method(it, re, name, &args),
        Value::Date { .. } => dates::method(it, v, name, &args),
        Value::BigInt(_) | Value::BigDouble(_) => exact::method(it, v, name, &args),
        Value::Match(m) if name == "group" => Some(string(it, &args, 0, "name").map(|n| {
            m.names.iter().find(|(name, _)| **name == *n).map(|(_, i)| regex::group(m, *i)).unwrap_or(Value::Null)
        })),
        _ => None,
    };
    match found {
        Some(r) => r,
        None if name == "toString" => Ok(Value::str(v.display())),
        None => Err(it.error(format!("{} has no method {name}", v.display()))),
    }
}

/// Whether `name` is a method of the library on this value (a map's other names are its keys).
pub fn is_method(v: &Value, name: &str) -> bool {
    matches!(v, Value::Map(_)) && matches!(name, "remove" | "toString")
}

/// `value is Name` for a type of the library.
pub fn is_type(_v: &Value, _name: &str) -> bool {
    false
}

/// The order of two values of the library that are not numbers or texts.
pub fn compare_any(a: &Value, b: &Value) -> Option<Ordering> {
    if let (Value::Duration(x), Value::Duration(y)) = (a, b) {
        return Some(x.cmp(y));
    }
    if exact::is_exact(a) || exact::is_exact(b) {
        return exact::compare(a, b);
    }
    ops::compare(a, b)
}

/// An operator on values of the library that are not numbers or texts.
pub fn operator(it: &Interp, op: BinaryOp, l: &Value, r: &Value) -> Option<R> {
    if exact::is_exact(l) || exact::is_exact(r) {
        return exact::operator(it, op, l, r);
    }
    match (op, l, r) {
        (BinaryOp::Add, Value::Duration(a), Value::Duration(b)) => Some(Ok(Value::Duration(a + b))),
        (BinaryOp::Sub, Value::Duration(a), Value::Duration(b)) => Some(Ok(Value::Duration(a - b))),
        _ => None,
    }
}

pub fn index(it: &Interp, object: &Value, index: &Value) -> R {
    match (object, index) {
        (Value::List(l), Value::Int(i)) => {
            let l = l.read().unwrap();
            match l.get(*i as usize) {
                Some(v) if *i >= 0 => Ok(v.clone()),
                _ => Err(it.error(format!("index {i} out of range (length {})", l.len()))),
            }
        }
        (Value::Str(s), Value::Int(i)) if *i >= 0 => Ok(Value::str(text::slice(s, *i, *i + 1))),
        (Value::Map(m), key) => Ok(m.read().unwrap().get(&key.key()).map(|(_, v)| v.clone()).unwrap_or(Value::Null)),
        (Value::Bytes(b), Value::Int(i)) => match b.get(*i as usize) {
            Some(x) if *i >= 0 => Ok(Value::Int(*x as i64)),
            _ => Err(it.error(format!("index {i} out of range (length {})", b.len()))),
        },
        (Value::Match(m), Value::Int(i)) => Ok(regex::group(m, (*i).max(0) as usize)),
        (Value::Null, _) => Err(it.error("an element of null")),
        _ => Err(it.error(format!("{} has no elements", object.display()))),
    }
}

// ---------- arguments ----------

pub fn int(it: &Interp, args: &Args, i: usize, name: &str) -> R<i64> {
    match args.get(i, name) {
        Some(Value::Int(n)) => Ok(*n),
        Some(Value::Double(d)) if d.fract() == 0.0 => Ok(*d as i64),
        _ => Err(it.error(format!("the argument {name} must be an int"))),
    }
}

pub fn opt_int(args: &Args, i: usize, name: &str) -> Option<i64> {
    match args.get(i, name) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    }
}

pub fn num(it: &Interp, args: &Args, i: usize, name: &str) -> R<f64> {
    args.get(i, name).and_then(Value::as_f64).ok_or_else(|| it.error(format!("the argument {name} must be a number")))
}

pub fn string(it: &Interp, args: &Args, i: usize, name: &str) -> R<Arc<str>> {
    match args.get(i, name) {
        Some(Value::Str(s)) => Ok(s.clone()),
        _ => Err(it.error(format!("the argument {name} must be a string"))),
    }
}

pub fn value(it: &Interp, args: &Args, i: usize, name: &str) -> R<Value> {
    args.get(i, name).cloned().ok_or_else(|| it.error(format!("the argument {name} is missing")))
}

/// A member of `string` that takes a value of another area (a `Regex`).
pub fn text_with(it: &Interp, s: &Arc<str>, name: &str, other: &Value, args: &Args) -> R {
    match other {
        Value::Regex(re) => regex::text_with(it, s, name, re, args),
        _ => Err(it.error(format!("{name} does not take {}", other.display()))),
    }
}

/// The members of `string` of the other areas (bytes). `Flow::Break`: not a member.
pub fn text_more(_it: &Interp, s: &Arc<str>, name: &str, _args: &Args) -> R {
    match name {
        "toBytes" => Ok(bytes::of(s.as_bytes().to_vec())),
        _ => exact::from_text(s, name).ok_or(crate::interp::Flow::Break),
    }
}

/// A text of an address as it was before it was encoded: `%41` is `A`, `+` a blank (a query's rule).
pub fn decode(text: &str) -> String {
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
