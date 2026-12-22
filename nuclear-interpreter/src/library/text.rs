//! `string` (library.md §1). Positions count code units of UTF-16, as the reference says.

use super::{int, opt_int, string};
use crate::interp::Interp;
use crate::value::*;
use std::sync::Arc;

pub fn length(s: &str) -> i64 {
    if s.is_ascii() { s.len() as i64 } else { s.encode_utf16().count() as i64 }
}

/// The text from `start` to `end` (exclusive), both clamped.
pub fn slice(s: &str, start: i64, end: i64) -> String {
    let len = length(s);
    // a negative position counts from the end
    let at = |i: i64| (if i < 0 { len + i } else { i }).clamp(0, len) as usize;
    let (a, b) = (at(start), at(end));
    if a >= b {
        String::new()
    } else if s.is_ascii() {
        s[a..b].to_string()
    } else {
        String::from_utf16_lossy(&s.encode_utf16().collect::<Vec<u16>>()[a..b])
    }
}

/// A position in bytes as a position in code units.
fn unit_index(s: &str, byte: usize) -> i64 {
    length(&s[..byte])
}

pub fn from_codes(it: &Interp, args: Args) -> R {
    let codes: Vec<u16> = it
        .items(args.pos.first().unwrap_or(&Value::Null))?
        .iter()
        .map(|v| if let Value::Int(i) = v { *i as u16 } else { 0 })
        .collect();
    Ok(Value::str(String::from_utf16_lossy(&codes)))
}

pub fn property(s: &Arc<str>, name: &str) -> Option<R> {
    Some(Ok(match name {
        "length" => Value::Int(length(s)),
        "isEmpty" => Value::Bool(s.is_empty()),
        _ => return None,
    }))
}

fn pad(s: &str, width: i64, fill: &str, start: bool) -> String {
    let missing = width - length(s);
    if missing <= 0 || fill.is_empty() {
        return s.to_string();
    }
    let filler: String = fill.chars().cycle().take(missing as usize).collect();
    if start { format!("{filler}{s}") } else { format!("{s}{filler}") }
}

pub fn method(it: &Interp, s: &Arc<str>, name: &str, args: &Args) -> Option<R> {
    let text = |i: usize| string(it, args, i, "text");
    Some((|| {
        Ok(match name {
            "codeAt" => {
                let i = int(it, args, 0, "index")?;
                match s.encode_utf16().nth(i.max(0) as usize) {
                    Some(c) if i >= 0 => Value::Int(c as i64),
                    _ => return Err(it.error(format!("index {i} out of range"))),
                }
            }
            "upper" => Value::str(s.to_uppercase()),
            "lower" => Value::str(s.to_lowercase()),
            "trim" => Value::str(s.trim()),
            "trimStart" => Value::str(s.trim_start()),
            "trimEnd" => Value::str(s.trim_end()),
            "startsWith" => Value::Bool(s.starts_with(&*text(0)?)),
            "endsWith" => Value::Bool(s.ends_with(&*text(0)?)),
            "indexOf" => Value::Int(s.find(&*text(0)?).map(|b| unit_index(s, b)).unwrap_or(-1)),
            "lastIndexOf" => Value::Int(s.rfind(&*text(0)?).map(|b| unit_index(s, b)).unwrap_or(-1)),
            "substring" => {
                let start = int(it, args, 0, "start")?;
                Value::str(slice(s, start, opt_int(args, 1, "end").unwrap_or(i64::MAX)))
            }
            "split" => match args.pos.first() {
                Some(Value::Str(sep)) if sep.is_empty() => {
                    Value::list(s.chars().map(|c| Value::str(c.to_string())).collect())
                }
                Some(Value::Str(sep)) => Value::list(s.split(&**sep).map(Value::str).collect()),
                Some(other) => return super::text_with(it, s, name, other, args),
                None => return Err(it.error("split takes a separator")),
            },
            "chars" => Value::list(s.chars().map(|c| Value::str(c.to_string())).collect()),
            "replace" | "replaceAll" => match (args.pos.first(), args.pos.get(1)) {
                (Some(Value::Str(from)), Some(Value::Str(to))) if name == "replace" => {
                    Value::str(s.replacen(&**from, to, 1))
                }
                (Some(Value::Str(from)), Some(Value::Str(to))) => Value::str(s.replace(&**from, to)),
                (Some(other), _) => return super::text_with(it, s, name, other, args),
                _ => return Err(it.error(format!("{name} takes what to replace and its replacement"))),
            },
            "repeat" => Value::str(s.repeat(int(it, args, 0, "n")?.max(0) as usize)),
            "padStart" | "padEnd" => {
                let fill = match args.get(1, "fill") {
                    Some(Value::Str(f)) => f.clone(),
                    _ => Arc::from(" "),
                };
                Value::str(pad(s, int(it, args, 0, "width")?, &fill, name == "padStart"))
            }
            "toInt" => s.trim().parse::<i64>().map(Value::Int).unwrap_or(Value::Null),
            "toDouble" => {
                let t = s.trim();
                // only what every target reads as a number
                let plain =
                    !t.is_empty() && t.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'));
                if plain { t.parse::<f64>().map(Value::Double).unwrap_or(Value::Null) } else { Value::Null }
            }
            "compareTo" => Value::Int(match (**s).cmp(&*text(0)?) {
                std::cmp::Ordering::Less => -1,
                std::cmp::Ordering::Equal => 0,
                std::cmp::Ordering::Greater => 1,
            }),
            "toString" => Value::Str(s.clone()),
            _ => return super::text_more(it, s, name, args),
        })
    })())
    .and_then(|r: R| match r {
        Err(crate::interp::Flow::Break) => None,
        r => Some(r),
    })
}
