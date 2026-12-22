//! Lists (library.md §2). No lock is held while a callback of the program runs.

use super::{int, ops, opt_int, value};
use crate::interp::{Flow, Interp};
use crate::value::*;
use indexmap::IndexMap;
use std::cmp::Ordering;

pub fn property(it: &Interp, l: &ListRef, name: &str) -> Option<R> {
    let l = l.read().unwrap();
    Some(match name {
        "length" => Ok(Value::Int(l.len() as i64)),
        "isEmpty" => Ok(Value::Bool(l.is_empty())),
        "first" => l.first().cloned().ok_or_else(|| it.error("first of an empty list")),
        "last" => l.last().cloned().ok_or_else(|| it.error("last of an empty list")),
        _ => return None,
    })
}

/// Sorts with a comparison of the program: its first error stops the sort and is returned.
fn sort_with(items: &mut [Value], mut order: impl FnMut(&Value, &Value) -> R<Ordering>) -> R<()> {
    let mut failed = None;
    items.sort_by(|a, b| {
        if failed.is_some() {
            return Ordering::Equal;
        }
        order(a, b).unwrap_or_else(|e| {
            failed = Some(e);
            Ordering::Equal
        })
    });
    failed.map_or(Ok(()), Err)
}

fn natural(a: &Value, b: &Value) -> R<Ordering> {
    Ok(super::compare_any(a, b).unwrap_or(Ordering::Equal))
}

fn sign(v: &Value) -> Ordering {
    v.as_f64().and_then(|d| d.partial_cmp(&0.0)).unwrap_or(Ordering::Equal)
}

pub fn sum(items: &[Value]) -> Value {
    if items.iter().all(|v| matches!(v, Value::Int(_))) {
        Value::Int(items.iter().map(|v| if let Value::Int(i) = v { *i } else { 0 }).sum())
    } else {
        Value::Double(items.iter().filter_map(Value::as_f64).sum())
    }
}

