//! The models: the rules of their fields, a body read as its model, a parameter read from its text, and the
//! reasons a client gets when one is refused (the same words on every target).

use super::{class_of, decorator, decorator_arg, map_of};
use crate::interp::{Flow, Interp};
use crate::library::compare_any;
use crate::program::ClassKind;
use crate::value::*;
use nuclear_syntax::ast::*;
use std::cmp::Ordering;
use std::sync::{Arc, OnceLock, RwLock};

/// Why a field of a body or a parameter is refused.
pub struct Reason {
    pub field: String,
    pub rule: &'static str,
    pub message: String,
}

/// One reason per field: the first of these rules it breaks.
const RULES: [&str; 11] =
    ["required", "type", "minLength", "maxLength", "min", "max", "pattern", "email", "url", "json", "invalid"];

pub fn reason(field: &str, rule: &'static str, value: &str) -> Reason {
    let name = if field.is_empty() { "the body" } else { field };
    let message = match rule {
        "required" => format!("{name} is required"),
        "type" => format!("{name} must be {value}"),
        "minLength" => format!("{name} must have at least {value} characters"),
        "maxLength" => format!("{name} must have at most {value} characters"),
        "min" => format!("{name} must be at least {value}"),
        "max" => format!("{name} must be at most {value}"),
        "pattern" => format!("{name} does not match its pattern"),
        "email" => format!("{name} must be an e-mail address"),
        "url" => format!("{name} must be a URL"),
        "json" => "the body is not valid JSON".to_string(),
        _ => format!("{name} is not valid"),
    };
    Reason { field: field.to_string(), rule, message }
}

/// The reasons as a client reads them: one per field, in the order of the fields' names.
pub fn listed(mut reasons: Vec<Reason>) -> Value {
    let rank = |r: &Reason| RULES.iter().position(|x| *x == r.rule).unwrap_or(RULES.len());
    reasons.sort_by(|a, b| a.field.cmp(&b.field).then(rank(a).cmp(&rank(b))));
    reasons.dedup_by(|later, first| later.field == first.field);
    Value::list(
        reasons
            .into_iter()
            .map(|r| {
                map_of(vec![
                    ("field", Value::str(r.field)),
                    ("rule", Value::str(r.rule)),
                    ("message", Value::str(r.message)),
                ])
            })
            .collect(),
    )
}

/// The error `Invalid` with its reasons.
pub fn invalid(it: &Interp, reasons: Vec<Reason>) -> R {
    let error = super::error_of(it, "Invalid", "invalid")?;
    if let Value::Object(o) = &error {
        super::put(o, "errors", listed(reasons));
    }
    Ok(error)
}

fn join(path: &str, name: &str) -> String {
    if path.is_empty() { name.to_string() } else { format!("{path}.{name}") }
}

/// A bound as a message writes it: a whole number has no decimals.
fn number(v: &Value) -> String {
    match v {
        Value::Double(d) if d.fract() == 0.0 => format!("{d:.0}"),
        other => other.display(),
    }
}

fn email() -> &'static regex::Regex {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"^[^@\s]+@[^@\s]+\.[^@\s]+$").unwrap())
}

fn url() -> &'static regex::Regex {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"(?i)^https?://[^\s/$.?#].[^\s]*$").unwrap())
}

/// Checks a value against the rule decorators of its field; the first rule it breaks is its reason.
fn rules(it: &Interp, decorators: &'static [Decorator], field: &str, v: &Value, out: &mut Vec<Reason>) {
    if v.is_null() {
        return;
    }
    let bound = |name: &str| decorator(decorators, name).and_then(|d| decorator_arg(it, d, 0, "value"));
    let length = match v {
        Value::Str(s) => Some(s.chars().count() as i64),
        _ => None,
    };
    let text = match v {
        Value::Str(s) => Some(&**s),
        _ => None,
    };
    if decorator(decorators, "required").is_some() && text == Some("") {
        return out.push(reason(field, "required", ""));
    }
    if let (Some(n), Some(Value::Int(min))) = (length, bound("minLength"))
        && n < min
    {
        return out.push(reason(field, "minLength", &min.to_string()));
    }
    if let (Some(n), Some(Value::Int(max))) = (length, bound("maxLength"))
        && n > max
    {
        return out.push(reason(field, "maxLength", &max.to_string()));
    }
    if let Some(min) = bound("min")
        && compare_any(v, &min) == Some(Ordering::Less)
    {
        return out.push(reason(field, "min", &number(&min)));
    }
    if let Some(max) = bound("max")
        && compare_any(v, &max) == Some(Ordering::Greater)
    {
        return out.push(reason(field, "max", &number(&max)));
    }
    if let (Some(text), Some(pattern)) = (text, bound("pattern")) {
        let matches = match &pattern {
            Value::Regex(re) => re.is_match(text),
            other => regex::Regex::new(&other.display()).is_ok_and(|re| re.is_match(text)),
        };
        if !matches {
            return out.push(reason(field, "pattern", ""));
        }
    }
    if let Some(text) = text {
        if decorator(decorators, "email").is_some() && !email().is_match(text) {
            return out.push(reason(field, "email", ""));
        }
        if decorator(decorators, "url").is_some() && !url().is_match(text) {
            out.push(reason(field, "url", ""));
        }
    }
}

