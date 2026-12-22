//! `DateTime` and `Duration` (library.md §9). A date is an instant in milliseconds and the way it is read.

use super::{int, string};
use crate::interp::Interp;
use crate::value::*;
use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, TimeZone, Timelike, Utc};

/// The parts of the instant, read in UTC or in the machine's zone.
fn parts(millis: i64, utc: bool) -> Option<NaiveDateTime> {
    if utc {
        Utc.timestamp_millis_opt(millis).single().map(|d| d.naive_utc())
    } else {
        Local.timestamp_millis_opt(millis).single().map(|d| d.naive_local())
    }
}

fn naive(y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64, ms: i64) -> Option<NaiveDateTime> {
    NaiveDate::from_ymd_opt(y as i32, mo as u32, d as u32)?.and_hms_milli_opt(h as u32, mi as u32, s as u32, ms as u32)
}

fn instant(at: NaiveDateTime, utc: bool) -> Option<i64> {
    if utc {
        Some(at.and_utc().timestamp_millis())
    } else {
        Local.from_local_datetime(&at).earliest().map(|d| d.timestamp_millis())
    }
}

fn build(it: &Interp, args: &Args, utc: bool) -> R {
    const NAMES: [&str; 7] = ["year", "month", "day", "hour", "minute", "second", "millisecond"];
    let mut p = [0i64, 1, 1, 0, 0, 0, 0];
    for (i, name) in NAMES.iter().enumerate() {
        if args.get(i, name).is_some() {
            p[i] = int(it, args, i, name)?;
        }
    }
    match naive(p[0], p[1], p[2], p[3], p[4], p[5], p[6]).and_then(|at| instant(at, utc)) {
        Some(millis) => Ok(Value::Date { millis, utc }),
        None => Err(it.error("that date does not exist")),
    }
}

/// What `toIso` writes and the shorter forms of ISO 8601; `None` for any other text.
fn parse(text: &str) -> Option<Value> {
    let b = text.as_bytes();
    let num = |from: usize, len: usize| -> Option<i64> {
        let part = text.get(from..from + len)?;
        part.bytes().all(|c| c.is_ascii_digit()).then(|| part.parse().ok())?
    };
    if b.len() < 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let (y, mo, d) = (num(0, 4)?, num(5, 2)?, num(8, 2)?);
    let (mut h, mut mi, mut s, mut ms) = (0, 0, 0, 0);
    let mut at = 10;
    if at < b.len() {
        if b[at] != b'T' && b[at] != b' ' {
            return None;
        }
        (h, mi) = (num(at + 1, 2)?, num(at + 4, 2)?);
        if b.get(at + 3) != Some(&b':') {
            return None;
        }
        at += 6;
        if b.get(at) == Some(&b':') {
            s = num(at + 1, 2)?;
            at += 3;
            if b.get(at) == Some(&b'.') {
                let digits = text[at + 1..].bytes().take_while(|c| c.is_ascii_digit()).count();
                if digits == 0 {
                    return None;
                }
                // what is beyond the milliseconds is dropped
                let shown = format!("{:0<3}", &text[at + 1..at + 1 + digits.min(3)]);
                ms = shown.parse().ok()?;
                at += 1 + digits;
            }
        }
    }
    let offset = match b.get(at) {
        None => None,
        Some(b'Z') if at + 1 == b.len() => Some(0),
        Some(sign @ (b'+' | b'-')) => {
            let rest = &text[at + 1..];
            let (oh, om) = match rest.len() {
                5 if rest.as_bytes()[2] == b':' => (num(at + 1, 2)?, num(at + 4, 2)?),
                4 => (num(at + 1, 2)?, num(at + 3, 2)?),
                _ => return None,
            };
            Some((oh * 60 + om) * 60_000 * if *sign == b'+' { 1 } else { -1 })
        }
        _ => return None,
    };
    let at = naive(y, mo, d, h, mi, s, ms)?;
    Some(match offset {
        Some(offset) => Value::Date { millis: instant(at, true)? - offset, utc: true },
        None => Value::Date { millis: instant(at, false)?, utc: false },
    })
}

pub fn to_iso(millis: i64) -> String {
    match parts(millis, true) {
        Some(p) => p.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string(),
        None => "invalid date".into(),
    }
}

pub fn duration(it: &Interp, args: &Args) -> R {
    const UNITS: [(&str, i64); 5] =
        [("days", 86_400_000), ("hours", 3_600_000), ("minutes", 60_000), ("seconds", 1000), ("milliseconds", 1)];
    let mut total = 0;
    for (i, (name, unit)) in UNITS.iter().enumerate() {
        if args.get(i, name).is_some() {
            total += int(it, args, i, name)? * unit;
        }
    }
    Ok(Value::Duration(total))
}

pub fn local(it: &Interp, args: &Args) -> R {
    build(it, args, false)
}

pub fn static_call(it: &Interp, name: &str, args: Args) -> R {
    match name {
        "now" => Ok(Value::Date { millis: Utc::now().timestamp_millis(), utc: false }),
        "utc" => build(it, &args, true),
        "parse" => Ok(parse(&string(it, &args, 0, "text")?).unwrap_or(Value::Null)),
        "fromMillis" => Ok(Value::Date { millis: int(it, &args, 0, "millis")?, utc: true }),
        _ => Err(it.error(format!("DateTime has no method {name}"))),
    }
}

pub fn property(v: &Value, name: &str) -> Option<R> {
    Some(Ok(match v {
        Value::Date { millis, utc } => {
            let p = parts(*millis, *utc)?;
            match name {
                "millis" => Value::Int(*millis),
                "isUtc" => Value::Bool(*utc),
                "year" => Value::Int(p.year() as i64),
                "month" => Value::Int(p.month() as i64),
                "day" => Value::Int(p.day() as i64),
                "hour" => Value::Int(p.hour() as i64),
                "minute" => Value::Int(p.minute() as i64),
                "second" => Value::Int(p.second() as i64),
                "millisecond" => Value::Int((p.nanosecond() / 1_000_000) as i64),
                "weekday" => Value::Int(p.weekday().number_from_monday() as i64),
                _ => return None,
            }
        }
        Value::Duration(ms) => Value::Int(match name {
            "inDays" => ms / 86_400_000,
            "inHours" => ms / 3_600_000,
            "inMinutes" => ms / 60_000,
            "inSeconds" => ms / 1000,
            "inMillis" => *ms,
            _ => return None,
        }),
        _ => return None,
    }))
}

pub fn method(it: &Interp, v: &Value, name: &str, args: &Args) -> Option<R> {
    let Value::Date { millis, utc } = v else { return None };
    let (millis, utc) = (*millis, *utc);
    let other = args.pos.first();
    Some(Ok(match (name, other) {
        ("add", Some(Value::Duration(d))) => Value::Date { millis: millis + d, utc },
        ("subtract", Some(Value::Duration(d))) => Value::Date { millis: millis - d, utc },
        ("difference", Some(Value::Date { millis: o, .. })) => Value::Duration(millis - o),
        ("isBefore", Some(Value::Date { millis: o, .. })) => Value::Bool(millis < *o),
        ("isAfter", Some(Value::Date { millis: o, .. })) => Value::Bool(millis > *o),
        ("toUtc", _) => Value::Date { millis, utc: true },
        ("toLocal", _) => Value::Date { millis, utc: false },
        ("toIso" | "toString", _) => Value::str(to_iso(millis)),
        ("add" | "subtract" | "difference" | "isBefore" | "isAfter", _) => {
            return Some(Err(it.error(format!("{name} does not take that value"))));
        }
        _ => return None,
    }))
}
