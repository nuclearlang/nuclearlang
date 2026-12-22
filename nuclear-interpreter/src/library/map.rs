//! Maps and sets (library.md §3 and §4).

use super::value;
use crate::interp::Interp;
use crate::value::*;
use indexmap::IndexMap;

pub fn property(m: &MapRef, name: &str) -> Option<R> {
    let m = m.read().unwrap();
    Some(Ok(match name {
        "length" => Value::Int(m.len() as i64),
        "isEmpty" => Value::Bool(m.is_empty()),
        "keys" => Value::list(m.values().map(|(k, _)| k.clone()).collect()),
        "values" => Value::list(m.values().map(|(_, v)| v.clone()).collect()),
        _ => return None,
    }))
}

pub fn method(it: &Interp, m: &MapRef, name: &str, args: &Args) -> Option<R> {
    Some(match name {
        "remove" => value(it, args, 0, "key")
            .map(|k| m.write().unwrap().shift_remove(&k.key()).map(|(_, v)| v).unwrap_or(Value::Null)),
        _ => return None,
    })
}

pub fn set_of(it: &Interp, args: Args) -> R {
    let items = it.items(args.pos.first().unwrap_or(&Value::Null))?;
    Ok(Value::set(items.into_iter().map(|v| (v.key(), v)).collect()))
}

pub fn set_property(s: &SetRef, name: &str) -> Option<R> {
    let s = s.read().unwrap();
    Some(Ok(match name {
        "length" => Value::Int(s.len() as i64),
        "isEmpty" => Value::Bool(s.is_empty()),
        _ => return None,
    }))
}

pub fn set_method(it: &Interp, s: &SetRef, name: &str, args: &Args) -> Option<R> {
    let other = || -> R<IndexMap<HKey, Value>> {
        match args.pos.first() {
            Some(Value::Set(o)) => Ok(o.read().unwrap().clone()),
            _ => Err(it.error(format!("{name} takes a set"))),
        }
    };
    let own = || s.read().unwrap().clone();
    Some((|| {
        Ok(match name {
            "add" => {
                let v = value(it, args, 0, "value")?;
                Value::Bool(s.write().unwrap().insert(v.key(), v).is_none())
            }
            "remove" => Value::Bool(s.write().unwrap().shift_remove(&value(it, args, 0, "value")?.key()).is_some()),
            "toList" => Value::list(own().into_values().collect()),
            "union" => Value::set(own().into_iter().chain(other()?).collect()),
            "intersection" => {
                let o = other()?;
                Value::set(own().into_iter().filter(|(k, _)| o.contains_key(k)).collect())
            }
            "difference" => {
                let o = other()?;
                Value::set(own().into_iter().filter(|(k, _)| !o.contains_key(k)).collect())
            }
            _ => return Err(Flow::Break),
        })
    })())
    .and_then(|r| match r {
        // not a member of a set
        Err(Flow::Break) => None,
        r => Some(r),
    })
}

use crate::interp::Flow;