/// Checks the fields of a model that is already built.
pub fn check(it: &Interp, object: &Arc<Object>, path: &str, out: &mut Vec<Reason>) {
    for f in &object.class.fields {
        if !f.decorators.is_empty() {
            let value = object.get(&f.name.name).unwrap_or(Value::Null);
            rules(it, &f.decorators, &join(path, &f.name.name), &value, out);
        }
    }
}

/// What a client is told a type is.
fn words(ty: &Type) -> &'static str {
    match &ty.kind {
        TypeKind::Named { name, .. } => match name.as_str() {
            "string" => "a text",
            "int" => "a whole number",
            "double" => "a number",
            "boolean" => "true or false",
            "DateTime" => "a date and time",
            "bigint" => "a whole number in a text",
            "bigdouble" => "a decimal number in a text",
            _ => "an object",
        },
        TypeKind::List(_) => "a list",
        TypeKind::Nullable(inner) => words(inner),
        TypeKind::Map(..) => "an object",
        _ => "a text",
    }
}

fn date(text: &str) -> Option<Value> {
    let parsed = chrono::DateTime::parse_from_rfc3339(text).ok()?;
    Some(Value::Date { millis: parsed.timestamp_millis(), utc: true })
}

/// Reads JSON as a value of `ty`: nothing is converted, another JSON type is refused with the rule `type`.
pub fn from_json(
    it: &Interp,
    ty: &'static Type,
    optional: bool,
    v: &Value,
    path: &str,
    out: &mut Vec<Reason>,
) -> Value {
    let refuse = |out: &mut Vec<Reason>| {
        out.push(reason(path, "type", words(ty)));
        Value::Null
    };
    if let TypeKind::Nullable(inner) = &ty.kind {
        return from_json(it, inner, true, v, path, out);
    }
    if v.is_null() {
        if !optional {
            out.push(reason(path, "required", ""));
        }
        return Value::Null;
    }
    match &ty.kind {
        TypeKind::List(inner) => match v {
            Value::List(items) => {
                let items = items.read().unwrap().clone();
                let read = items.iter().enumerate();
                Value::list(
                    read.map(|(i, x)| from_json(it, inner, false, x, &join(path, &i.to_string()), out)).collect(),
                )
            }
            _ => refuse(out),
        },
        TypeKind::Named { name, .. } => match (name.as_str(), v) {
            ("any", _) => v.clone(),
            // a database cannot keep the character U+0000
            ("string", Value::Str(s)) if s.contains('\0') => {
                out.push(reason(path, "invalid", ""));
                Value::Null
            }
            ("string", Value::Str(_)) | ("int", Value::Int(_)) | ("boolean", Value::Bool(_)) => v.clone(),
            // JSON has one kind of number: 30.0 is a whole number
            ("int", Value::Double(d)) if d.fract() == 0.0 && d.abs() < 9.2e18 => Value::Int(*d as i64),
            ("double", Value::Int(i)) => Value::Double(*i as f64),
            ("double", Value::Double(d)) if d.is_finite() => v.clone(),
            ("DateTime", Value::Str(s)) => date(s).unwrap_or_else(|| refuse(out)),
            ("bigint" | "bigdouble", Value::Str(s)) => {
                crate::library::exact::literal(s, false, name).unwrap_or_else(|| refuse(out))
            }
            ("string" | "int" | "double" | "boolean" | "DateTime" | "bigint" | "bigdouble", _) => refuse(out),
            _ => match (it.program.classes.get(name.as_str()), v) {
                (Some(class), Value::Str(s)) if class.kind == ClassKind::Enum => {
                    let items = class.items.get().map(|i| i.as_slice()).unwrap_or(&[]);
                    let found = items.iter().find(|i| match i {
                        Value::Enum(e) => e.value.as_deref().unwrap_or(e.name) == &**s,
                        _ => false,
                    });
                    found.cloned().unwrap_or_else(|| refuse(out))
                }
                (Some(class), Value::Map(map)) if class.kind == ClassKind::Module => {
                    let map = map.read().unwrap();
                    let object = Arc::new(Object { class, fields: RwLock::new(Vec::new()) });
                    let mut field = |name: &'static str,
                                     ty: &'static Option<Type>,
                                     optional: bool,
                                     default: &'static Option<Expr>,
                                     decorators: &'static [Decorator]| {
                        let key = decorator(decorators, "key")
                            .and_then(|d| decorator_arg(it, d, 0, "name"))
                            .map_or(name.to_string(), |k| k.display());
                        let given = map.get(&HKey::Str(Arc::from(key.as_str()))).map(|(_, v)| v.clone());
                        let at = join(path, &key);
                        let value = match (given, default) {
                            (None | Some(Value::Null), Some(d)) => it.eval_const(d).unwrap_or(Value::Null),
                            (given, _) => {
                                let given = given.unwrap_or(Value::Null);
                                let before = out.len();
                                let read = match ty {
                                    Some(ty) => from_json(it, ty, optional, &given, &at, out),
                                    None => given,
                                };
                                if out.len() == before {
                                    rules(it, decorators, &at, &read, out);
                                }
                                read
                            }
                        };
                        super::put(&object, name, value);
                    };
                    for p in class.params {
                        field(p.name.name.as_str(), &p.ty, p.optional, &p.default, &p.decorators);
                    }
                    for f in &class.fields {
                        field(f.name.name.as_str(), &f.ty, f.optional, &f.default, &f.decorators);
                    }
                    Value::Object(object)
                }
                (Some(_), _) => refuse(out),
                (None, _) => v.clone(),
            },
        },
        TypeKind::Map(..) if !matches!(v, Value::Map(_)) => refuse(out),
        _ => v.clone(),
    }
}

