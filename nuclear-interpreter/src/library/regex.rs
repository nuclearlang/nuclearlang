//! `Regex` and `Match` (library.md §8).

use super::string;
use crate::interp::Interp;
use crate::value::*;
use std::sync::Arc;

pub fn new(it: &Interp, args: Args) -> R {
    let pattern = string(it, &args, 0, "pattern")?;
    let flag = |i: usize, name: &str| args.get(i, name).is_some_and(Value::truthy);
    regex::RegexBuilder::new(&pattern)
        .case_insensitive(flag(1, "ignoreCase"))
        .multi_line(flag(2, "multiline"))
        .build()
        .map(|r| Value::Regex(Arc::new(r)))
        .map_err(|e| it.error(format!("the pattern is not valid: {e}")))
}

fn found(re: &regex::Regex, text: &str, caps: &regex::Captures) -> Value {
    let all = caps.get(0).unwrap();
    Value::Match(Arc::new(MatchData {
        text: all.as_str().to_string(),
        start: super::text::length(&text[..all.start()]),
        end: super::text::length(&text[..all.end()]),
        groups: caps.iter().map(|g| g.map(|g| g.as_str().to_string())).collect(),
        names: re.capture_names().enumerate().filter_map(|(i, n)| Some((n?.to_string(), i))).collect(),
    }))
}

pub fn method(it: &Interp, re: &regex::Regex, name: &str, args: &Args) -> Option<R> {
    let text = match string(it, args, 0, "text") {
        Ok(t) => t,
        Err(e) => return Some(Err(e)),
    };
    Some(Ok(match name {
        "test" => Value::Bool(re.is_match(&text)),
        "find" => re.captures(&text).map(|c| found(re, &text, &c)).unwrap_or(Value::Null),
        "findAll" => Value::list(re.captures_iter(&text).map(|c| found(re, &text, &c)).collect()),
        _ => return None,
    }))
}

pub fn match_property(m: &MatchData, name: &str) -> Option<R> {
    Some(Ok(match name {
        "text" => Value::str(&m.text),
        "start" => Value::Int(m.start),
        "end" => Value::Int(m.end),
        _ => return None,
    }))
}

pub fn group(m: &MatchData, i: usize) -> Value {
    m.groups.get(i).cloned().flatten().map(Value::str).unwrap_or(Value::Null)
}

/// `split`, `replace` and `replaceAll` of a text with a `Regex`. A replacement text is taken as written.
pub fn text_with(it: &Interp, s: &str, name: &str, re: &regex::Regex, args: &Args) -> R {
    if name == "split" {
        return Ok(Value::list(re.split(s).map(Value::str).collect()));
    }
    let limit = if name == "replace" { 1 } else { usize::MAX };
    let mut out = String::new();
    let mut last = 0;
    for caps in re.captures_iter(s).take(limit) {
        let all = caps.get(0).unwrap();
        out.push_str(&s[last..all.start()]);
        match args.pos.get(1) {
            Some(Value::Str(to)) => out.push_str(to),
            Some(f) => out.push_str(&it.call(f, vec![found(re, s, &caps)])?.display()),
            None => {}
        }
        last = all.end();
    }
    out.push_str(&s[last..]);
    Ok(Value::str(out))
}
