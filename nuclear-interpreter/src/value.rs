//! A value of a running program. Every value is `Send + Sync` and cheap to clone: what the language shares
//! (a list, a map, a set, an object) is counted and locked, the rest is copied.

use crate::interp::{Env, Flow, Interp};
use crate::program::Class;
use indexmap::IndexMap;
use nuclear_syntax::ast::{Decl, Lambda};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::JoinHandle;

pub type R<T = Value> = Result<T, Flow>;
pub type Native = dyn Fn(&Interp, Args) -> R + Send + Sync;
pub type ListRef = Arc<RwLock<Vec<Value>>>;
pub type MapRef = Arc<RwLock<IndexMap<HKey, (Value, Value)>>>;
pub type SetRef = Arc<RwLock<IndexMap<HKey, Value>>>;

#[derive(Clone)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Double(f64),
    Str(Arc<str>),
    List(ListRef),
    Map(MapRef),
    Set(SetRef),
    Object(Arc<Object>),
    Enum(Arc<EnumItem>),
    /// A module, an enum or an interface used as a value: `Role.admin`, `User.create()`.
    Class(&'static Class),
    /// An object of the library: `Math`, `Json`, `Files`.
    Builtin(&'static str),
    Func(Arc<Func>),
    /// `Ok(value)` (true) or `Err(error)` (false).
    Result(Arc<(bool, Value)>),
    Future(Arc<Future>),
    Generator(Arc<Generator>),
    Bytes(Arc<Vec<u8>>),
    Regex(Arc<regex::Regex>),
    Match(Arc<MatchData>),
    /// An instant (milliseconds since the epoch) and whether it is read in UTC.
    Date {
        millis: i64,
        utc: bool,
    },
    /// Milliseconds.
    Duration(i64),
    BigInt(Arc<num_bigint::BigInt>),
    BigDouble(Arc<crate::library::exact::Dec>),
}

/// What a `Regex` found: positions count code units, as a text's do.
pub struct MatchData {
    pub text: String,
    pub start: i64,
    pub end: i64,
    pub groups: Vec<Option<String>>,
    pub names: Vec<(String, usize)>,
}

pub struct Object {
    pub class: &'static Class,
    pub fields: RwLock<Vec<(&'static str, Value)>>,
}

impl Object {
    pub fn get(&self, name: &str) -> Option<Value> {
        self.fields.read().unwrap().iter().find(|(n, _)| *n == name).map(|(_, v)| v.clone())
    }

    /// Writes a field that exists; false when the object has none of that name.
    pub fn set(&self, name: &str, value: Value) -> bool {
        match self.fields.write().unwrap().iter_mut().find(|(n, _)| *n == name) {
            Some(slot) => {
                slot.1 = value;
                true
            }
            None => false,
        }
    }
}

pub struct EnumItem {
    pub class: &'static Class,
    pub name: &'static str,
    /// The value of an item of a key-value enum.
    pub value: Option<Arc<str>>,
}

pub enum Func {
    /// A function or a method of the program; `this` is the object of a method.
    User {
        decl: &'static Decl,
        this: Option<Arc<Object>>,
        class: Option<&'static Class>,
    },
    /// A lambda and the scopes it captured, kept alive by count.
    /// `ret`: the type the function type it is used as gives.
    Lambda {
        lambda: &'static Lambda,
        env: Env,
        ret: Option<&'static nuclear_syntax::ast::Type>,
    },
    Native(Box<Native>),
}

/// The arguments of a call, already evaluated.
#[derive(Default, Clone)]
pub struct Args {
    pub pos: Vec<Value>,
    pub named: Vec<(&'static str, Value)>,
}

impl Args {
    pub fn of(pos: Vec<Value>) -> Self {
        Args { pos, named: Vec::new() }
    }

    /// The argument at `i`, or the one named `name`.
    pub fn get(&self, i: usize, name: &str) -> Option<&Value> {
        self.pos.get(i).or_else(|| self.named.iter().find(|(n, _)| *n == name).map(|(_, v)| v))
    }
}

/// A call that runs on its own thread; `~` joins it.
pub struct Future {
    pub state: Mutex<FutureState>,
}

pub enum FutureState {
    Running(JoinHandle<R>),
    Done(Result<Value, Value>),
    Taken,
}

/// A generator runs on its own thread and gives one value each time it is asked.
pub struct Generator {
    pub ask: Mutex<Sender<()>>,
    pub answer: Mutex<Receiver<Option<R>>>,
}

impl Generator {
    /// The next value, `None` at the end.
    pub fn next(&self) -> Option<R> {
        // where there are no threads the values are already there, and nobody takes the question
        let _ = self.ask.lock().unwrap().send(());
        self.answer.lock().unwrap().recv().ok().flatten()
    }
}

/// What a map or a set compares its keys by.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum HKey {
    Null,
    Bool(bool),
    Int(i64),
    Bits(u64),
    Str(Arc<str>),
    /// An object, an enum's item or a function: itself.
    Ptr(usize),
}

impl Value {
    pub fn str(s: impl AsRef<str>) -> Value {
        Value::Str(Arc::from(s.as_ref()))
    }

    pub fn list(items: Vec<Value>) -> Value {
        Value::List(Arc::new(RwLock::new(items)))
    }

    pub fn map(items: IndexMap<HKey, (Value, Value)>) -> Value {
        Value::Map(Arc::new(RwLock::new(items)))
    }

    pub fn set(items: IndexMap<HKey, Value>) -> Value {
        Value::Set(Arc::new(RwLock::new(items)))
    }

    pub fn native(f: impl Fn(&Interp, Args) -> R + Send + Sync + 'static) -> Value {
        Value::Func(Arc::new(Func::Native(Box::new(f))))
    }

    pub fn ok(v: Value) -> Value {
        Value::Result(Arc::new((true, v)))
    }

    pub fn err(v: Value) -> Value {
        Value::Result(Arc::new((false, v)))
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }

    pub fn key(&self) -> HKey {
        match self {
            Value::Null => HKey::Null,
            Value::Bool(b) => HKey::Bool(*b),
            Value::Int(i) => HKey::Int(*i),
            Value::Double(d) if d.fract() == 0.0 && d.abs() < 9e15 => HKey::Int(*d as i64),
            Value::Double(d) => HKey::Bits(d.to_bits()),
            Value::Str(s) => HKey::Str(s.clone()),
            Value::List(l) => HKey::Ptr(Arc::as_ptr(l) as usize),
            Value::Map(m) => HKey::Ptr(Arc::as_ptr(m) as usize),
            Value::Set(s) => HKey::Ptr(Arc::as_ptr(s) as usize),
            Value::Object(o) => HKey::Ptr(Arc::as_ptr(o) as usize),
            Value::Enum(e) => HKey::Ptr(Arc::as_ptr(e) as usize),
            Value::Class(c) => HKey::Ptr(*c as *const Class as usize),
            Value::Builtin(b) => HKey::Str(Arc::from(*b)),
            // a function of the program is the same one each time it is named
            Value::Func(f) => HKey::Ptr(match &**f {
                Func::User { decl, this, .. } => {
                    *decl as *const Decl as usize ^ this.as_ref().map_or(0, |t| Arc::as_ptr(t) as usize)
                }
                // a lambda is the same one while it is the same code over the same variables
                Func::Lambda { lambda, env, .. } => *lambda as *const Lambda as usize ^ env.id(),
                _ => Arc::as_ptr(f) as *const () as usize,
            }),
            Value::Result(r) => HKey::Ptr(Arc::as_ptr(r) as usize),
            Value::Future(f) => HKey::Ptr(Arc::as_ptr(f) as usize),
            Value::Generator(g) => HKey::Ptr(Arc::as_ptr(g) as usize),
            Value::Bytes(b) => HKey::Ptr(Arc::as_ptr(b) as usize),
            Value::Regex(r) => HKey::Ptr(Arc::as_ptr(r) as usize),
            Value::Match(m) => HKey::Ptr(Arc::as_ptr(m) as usize),
            Value::Date { millis, .. } => HKey::Int(*millis),
            Value::Duration(ms) => HKey::Bits(*ms as u64),
            Value::BigInt(_) | Value::BigDouble(_) => HKey::Str(Arc::from(self.display())),
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::Double(d) => Some(*d),
            _ => None,
        }
    }

    pub fn truthy(&self) -> bool {
        !matches!(self, Value::Bool(false) | Value::Null)
    }

    /// How a value is written by `print` and inside a text (library.md §12).
    pub fn display(&self) -> String {
        match self {
            Value::Null => "null".into(),
            Value::Bool(b) => b.to_string(),
            Value::Int(i) => i.to_string(),
            Value::Double(d) => double_text(*d),
            Value::Str(s) => s.to_string(),
            Value::List(l) => {
                let items: Vec<String> = l.read().unwrap().iter().map(Value::display).collect();
                format!("[{}]", items.join(", "))
            }
            Value::Map(m) => {
                let items: Vec<String> =
                    m.read().unwrap().values().map(|(k, v)| format!("{}: {}", k.display(), v.display())).collect();
                format!("{{{}}}", items.join(", "))
            }
            Value::Set(s) => {
                let items: Vec<String> = s.read().unwrap().values().map(Value::display).collect();
                format!("{{{}}}", items.join(", "))
            }
            Value::Object(o) => match o.get("message") {
                Some(m) if o.class.is_a("Error") => m.display(),
                _ => format!("Instance of {}", o.class.name),
            },
            Value::Enum(e) => e.value.as_deref().unwrap_or(e.name).to_string(),
            Value::Class(c) => c.name.to_string(),
            Value::Builtin(b) => b.to_string(),
            Value::Func(_) => "Function".into(),
            Value::Result(r) => format!("{}({})", if r.0 { "Ok" } else { "Err" }, r.1.display()),
            Value::Future(_) => "Future".into(),
            Value::Generator(_) => "Generator".into(),
            Value::Bytes(b) => format!("Bytes({})", b.len()),
            Value::Regex(r) => r.as_str().to_string(),
            Value::Match(m) => m.text.clone(),
            Value::Date { millis, .. } => crate::library::dates::to_iso(*millis),
            Value::Duration(ms) => format!("{ms}ms"),
            Value::BigInt(n) => n.to_string(),
            Value::BigDouble(d) => d.text(),
        }
    }

    /// Equality of the language: by value for numbers, texts, lists, maps and sets; the same one for the rest.
    pub fn equals(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::List(a), Value::List(b)) => {
                if Arc::ptr_eq(a, b) {
                    return true;
                }
                let (a, b) = (a.read().unwrap(), b.read().unwrap());
                a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x.equals(y))
            }
            (Value::Map(a), Value::Map(b)) => {
                if Arc::ptr_eq(a, b) {
                    return true;
                }
                let (a, b) = (a.read().unwrap(), b.read().unwrap());
                a.len() == b.len() && a.iter().all(|(k, (_, v))| b.get(k).is_some_and(|(_, w)| v.equals(w)))
            }
            (Value::Set(a), Value::Set(b)) => {
                if Arc::ptr_eq(a, b) {
                    return true;
                }
                let (a, b) = (a.read().unwrap(), b.read().unwrap());
                a.len() == b.len() && a.keys().all(|k| b.contains_key(k))
            }
            (Value::Result(a), Value::Result(b)) => a.0 == b.0 && a.1.equals(&b.1),
            (Value::Bytes(a), Value::Bytes(b)) => a == b,
            (Value::BigInt(_) | Value::BigDouble(_), _) | (_, Value::BigInt(_) | Value::BigDouble(_)) => {
                crate::library::exact::equals(self, other)
            }
            (a, b) => match (a.as_f64(), b.as_f64()) {
                (Some(x), Some(y)) => x == y,
                _ => a.key() == b.key() && !matches!(a, Value::Double(_)),
            },
        }
    }
}

/// A decimal always shows its decimals: `2.0`, `1000.0`.
pub fn double_text(d: f64) -> String {
    if d.is_nan() {
        "NaN".into()
    } else if d.is_infinite() {
        if d > 0.0 { "Infinity".into() } else { "-Infinity".into() }
    } else if d.fract() == 0.0 && d.abs() < 1e21 {
        format!("{d:.1}")
    } else {
        format!("{d}")
    }
}