/// Reads data that must be a `ty` (an event for its consumer): what is refused is thrown.
pub fn read(it: &Interp, ty: &'static Type, v: &Value) -> R {
    let mut reasons = Vec::new();
    let value = from_json(it, ty, false, v, "", &mut reasons);
    match reasons.is_empty() {
        true => Ok(value),
        false => Err(Flow::Throw(invalid(it, reasons)?)),
    }
}

/// A parameter of the path or of the query: a text, converted to its type without the blanks around it.
pub fn from_text(it: &Interp, ty: &'static Type, text: &str, field: &str, out: &mut Vec<Reason>) -> Value {
    static INT: OnceLock<regex::Regex> = OnceLock::new();
    static DOUBLE: OnceLock<regex::Regex> = OnceLock::new();
    let text = text.trim();
    let name = match &ty.kind {
        TypeKind::Nullable(inner) => return from_text(it, inner, text, field, out),
        TypeKind::Named { name, .. } => name.as_str(),
        _ => "string",
    };
    let read = match name {
        "int" => INT
            .get_or_init(|| regex::Regex::new(r"^[+-]?[0-9]+$").unwrap())
            .is_match(text)
            .then(|| text.parse::<i64>().ok().map(Value::Int))
            .flatten(),
        "double" => DOUBLE
            .get_or_init(|| regex::Regex::new(r"^[+-]?([0-9]+\.?[0-9]*|\.[0-9]+)([eE][+-]?[0-9]+)?$").unwrap())
            .is_match(text)
            .then(|| text.parse::<f64>().ok().filter(|d| d.is_finite()).map(Value::Double))
            .flatten(),
        "boolean" => match text {
            "true" => Some(Value::Bool(true)),
            "false" => Some(Value::Bool(false)),
            _ => None,
        },
        "DateTime" => date(text),
        "bigint" | "bigdouble" => crate::library::exact::literal(text, false, name),
        _ => match class_of(it, ty) {
            Some(class) if class.kind == ClassKind::Enum => {
                let mut refused = Vec::new();
                let read = from_json(it, ty, false, &Value::str(text), field, &mut refused);
                refused.is_empty().then_some(read)
            }
            _ => Some(Value::str(text)),
        },
    };
    read.unwrap_or_else(|| {
        out.push(reason(field, "type", words(ty)));
        Value::Null
    })
}