pub fn method(it: &Interp, l: &ListRef, name: &str, args: &Args) -> Option<R> {
    let snapshot = || l.read().unwrap().clone();
    let f = |i: usize| value(it, args, i, "f");
    // a negative position counts from the end
    let at = |len: usize, i: i64| (if i < 0 { len as i64 + i } else { i }).clamp(0, len as i64) as usize;
    let range = |len: usize, a: i64, b: i64| (at(len, a), at(len, b));
    let done: R = (|| {
        Ok(match name {
            "add" => {
                l.write().unwrap().push(value(it, args, 0, "value")?);
                Value::Null
            }
            "addAll" => {
                let more = it.items(&value(it, args, 0, "values")?)?;
                l.write().unwrap().extend(more);
                Value::Null
            }
            "insert" => {
                let (i, v) = (int(it, args, 0, "index")?, value(it, args, 1, "value")?);
                let mut l = l.write().unwrap();
                if i < 0 || i as usize > l.len() {
                    return Err(it.error(format!("index {i} out of range (length {})", l.len())));
                }
                l.insert(i as usize, v);
                Value::Null
            }
            "remove" => {
                let v = value(it, args, 0, "value")?;
                let mut l = l.write().unwrap();
                match l.iter().position(|x| x.equals(&v)) {
                    Some(i) => {
                        l.remove(i);
                        Value::Bool(true)
                    }
                    None => Value::Bool(false),
                }
            }
            "removeAt" => {
                let i = int(it, args, 0, "index")?;
                let mut l = l.write().unwrap();
                if i < 0 || i as usize >= l.len() {
                    return Err(it.error(format!("index {i} out of range (length {})", l.len())));
                }
                l.remove(i as usize)
            }
            "removeLast" => l.write().unwrap().pop().ok_or_else(|| it.error("removeLast of an empty list"))?,
            "clear" => {
                l.write().unwrap().clear();
                Value::Null
            }
            "indexOf" => {
                let v = value(it, args, 0, "value")?;
                Value::Int(l.read().unwrap().iter().position(|x| x.equals(&v)).map_or(-1, |i| i as i64))
            }
            "lastIndexOf" => {
                let v = value(it, args, 0, "value")?;
                Value::Int(l.read().unwrap().iter().rposition(|x| x.equals(&v)).map_or(-1, |i| i as i64))
            }
            "map" => {
                let f = f(0)?;
                Value::list(snapshot().into_iter().map(|x| it.call(&f, vec![x])).collect::<R<_>>()?)
            }
            "forEach" => {
                let f = f(0)?;
                for x in snapshot() {
                    it.call(&f, vec![x])?;
                }
                Value::Null
            }
            "filter" | "find" | "findIndex" | "any" | "all" | "count" => {
                let f = f(0)?;
                let items = snapshot();
                let mut kept = Vec::new();
                for (i, x) in items.into_iter().enumerate() {
                    let hit = it.call(&f, vec![x.clone()])?.truthy();
                    match (name, hit) {
                        ("find", true) => return Ok(x),
                        ("findIndex", true) => return Ok(Value::Int(i as i64)),
                        ("any", true) => return Ok(Value::Bool(true)),
                        ("all", false) => return Ok(Value::Bool(false)),
                        (_, true) => kept.push(x),
                        _ => {}
                    }
                }
                match name {
                    "filter" => Value::list(kept),
                    "find" => Value::Null,
                    "findIndex" => Value::Int(-1),
                    "any" => Value::Bool(false),
                    "all" => Value::Bool(true),
                    _ => Value::Int(kept.len() as i64),
                }
            }
            "reduce" => {
                let (mut acc, f) = (value(it, args, 0, "initial")?, f(1)?);
                for x in snapshot() {
                    acc = it.call(&f, vec![acc, x])?;
                }
                acc
            }
            "sum" => sum(&l.read().unwrap()),
            "min" | "max" => {
                let want = if name == "min" { Ordering::Less } else { Ordering::Greater };
                let mut best: Option<Value> = None;
                for x in snapshot() {
                    if best.as_ref().is_none_or(|b| ops::compare(&x, b) == Some(want)) {
                        best = Some(x);
                    }
                }
                best.unwrap_or(Value::Null)
            }
            "join" => {
                let sep = match args.get(0, "separator") {
                    Some(Value::Str(s)) => s.to_string(),
                    _ => String::new(),
                };
                Value::str(l.read().unwrap().iter().map(Value::display).collect::<Vec<_>>().join(&sep))
            }
            "slice" | "take" | "skip" => {
                let items = l.read().unwrap();
                let n = int(it, args, 0, "start")?;
                let (a, b) = match name {
                    "slice" => range(items.len(), n, opt_int(args, 1, "end").unwrap_or(i64::MAX)),
                    "take" => range(items.len(), 0, n),
                    _ => range(items.len(), n, i64::MAX),
                };
                Value::list(items.get(a..b.max(a)).unwrap_or(&[]).to_vec())
            }
            "reversed" => Value::list(snapshot().into_iter().rev().collect()),
            "reverse" => {
                l.write().unwrap().reverse();
                Value::Null
            }
            "sorted" | "sort" | "sortedBy" | "sortBy" => {
                let mut items = snapshot();
                match (name, args.pos.first()) {
                    ("sortedBy" | "sortBy", Some(key)) => {
                        let mut keyed = items
                            .into_iter()
                            .map(|x| Ok(Value::list(vec![it.call(key, vec![x.clone()])?, x])))
                            .collect::<R<Vec<Value>>>()?;
                        let part = |v: &Value, i: usize| match v {
                            Value::List(p) => p.read().unwrap()[i].clone(),
                            _ => Value::Null,
                        };
                        sort_with(&mut keyed, |a, b| natural(&part(a, 0), &part(b, 0)))?;
                        items = keyed.iter().map(|p| part(p, 1)).collect();
                    }
                    (_, Some(compare)) => {
                        sort_with(&mut items, |a, b| Ok(sign(&it.call(compare, vec![a.clone(), b.clone()])?)))?
                    }
                    _ => sort_with(&mut items, natural)?,
                }
                if name.starts_with("sorted") {
                    Value::list(items)
                } else {
                    *l.write().unwrap() = items;
                    Value::Null
                }
            }
            "unique" => {
                let mut seen = IndexMap::new();
                for x in snapshot() {
                    seen.entry(x.key()).or_insert(x);
                }
                Value::list(seen.into_values().collect())
            }
            "flatten" => {
                let mut out = Vec::new();
                for x in snapshot() {
                    match &x {
                        Value::List(inner) => out.extend(inner.read().unwrap().iter().cloned()),
                        _ => out.push(x),
                    }
                }
                Value::list(out)
            }
            "copy" => Value::list(snapshot()),
            "groupBy" => {
                let key = f(0)?;
                let mut groups: IndexMap<HKey, (Value, Value)> = IndexMap::new();
                for x in snapshot() {
                    let k = it.call(&key, vec![x.clone()])?;
                    let group = groups.entry(k.key()).or_insert_with(|| (k, Value::list(Vec::new())));
                    if let Value::List(g) = &group.1 {
                        g.write().unwrap().push(x);
                    }
                }
                Value::map(groups)
            }
            _ => return Err(Flow::Break),
        })
    })();
    match done {
        // not a member of a list
        Err(Flow::Break) => None,
        r => Some(r),
    }
}
