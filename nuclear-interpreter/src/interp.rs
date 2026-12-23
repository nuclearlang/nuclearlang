//! The evaluator: it borrows the program and walks it. A `throw` is an `Err`, never a panic.

use crate::library;
use crate::program::{Class, ClassKind, Program, Uses, is_double, uses_of_body, uses_of_lambda};
use crate::synapsis;
use crate::value::*;
use indexmap::IndexMap;
use nuclear_syntax::ast::*;
use nuclear_syntax::token::NumberKind;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, RwLock};

/// How deep calls may nest: beyond it the program gets an error it can catch, never a crash.
pub const MAX_DEPTH: usize = 5000;
/// The stack of every thread that runs the program: room for `MAX_DEPTH` calls. Reserved, not used, memory.
pub const STACK: usize = 1 << 30;

thread_local! {
    static DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// One more call on this thread while it lives.
struct Deeper;

impl Deeper {
    fn enter(it: &Interp) -> R<Deeper> {
        let depth = DEPTH.with(|d| {
            d.set(d.get() + 1);
            d.get()
        });
        let guard = Deeper;
        if depth > MAX_DEPTH { Err(it.error("too many nested calls")) } else { Ok(guard) }
    }
}

impl Drop for Deeper {
    fn drop(&mut self) {
        DEPTH.with(|d| d.set(d.get() - 1));
    }
}

/// What leaves a block before its end.
pub enum Flow {
    Return(Value),
    Break,
    Continue,
    Throw(Value),
    /// A `?.` met null: the rest of its chain is skipped and the chain is null.
    Short,
}

struct Var {
    name: &'static str,
    value: Value,
    /// Declared `double`: an `int` assigned later becomes one.
    double: bool,
}

/// Set when the user asks to stop what runs (Ctrl-C at the console): the next loop or call ends with an error.
pub static INTERRUPTED: AtomicBool = AtomicBool::new(false);

/// The variables of one block. A lambda keeps the scopes it captured alive by count.
pub struct Scope {
    vars: RwLock<Vec<Var>>,
    parent: Option<Arc<Scope>>,
}

impl Scope {
    fn new(parent: Option<Arc<Scope>>) -> Arc<Scope> {
        Arc::new(Scope { vars: RwLock::new(Vec::new()), parent })
    }

    fn get(&self, name: &str) -> Option<Value> {
        let mut scope = self;
        loop {
            if let Some(v) = scope.vars.read().unwrap().iter().rev().find(|v| v.name == name) {
                return Some(v.value.clone());
            }
            scope = scope.parent.as_deref()?;
        }
    }

    /// Writes a variable that exists in this scope or in one that contains it.
    fn set(&self, name: &str, value: Value) -> Result<(), Value> {
        let mut scope = self;
        loop {
            if let Some(v) = scope.vars.write().unwrap().iter_mut().rev().find(|v| v.name == name) {
                v.value = if v.double { int_to_double(value) } else { value };
                return Ok(());
            }
            match scope.parent.as_deref() {
                Some(p) => scope = p,
                None => return Err(value),
            }
        }
    }

    pub fn declare(&self, name: &'static str, value: Value, double: bool) {
        self.vars.write().unwrap().push(Var { name, value, double });
    }
}

/// Where a generator's `yield` hands its value over.
pub struct Yielder {
    ask: Mutex<Receiver<()>>,
    answer: Mutex<Sender<Option<R>>>,
    /// No threads (WebAssembly): the generator runs to its end and its values wait to be taken.
    eager: bool,
}

/// What a piece of code sees: its variables, its object, its function's rules.
#[derive(Clone)]
pub struct Env {
    scope: Arc<Scope>,
    this: Option<Arc<Object>>,
    class: Option<&'static Class>,
    /// The function returns `Result`: a call that gives one unwraps itself.
    propagates: bool,
    yielder: Option<Arc<Yielder>>,
    cascade: Option<Value>,
    /// Code of the embedded library: the program's top-level variables are not its own.
    library: bool,
}

impl Env {
    /// What tells the scope of one piece of code from another's.
    pub fn id(&self) -> usize {
        Arc::as_ptr(&self.scope) as usize
    }

    fn child(&self) -> Env {
        Env { scope: Scope::new(Some(self.scope.clone())), ..self.clone() }
    }
}

#[derive(Clone)]
pub struct Interp {
    pub program: &'static Program,
    globals: Arc<Scope>,
    uses: Arc<RwLock<HashMap<usize, Uses>>>,
    /// The static fields, by class and name.
    statics: Arc<RwLock<HashMap<(&'static str, &'static str), Value>>>,
    /// What the framework keeps of a running app: its instances, its database.
    pub app: Arc<synapsis::App>,
}

fn int_to_double(v: Value) -> Value {
    match v {
        Value::Int(i) => Value::Double(i as f64),
        v => v,
    }
}

fn coerce(v: Value, ty: &'static Type) -> Value {
    match (&v, &ty.kind) {
        (_, TypeKind::Named { name, .. }) if name == "bigint" || name == "bigdouble" => library::exact::coerce(v, name),
        (Value::List(l), TypeKind::List(inner)) if is_exact_type(inner) => {
            for item in l.write().unwrap().iter_mut() {
                *item = coerce(std::mem::replace(item, Value::Null), inner);
            }
            v
        }
        (Value::Map(m), TypeKind::Map(_, inner)) if is_exact_type(inner) => {
            for (_, item) in m.write().unwrap().values_mut() {
                *item = coerce(std::mem::replace(item, Value::Null), inner);
            }
            v
        }
        (Value::Int(_), _) if is_double(ty) => int_to_double(v),
        (Value::List(l), TypeKind::List(inner)) if is_double(inner) => {
            for item in l.write().unwrap().iter_mut() {
                *item = int_to_double(std::mem::replace(item, Value::Null));
            }
            v
        }
        // a lambda gives what the function type it is used as says
        (Value::Func(f), TypeKind::Func { ret, .. }) => match &**f {
            Func::Lambda { lambda, env, ret: None } => {
                Value::Func(Arc::new(Func::Lambda { lambda, env: env.clone(), ret: Some(ret) }))
            }
            _ => v,
        },
        (_, TypeKind::Nullable(inner)) => coerce(v, inner),
        _ => v,
    }
}

fn is_exact_type(ty: &Type) -> bool {
    match &ty.kind {
        TypeKind::Named { name, .. } => name == "bigint" || name == "bigdouble",
        TypeKind::Nullable(inner) | TypeKind::List(inner) | TypeKind::Map(_, inner) => is_exact_type(inner),
        _ => false,
    }
}

/// A literal written where an exact number goes is the exact value of its text (nuclear-base.md §5.1).
fn exact_literal(e: &Expr, ty: &Type) -> Option<Value> {
    let TypeKind::Named { name, .. } = &ty.kind else {
        return match (&ty.kind, &e.kind) {
            (TypeKind::Nullable(inner), _) => exact_literal(e, inner),
            (TypeKind::List(inner), ExprKind::List(items)) => {
                items.iter().map(|i| exact_literal(i, inner)).collect::<Option<Vec<_>>>().map(Value::list)
            }
            _ => None,
        };
    };
    match &e.kind {
        ExprKind::Number(n) => library::exact::literal(&n.text, false, name),
        ExprKind::Unary { op: UnaryOp::Neg, expr } => match &expr.kind {
            ExprKind::Number(n) => library::exact::literal(&n.text, true, name),
            _ => None,
        },
        _ => None,
    }
}

fn is_static(words: &[Ident]) -> bool {
    words.iter().any(|w| w.name == "static")
}

fn is_getter(decl: &Decl) -> bool {
    decl.words.iter().any(|w| w.name == "get")
}

fn is_result(ty: &Option<Type>) -> bool {
    matches!(ty.as_ref().map(|t| &t.kind), Some(TypeKind::Named { name, .. }) if name == "Result")
}

fn is_void(ty: &Option<Type>) -> bool {
    matches!(ty.as_ref().map(|t| &t.kind), Some(TypeKind::Named { name, .. }) if name == "void")
}

impl Interp {
    pub fn new(program: &'static Program) -> Interp {
        let it = Interp {
            program,
            globals: Scope::new(None),
            uses: Arc::default(),
            statics: Arc::default(),
            app: Arc::default(),
        };
        it.prepare(None);
        it
    }

    /// The same run over a program that grew (the console declares more at each entry): its variables stay, and
    /// the classes named in `declared` start again.
    pub fn grown(&self, program: &'static Program, declared: &[&str]) -> Interp {
        let it = Interp { program, ..self.clone() };
        // an enum that was not declared again keeps its items: a value of it kept in a variable is still the same
        for class in program.classes.values() {
            if let Some(before) = self.program.classes.get(class.name)
                && std::ptr::eq(before.decl, class.decl)
                && let Some(items) = before.items.get()
            {
                let _ = class.items.set(items.clone());
            }
        }
        it.prepare(Some(declared));
        it
    }

    /// The items of the enums and the static fields: of every class, or of the ones `declared` names and the ones
    /// that have none yet.
    fn prepare(&self, declared: Option<&[&str]>) {
        let (it, program) = (self, self.program);
        for class in program.classes.values().filter(|c| c.kind == ClassKind::Enum && c.items.get().is_none()) {
            let Body::Members(members) = &class.decl.body else { continue };
            let items = members
                .iter()
                .filter_map(|m| match m {
                    Member::EnumItem(item) => Some(item),
                    _ => None,
                })
                .map(|item| {
                    let value = item.args.first().and_then(|a| match it.eval(a, &it.top_env()) {
                        Ok(v) => Some(Arc::from(v.display())),
                        Err(_) => None,
                    });
                    Value::Enum(Arc::new(crate::value::EnumItem { class, name: item.name.name.as_str(), value }))
                })
                .collect();
            let _ = class.items.set(items);
        }
        for class in program.classes.values() {
            for f in class.fields.iter().filter(|f| is_static(&f.words)) {
                let key = (class.name, f.name.name.as_str());
                if declared.is_some_and(|d| !d.contains(&class.name)) && it.statics.read().unwrap().contains_key(&key) {
                    continue;
                }
                let value = match &f.default {
                    Some(d) => it.eval(d, &it.top_env()).unwrap_or(Value::Null),
                    None => Value::Null,
                };
                let value = match &f.ty {
                    Some(ty) => coerce(value, ty),
                    None => value,
                };
                it.statics.write().unwrap().insert(key, value);
            }
        }
    }

    /// Runs lines given after the program was loaded (an entry of the console) and gives the value of the last
    /// one when it is an expression.
    pub fn lines(&self, lines: &[&'static Stmt]) -> Result<Option<Value>, Value> {
        let env = self.top_env();
        let mut last = None;
        for line in lines {
            match self.stmt(line, &env, false) {
                Ok(value) => last = matches!(line, Stmt::Expr(_)).then_some(value),
                Err(Flow::Throw(error)) => return Err(error),
                Err(_) => return Ok(None),
            }
        }
        Ok(last)
    }

    /// Ends what runs with an error when the user asked to stop it.
    fn stopped(&self) -> R<()> {
        if INTERRUPTED.load(Ordering::Relaxed) && INTERRUPTED.swap(false, Ordering::Relaxed) {
            return Err(self.error("interrupted"));
        }
        Ok(())
    }

    fn top_env(&self) -> Env {
        Env {
            scope: self.globals.clone(),
            this: None,
            class: None,
            propagates: false,
            yielder: None,
            cascade: None,
            library: false,
        }
    }

    /// Evaluates an expression that reads no variable of a function: a decorator's argument, a field's default.
    pub fn eval_const(&self, e: &'static Expr) -> R {
        self.eval(e, &self.top_env())
    }

    /// Runs the top level's lines alone: what a project declares before its app starts.
    pub fn top(&self) -> Result<(), Value> {
        let env = self.top_env();
        match self.program.top.iter().try_for_each(|s| self.stmt(s, &env, false).map(|_| ())) {
            Err(Flow::Throw(e)) => Err(e),
            _ => Ok(()),
        }
    }

    /// Runs the top level's lines, then `main` when the program has one.
    pub fn run(&self) -> Result<(), Value> {
        let env = self.top_env();
        let done = (|| {
            for s in &self.program.top {
                self.stmt(s, &env, false)?;
            }
            match self.program.functions.get("main") {
                Some(main) => self.call_decl(main, None, None, Args::default(), true),
                None => Ok(Value::Null),
            }
        })();
        match done {
            Err(Flow::Throw(e)) => Err(e),
            _ => {
                // a program that serves ends when its servers stop
                #[cfg(not(target_family = "wasm"))]
                library::http::wait_all();
                Ok(())
            }
        }
    }

    /// An error of the interpreter itself, as the program's `Error(message)`.
    pub fn error(&self, message: impl AsRef<str>) -> Flow {
        let class = &self.program.classes["Error"];
        let fields = RwLock::new(vec![("message", Value::str(message)), ("status", Value::Int(500))]);
        Flow::Throw(Value::Object(Arc::new(Object { class, fields })))
    }

    fn uses(&self, key: usize, compute: impl FnOnce() -> Uses) -> Uses {
        if let Some(u) = self.uses.read().unwrap().get(&key) {
            return *u;
        }
        let u = compute();
        self.uses.write().unwrap().insert(key, u);
        u
    }

    // ---------- calls ----------

    /// Calls a value to its end: what the library does with a callback.
    pub fn call(&self, f: &Value, args: Vec<Value>) -> R {
        self.call_value(f, Args::of(args), true)
    }

    pub fn call_value(&self, f: &Value, args: Args, awaited: bool) -> R {
        match f {
            Value::Func(func) => match &**func {
                Func::User { decl, this, class } => self.call_decl(decl, this.clone(), *class, args, awaited),
                Func::Lambda { lambda, env, ret } => {
                    let ret = *ret;
                    let uses = self.uses(*lambda as *const Lambda as usize, || uses_of_lambda(lambda));
                    if uses.awaits && !awaited {
                        let (it, lambda, env) = (self.clone(), *lambda, env.clone());
                        return Ok(spawn(move || it.run_lambda(lambda, &env, args, ret)));
                    }
                    self.run_lambda(lambda, env, args, ret)
                }
                Func::Native(native) => native(self, args),
            },
            Value::Class(class) => self.construct(class, args),
            other => Err(self.error(format!("{} is not a function", other.display()))),
        }
    }

    fn run_lambda(&self, lambda: &'static Lambda, env: &Env, args: Args, ret: Option<&'static Type>) -> R {
        let _deeper = Deeper::enter(self)?;
        let mut inner = env.child();
        inner.propagates = is_result(&lambda.ret);
        self.bind(&lambda.params, args, &inner)?;
        let value = match &lambda.body {
            LambdaBody::Expr(e) => self.eval_kept(e, &inner),
            LambdaBody::Block(b) => self.stmts(b, &inner, true),
        };
        let value = match value {
            Err(Flow::Return(v)) => v,
            other => other?,
        };
        Ok(match ret.or(lambda.ret.as_ref()) {
            Some(ty) => coerce(value, ty),
            None => value,
        })
    }

    pub fn call_decl(
        &self,
        decl: &'static Decl,
        this: Option<Arc<Object>>,
        class: Option<&'static Class>,
        args: Args,
        awaited: bool,
    ) -> R {
        self.stopped()?;
        // a facade's method is another kind's: `create() = CreateTask.exec`
        if let Some((target, method)) = synapsis::alias(self, class, decl) {
            let object = synapsis::inject(self, target)?;
            return self.call_decl(method, Some(object), Some(target), args, awaited);
        }
        let uses = self.uses(decl as *const Decl as usize, || uses_of_body(&decl.body));
        if uses.yields {
            let it = self.clone();
            return Ok(generator(move |y| it.run_decl(decl, this, class, args, Some(y))));
        }
        if (decl.is_async || uses.awaits) && !awaited {
            let it = self.clone();
            return Ok(spawn(move || it.run_decl(decl, this, class, args, None)));
        }
        self.run_decl(decl, this, class, args, None)
    }

    fn run_decl(
        &self,
        decl: &'static Decl,
        this: Option<Arc<Object>>,
        class: Option<&'static Class>,
        args: Args,
        yielder: Option<Arc<Yielder>>,
    ) -> R {
        if decl.decorators.iter().any(|d| d.name == "transactional") {
            return synapsis::transaction(self, || {
                self.run_plain(decl, this.clone(), class, args.clone(), yielder.clone())
            });
        }
        self.run_plain(decl, this, class, args, yielder)
    }

    fn run_plain(
        &self,
        decl: &'static Decl,
        this: Option<Arc<Object>>,
        class: Option<&'static Class>,
        args: Args,
        yielder: Option<Arc<Yielder>>,
    ) -> R {
        let _deeper = Deeper::enter(self)?;
        let generates = yielder.is_some();
        let library = self.program.library.contains(&(class.map_or(decl, |c| c.decl) as *const Decl as usize));
        let env = Env {
            scope: Scope::new(None),
            this,
            class,
            propagates: is_result(&decl.ret),
            yielder,
            cascade: None,
            library,
        };
        if let Some(params) = &decl.params {
            self.bind(&params.list, args, &env)?;
        }
        // a repository's method with a verb and no body is another API
        if let (Some(this), Some(verb)) = (&env.this, synapsis::remote::verb(decl))
            && this.class.word == "repository"
        {
            let params = decl.params.as_ref().map(|p| p.list.as_slice()).unwrap_or(&[]);
            let given =
                params.iter().map(|p| (p.name.name.as_str(), env.scope.get(&p.name.name).unwrap_or(Value::Null)));
            return synapsis::remote::call(self, this.class, decl, verb, given.collect());
        }
        // the lines of a repository's method build one query, made for this call
        if let Some(this) = &env.this
            && this.class.word == "repository"
        {
            env.scope.declare("$query", synapsis::query(self, this)?, false);
        }
        let value = match &decl.body {
            Body::Expr(e) => self.eval_kept(e, &env),
            Body::Block(b) => self.stmts(b, &env, true),
            _ => Ok(Value::Null),
        };
        let value = match value {
            Err(Flow::Return(v)) => v,
            Err(flow) => return Err(flow),
            Ok(v) => v,
        };
        if generates || is_void(&decl.ret) {
            return Ok(Value::Null);
        }
        Ok(match &decl.ret {
            Some(ty) => coerce(value, ty),
            None => value,
        })
    }

    /// Gives each parameter its argument, by position or by name, or its default.
    fn bind(&self, params: &'static [Param], mut args: Args, env: &Env) -> R<()> {
        let mut pos = std::mem::take(&mut args.pos).into_iter();
        for p in params {
            let name = p.name.name.as_str();
            let value = match pos.next() {
                Some(v) => v,
                None => match args.named.iter().position(|(n, _)| *n == name) {
                    Some(i) => args.named.swap_remove(i).1,
                    None => match &p.default {
                        Some(d) => self.eval(d, env)?,
                        None => Value::Null,
                    },
                },
            };
            let value = match &p.ty {
                Some(ty) => coerce(value, ty),
                None => value,
            };
            env.scope.declare(name, value, p.ty.as_ref().is_some_and(is_double));
        }
        Ok(())
    }

    pub fn construct(&self, class: &'static Class, args: Args) -> R {
        if class.kind != ClassKind::Module {
            return Err(self.error(format!("{} cannot be constructed", class.name)));
        }
        let object = Arc::new(Object { class, fields: RwLock::new(Vec::new()) });
        self.init(&object, class, args)?;
        synapsis::built(self, &object)?;
        Ok(Value::Object(object))
    }

    fn init(&self, object: &Arc<Object>, class: &'static Class, args: Args) -> R<()> {
        let env = Env {
            scope: Scope::new(None),
            this: Some(object.clone()),
            class: Some(class),
            propagates: false,
            yielder: None,
            cascade: None,
            library: self.program.library.contains(&(class.decl as *const Decl as usize)),
        };
        // a missing argument of a base's constructor does not erase the field a subclass gave
        let params: Vec<&'static Param> = class.params.iter().collect();
        let mut pos = args.pos.into_iter();
        let mut named = args.named;
        for p in params {
            let name = p.name.name.as_str();
            let value = match pos.next() {
                Some(v) => Some(v),
                None => match named.iter().position(|(n, _)| *n == name) {
                    Some(i) => Some(named.swap_remove(i).1),
                    // a base's default never replaces what a subclass gave
                    None if object.get(name).is_some() => None,
                    None => match &p.default {
                        Some(d) => Some(self.eval(d, &env)?),
                        None => Some(Value::Null),
                    },
                },
            };
            if let Some(value) = value {
                let value = match &p.ty {
                    Some(ty) => coerce(value, ty),
                    None => value,
                };
                if !object.set(name, value.clone()) {
                    object.fields.write().unwrap().push((name, value));
                }
            }
        }
        // a field given by its name: `NewTask(title = "x")`
        let mut given = Vec::new();
        for f in &class.fields {
            if let Some(i) = named.iter().position(|(n, _)| *n == f.name.name) {
                given.push(named.swap_remove(i));
            }
        }
        let mut body: &'static [Stmt] = class.ctor_body.map(|b| b.stmts.as_slice()).unwrap_or(&[]);
        let mut super_args = None;
        if let Some(Stmt::Expr(Expr { kind: ExprKind::Call { callee, args, .. }, .. })) = body.first()
            && matches!(callee.kind, ExprKind::Super)
        {
            super_args = Some(self.args(args, &env)?);
            body = &body[1..];
        }
        for (i, base) in class.bases.iter().enumerate() {
            if let Some(base) = self.program.classes.get(base) {
                // the names left are fields of a base
                let rest = Args { pos: Vec::new(), named: named.clone() };
                let args = if i == 0 { super_args.take().unwrap_or(rest) } else { rest };
                self.init(object, base, args)?;
            }
        }
        for f in &class.fields {
            if is_static(&f.words) {
                continue;
            }
            let name = f.name.name.as_str();
            let value = match (given.iter().position(|(n, _)| *n == name), &f.default) {
                (Some(i), _) => given.swap_remove(i).1,
                (None, Some(d)) => self.eval(d, &env)?,
                (None, None) if object.get(name).is_some() => continue,
                (None, None) => Value::Null,
            };
            let value = match &f.ty {
                Some(ty) => coerce(value, ty),
                None => value,
            };
            if !object.set(name, value.clone()) {
                object.fields.write().unwrap().push((name, value));
            }
        }
        for s in body {
            match self.stmt(s, &env, false) {
                Err(Flow::Return(_)) => break,
                other => other?,
            };
        }
        Ok(())
    }

    fn args(&self, args: &'static [Arg], env: &Env) -> R<Args> {
        let mut out = Args { pos: Vec::with_capacity(args.len()), named: Vec::new() };
        for a in args {
            let v = self.eval(&a.value, env)?;
            if a.spread {
                out.pos.extend(self.items(&v)?);
            } else if let Some(name) = &a.name {
                out.named.push((name.name.as_str(), v));
            } else {
                out.pos.push(v);
            }
        }
        Ok(out)
    }

    /// A method as a value, or what a getter gives.
    fn bound_or_get(&self, object: &Arc<Object>, name: &str) -> Option<R> {
        let (decl, class) = self.program.method(object.class, name)?;
        if is_getter(decl) {
            return Some(self.call_decl(decl, Some(object.clone()), Some(class), Args::default(), true));
        }
        Some(Ok(Value::Func(Arc::new(Func::User { decl, this: Some(object.clone()), class: Some(class) }))))
    }

    /// `~value`: the result of a call that runs on its own thread.
    pub fn wait(&self, v: Value) -> R {
        let Value::Future(f) = &v else { return Ok(v) };
        let mut state = f.state.lock().unwrap();
        if let FutureState::Running(_) = &*state {
            let FutureState::Running(handle) = std::mem::replace(&mut *state, FutureState::Taken) else {
                unreachable!()
            };
            *state = match handle.join() {
                Ok(Ok(v)) => FutureState::Done(Ok(v)),
                Ok(Err(Flow::Throw(e))) => FutureState::Done(Err(e)),
                Ok(Err(_)) => FutureState::Done(Ok(Value::Null)),
                Err(_) => FutureState::Done(Err(match self.error("the task stopped") {
                    Flow::Throw(e) => e,
                    _ => Value::Null,
                })),
            };
        }
        match &*state {
            FutureState::Done(Ok(v)) => Ok(v.clone()),
            FutureState::Done(Err(e)) => Err(Flow::Throw(e.clone())),
            _ => Ok(Value::Null),
        }
    }

    /// The values of something a `for` or a spread walks.
    pub fn items(&self, v: &Value) -> R<Vec<Value>> {
        Ok(match v {
            Value::List(l) => l.read().unwrap().clone(),
            Value::Set(s) => s.read().unwrap().values().cloned().collect(),
            Value::Map(m) => m.read().unwrap().values().map(|(k, _)| k.clone()).collect(),
            Value::Str(s) => s.chars().map(|c| Value::str(c.to_string())).collect(),
            Value::Generator(g) => {
                let mut out = Vec::new();
                while let Some(v) = g.next() {
                    out.push(v?);
                }
                out
            }
            other => return Err(self.error(format!("{} cannot be walked", other.display()))),
        })
    }

    // ---------- statements ----------

    /// Runs a block in its own scope; its value is its last line's.
    fn block(&self, b: &'static Block, env: &Env, tail: bool) -> R {
        self.stmts(b, &env.child(), tail)
    }

    fn stmts(&self, b: &'static Block, env: &Env, tail: bool) -> R {
        let mut last = Value::Null;
        let n = b.stmts.len();
        for (i, s) in b.stmts.iter().enumerate() {
            last = self.stmt(s, env, tail && i + 1 == n)?;
        }
        Ok(last)
    }

    fn stmt(&self, s: &'static Stmt, env: &Env, tail: bool) -> R {
        match s {
            Stmt::Expr(e) => match &e.kind {
                ExprKind::If(i) => self.if_(i, env, tail),
                ExprKind::Match(m) => self.match_(m, env, tail),
                _ if tail => self.eval_kept(e, env),
                _ => self.eval(e, env),
            },
            Stmt::Assign(a) => self.assign(a, env),
            Stmt::If(i) => self.if_(i, env, tail),
            Stmt::Match(m) => self.match_(m, env, tail),
            Stmt::For(f) => self.for_(f, env).map(|_| Value::Null),
            Stmt::While { cond, body, .. } => {
                while self.eval(cond, env)?.truthy() {
                    self.stopped()?;
                    match self.block(body, env, false) {
                        Err(Flow::Break) => break,
                        Err(Flow::Continue) => continue,
                        other => other?,
                    };
                }
                Ok(Value::Null)
            }
            Stmt::Try(t) => {
                let mut result = self.block(&t.body, env, tail);
                if let Err(Flow::Throw(error)) = result {
                    result = match &t.catch {
                        Some((name, body)) => {
                            let inner = env.child();
                            if let Some(name) = name {
                                inner.scope.declare(name.name.as_str(), error, false);
                            }
                            self.stmts(body, &inner, tail)
                        }
                        None => Err(Flow::Throw(error)),
                    };
                }
                if let Some(finally) = &t.finally {
                    self.block(finally, env, false)?;
                }
                result
            }
            Stmt::Return { value, .. } => Err(Flow::Return(match value {
                Some(e) => self.eval_kept(e, env)?,
                None => Value::Null,
            })),
            Stmt::Throw { value, .. } => Err(Flow::Throw(self.eval(value, env)?)),
            Stmt::Break(_) => Err(Flow::Break),
            Stmt::Continue(_) => Err(Flow::Continue),
            Stmt::Yield { value, all, .. } => {
                let v = self.eval(value, env)?;
                let Some(y) = &env.yielder else { return Err(self.error("yield outside a generator")) };
                let values = if *all { self.items(&v)? } else { vec![v] };
                for v in values {
                    // the consumer left: the generator ends here
                    let sent = y.answer.lock().unwrap().send(Some(Ok(v))).is_ok();
                    if !sent || (!y.eager && y.ask.lock().unwrap().recv().is_err()) {
                        return Err(Flow::Return(Value::Null));
                    }
                }
                Ok(Value::Null)
            }
        }
    }

    fn if_(&self, i: &'static If, env: &Env, tail: bool) -> R {
        for (cond, body) in &i.branches {
            if self.eval(cond, env)?.truthy() {
                return self.block(body, env, tail);
            }
        }
        match &i.otherwise {
            Some(body) => self.block(body, env, tail),
            None => Ok(Value::Null),
        }
    }

    fn match_(&self, m: &'static Match, env: &Env, tail: bool) -> R {
        let subject = self.eval_kept(&m.subject, env)?;
        for arm in &m.arms {
            let inner = env.child();
            let mut hit = false;
            for p in &arm.patterns {
                hit = match p {
                    Pattern::Wildcard(_) => true,
                    Pattern::Is(ty) => self.is(&subject, ty),
                    Pattern::Value(e) => match (&e.kind, &subject) {
                        (ExprKind::Call { callee, args, .. }, Value::Result(r)) if matches!(&callee.kind, ExprKind::Name(n) if n == "Ok" || n == "Err") =>
                        {
                            let ok = matches!(&callee.kind, ExprKind::Name(n) if n == "Ok");
                            if ok == r.0
                                && let Some(Arg { value: Expr { kind: ExprKind::Name(n), .. }, .. }) = args.first()
                                && n != "_"
                            {
                                inner.scope.declare(n.as_str(), r.1.clone(), false);
                            }
                            ok == r.0
                        }
                        _ => self.eval(e, env)?.equals(&subject),
                    },
                };
                if hit {
                    break;
                }
            }
            if hit {
                return match &arm.body {
                    ArmBody::Expr(e) if tail => self.eval_kept(e, &inner),
                    ArmBody::Expr(e) => self.eval(e, &inner),
                    ArmBody::Block(b) => self.stmts(b, &inner, tail),
                };
            }
        }
        Ok(Value::Null)
    }

    fn for_(&self, f: &'static For, env: &Env) -> R<()> {
        let name = |i: usize| f.vars[i].name.as_str();
        let step = |values: &[Value]| -> R<bool> {
            self.stopped()?;
            let inner = env.child();
            for (i, v) in values.iter().enumerate() {
                inner.scope.declare(name(i), v.clone(), false);
            }
            match self.stmts(&f.body, &inner, false) {
                Err(Flow::Break) => Ok(false),
                Err(Flow::Continue) => Ok(true),
                other => other.map(|_| true),
            }
        };
        // a range is walked without building its list
        if let ExprKind::Binary { op: BinaryOp::Range, left, right } = &f.iter.kind
            && let (Value::Int(from), Value::Int(to)) = (self.eval(left, env)?, self.eval(right, env)?)
        {
            for i in from..to {
                if !step(&[Value::Int(i)])? {
                    break;
                }
            }
            return Ok(());
        }
        match self.eval(&f.iter, env)? {
            Value::Generator(g) => {
                while let Some(v) = g.next() {
                    if !step(&[v?])? {
                        break;
                    }
                }
            }
            Value::Map(m) if f.vars.len() == 2 => {
                let pairs: Vec<(Value, Value)> = m.read().unwrap().values().cloned().collect();
                for (k, v) in pairs {
                    if !step(&[k, v])? {
                        break;
                    }
                }
            }
            other => {
                for v in self.items(&other)? {
                    if !step(&[v])? {
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    fn assign(&self, a: &'static Assign, env: &Env) -> R {
        let value = match a.op {
            AssignOp::Set if is_result(&a.ty) => self.eval_kept(&a.value, env)?,
            AssignOp::Set if a.ty.as_ref().is_some_and(is_exact_type) => {
                match exact_literal(&a.value, a.ty.as_ref().unwrap()) {
                    Some(v) => v,
                    None => self.eval(&a.value, env)?,
                }
            }
            AssignOp::Set => self.eval(&a.value, env)?,
            AssignOp::Coalesce => {
                let current = self.eval(&a.target, env)?;
                if !current.is_null() {
                    return Ok(current);
                }
                self.eval(&a.value, env)?
            }
            op => {
                let current = self.eval(&a.target, env)?;
                let rhs = self.eval(&a.value, env)?;
                let op = match op {
                    AssignOp::Add => BinaryOp::Add,
                    AssignOp::Sub => BinaryOp::Sub,
                    AssignOp::Mul => BinaryOp::Mul,
                    AssignOp::Div => BinaryOp::Div,
                    AssignOp::Rem => BinaryOp::Rem,
                    AssignOp::BitAnd => BinaryOp::BitAnd,
                    AssignOp::BitOr => BinaryOp::BitOr,
                    AssignOp::BitXor => BinaryOp::BitXor,
                    AssignOp::Shl => BinaryOp::Shl,
                    AssignOp::Shr => BinaryOp::Shr,
                    _ => BinaryOp::UShr,
                };
                library::ops::binary(self, op, &current, &rhs)?
            }
        };
        self.store(&a.target, value.clone(), a.ty.as_ref(), env)?;
        Ok(value)
    }

    fn store(&self, target: &'static Expr, value: Value, ty: Option<&'static Type>, env: &Env) -> R<()> {
        match &target.kind {
            ExprKind::Name(name) if name == "_" => {}
            ExprKind::Name(name) => self.store_name(name.as_str(), value, ty, env),
            ExprKind::SelfField(name) => {
                let Some(this) = &env.this else { return Err(self.error(format!("${name} outside a module"))) };
                self.set_field(this, name.as_str(), value);
            }
            ExprKind::Member { object, name, .. } => match self.eval(object, env)? {
                Value::Object(o) => self.set_field(&o, name.name.as_str(), value),
                Value::Class(c) => {
                    self.statics.write().unwrap().insert((c.name, name.name.as_str()), value);
                }
                Value::Map(m) => {
                    let key = Value::str(&name.name);
                    m.write().unwrap().insert(key.key(), (key, value));
                }
                other => return Err(self.error(format!("cannot write {} of {}", name.name, other.display()))),
            },
            ExprKind::Index { object, index } => {
                let object = self.eval(object, env)?;
                let index = self.eval(index, env)?;
                match (&object, &index) {
                    (Value::List(l), Value::Int(i)) => {
                        let mut l = l.write().unwrap();
                        let len = l.len();
                        match l.get_mut(*i as usize) {
                            Some(slot) if *i >= 0 => *slot = value,
                            _ => return Err(self.error(format!("index {i} out of range (length {len})"))),
                        }
                    }
                    (Value::Map(m), key) => {
                        m.write().unwrap().insert(key.key(), (key.clone(), value));
                    }
                    _ => return Err(self.error(format!("cannot write an element of {}", object.display()))),
                }
            }
            ExprKind::List(patterns) => {
                let items = self.items(&value)?;
                for (i, p) in patterns.iter().enumerate() {
                    if let ExprKind::Spread(rest) = &p.kind {
                        self.store(rest, Value::list(items.get(i..).unwrap_or(&[]).to_vec()), None, env)?;
                        break;
                    }
                    self.store(p, items.get(i).cloned().unwrap_or(Value::Null), None, env)?;
                }
            }
            ExprKind::Object(entries) => {
                for entry in entries {
                    let get = |key: &str| self.member(&value, key, true);
                    match entry {
                        ObjEntry::Shorthand(id) => self.store_name(id.name.as_str(), get(&id.name)?, None, env),
                        ObjEntry::Pair { key, value: pattern } => {
                            let key = match key {
                                ObjKey::Ident(i) => i.name.as_str(),
                                ObjKey::Str(s) => s.as_str(),
                            };
                            self.store(pattern, get(key)?, None, env)?;
                        }
                        ObjEntry::Spread(_) => {}
                    }
                }
            }
            _ => return Err(self.error("this cannot be assigned")),
        }
        Ok(())
    }

    /// `x = value` declares `x` unless a block that contains this one, the object or the file has it.
    fn store_name(&self, name: &'static str, value: Value, ty: Option<&'static Type>, env: &Env) {
        if let Some(ty) = ty {
            return env.scope.declare(name, coerce(value, ty), is_double(ty));
        }
        let Err(value) = env.scope.set(name, value) else { return };
        if let Some(this) = &env.this
            && this.get(name).is_some()
        {
            return self.set_field(this, name, value);
        }
        if let Some(class) = env.class
            && let Some(slot) = self.statics.write().unwrap().get_mut(&(class.name, name))
        {
            *slot = value;
            return;
        }
        let value = if env.library {
            value
        } else {
            match self.globals.set(name, value) {
                Ok(()) => return,
                Err(value) => value,
            }
        };
        env.scope.declare(name, value, false);
    }

    fn set_field(&self, object: &Arc<Object>, name: &'static str, value: Value) {
        let value = if object.class.doubles.contains(&name) { int_to_double(value) } else { value };
        if !object.set(name, value.clone()) {
            object.fields.write().unwrap().push((name, value));
        }
    }

    // ---------- expressions ----------

    /// Evaluates where a `Result` is kept: a returned value, the subject of a `match`, a variable typed `Result`.
    fn eval_kept(&self, e: &'static Expr, env: &Env) -> R {
        match &e.kind {
            ExprKind::Call { .. } => self.call_expr(e, env, true, false),
            ExprKind::Unary { op: UnaryOp::Await, expr } if matches!(expr.kind, ExprKind::Call { .. }) => {
                self.call_expr(expr, env, true, true)
            }
            _ => self.eval(e, env),
        }
    }

    /// Evaluates an expression. A chain cut by a `?.` on null is null as a whole.
    pub fn eval(&self, e: &'static Expr, env: &Env) -> R {
        match self.link(e, env) {
            Err(Flow::Short) => Ok(Value::Null),
            other => other,
        }
    }

    /// The object of a member, a call or an index: when it is a link of the same chain, a cut passes through.
    fn object(&self, e: &'static Expr, env: &Env) -> R {
        match &e.kind {
            ExprKind::Member { .. } | ExprKind::Index { .. } | ExprKind::NonNull(_) => self.link(e, env),
            ExprKind::Call { .. } => self.call_link(e, env, false, false),
            _ => self.eval(e, env),
        }
    }

    fn link(&self, e: &'static Expr, env: &Env) -> R {
        Ok(match &e.kind {
            ExprKind::Name(name) => self.name(name, env)?,
            ExprKind::SelfField(name) => match env.this.as_ref().and_then(|t| t.get(name)) {
                Some(v) => v,
                None => return Err(self.error(format!("${name} is not a field here"))),
            },
            ExprKind::This => match &env.this {
                Some(t) => Value::Object(t.clone()),
                None => Value::Null,
            },
            ExprKind::Number(n) => {
                let text = n.text.replace('_', "");
                match n.kind {
                    NumberKind::Float => Value::Double(text.parse().unwrap_or(f64::NAN)),
                    NumberKind::Hex => Value::Int(i64::from_str_radix(&text[2..], 16).unwrap_or(0)),
                    NumberKind::Bin => Value::Int(i64::from_str_radix(&text[2..], 2).unwrap_or(0)),
                    // a whole number beyond what an int holds is written only where an exact number goes
                    NumberKind::Int => match text.parse() {
                        Ok(i) => Value::Int(i),
                        Err(_) => library::exact::literal(&text, false, "bigint").unwrap_or(Value::Null),
                    },
                }
            }
            ExprKind::Str(pieces) => {
                if let [StrPiece::Text(t)] = pieces.as_slice() {
                    return Ok(Value::str(t));
                }
                let mut out = String::new();
                for p in pieces {
                    match p {
                        StrPiece::Text(t) => out.push_str(t),
                        StrPiece::Interp(e) => out.push_str(&self.eval(e, env)?.display()),
                    }
                }
                Value::str(out)
            }
            ExprKind::Bool(b) => Value::Bool(*b),
            ExprKind::Null => Value::Null,
            ExprKind::List(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    match &item.kind {
                        ExprKind::Spread(inner) => out.extend(self.items(&self.eval(inner, env)?)?),
                        ExprKind::ListIf { cond, value } => {
                            if self.eval(cond, env)?.truthy() {
                                out.push(self.eval(value, env)?);
                            }
                        }
                        _ => out.push(self.eval(item, env)?),
                    }
                }
                Value::list(out)
            }
            ExprKind::Object(entries) => {
                let mut out = IndexMap::new();
                for entry in entries {
                    match entry {
                        ObjEntry::Pair { key, value } => {
                            let key = Value::str(match key {
                                ObjKey::Ident(i) => i.name.as_str(),
                                ObjKey::Str(s) => s.as_str(),
                            });
                            out.insert(key.key(), (key, self.eval(value, env)?));
                        }
                        ObjEntry::Shorthand(id) => {
                            let key = Value::str(&id.name);
                            out.insert(key.key(), (key, self.name(&id.name, env)?));
                        }
                        ObjEntry::Spread(inner) => {
                            if let Value::Map(m) = self.eval(inner, env)? {
                                out.extend(m.read().unwrap().iter().map(|(k, v)| (k.clone(), v.clone())));
                            }
                        }
                    }
                }
                Value::map(out)
            }
            ExprKind::Unary { op: UnaryOp::Await, expr } => {
                if matches!(expr.kind, ExprKind::Call { .. }) {
                    return self.call_expr(expr, env, false, true);
                }
                let v = self.eval(expr, env)?;
                self.wait(v)?
            }
            ExprKind::Unary { op, expr } => library::ops::unary(self, *op, &self.eval(expr, env)?)?,
            ExprKind::Binary { op, left, right } => {
                let l = self.eval(left, env)?;
                match op {
                    BinaryOp::And => Value::Bool(l.truthy() && self.eval(right, env)?.truthy()),
                    BinaryOp::Or => Value::Bool(l.truthy() || self.eval(right, env)?.truthy()),
                    BinaryOp::Coalesce if l.is_null() => self.eval(right, env)?,
                    BinaryOp::Coalesce => l,
                    op => library::ops::binary(self, *op, &l, &self.eval(right, env)?)?,
                }
            }
            ExprKind::Ternary { cond, then, otherwise } => {
                if self.eval(cond, env)?.truthy() {
                    self.eval(then, env)?
                } else {
                    self.eval(otherwise, env)?
                }
            }
            ExprKind::Is { expr, ty } => Value::Bool(self.is(&self.eval(expr, env)?, ty)),
            ExprKind::Member { object, name, optional } => {
                if matches!(object.kind, ExprKind::Super)
                    && let Some(this) = &env.this
                {
                    return self.member(&Value::Object(this.clone()), &name.name, false);
                }
                let object = self.object(object, env)?;
                if object.is_null() && *optional {
                    return Err(Flow::Short);
                }
                self.member(&object, &name.name, false)?
            }
            ExprKind::Index { object, index } => {
                let object = self.object(object, env)?;
                let index = self.eval(index, env)?;
                library::index(self, &object, &index)?
            }
            ExprKind::Call { .. } => self.call_link(e, env, false, false)?,
            ExprKind::Spread(inner) => self.eval(inner, env)?,
            ExprKind::NonNull(inner) => match self.object(inner, env)? {
                Value::Null => return Err(self.error("a value that must not be null is null")),
                v => v,
            },
            ExprKind::Cast { expr, ty } => coerce(self.eval(expr, env)?, ty),
            ExprKind::ListIf { cond, value } => {
                if self.eval(cond, env)?.truthy() {
                    self.eval(value, env)?
                } else {
                    Value::Null
                }
            }
            ExprKind::Cascade { target, sections } => {
                let target = self.eval(target, env)?;
                let inner = Env { cascade: Some(target.clone()), ..env.clone() };
                for s in sections {
                    match &s.assign {
                        Some((_, value)) => {
                            let value = self.eval(value, &inner)?;
                            self.store(&s.access, value, None, &inner)?;
                        }
                        None => {
                            self.eval(&s.access, &inner)?;
                        }
                    }
                }
                target
            }
            ExprKind::CascadeSelf => env.cascade.clone().unwrap_or(Value::Null),
            ExprKind::Lambda(lambda) => Value::Func(Arc::new(Func::Lambda { lambda, env: env.clone(), ret: None })),
            ExprKind::If(i) => self.if_(i, env, false)?,
            ExprKind::Match(m) => self.match_(m, env, false)?,
            ExprKind::Super => Value::Null,
        })
    }

    fn name(&self, name: &str, env: &Env) -> R {
        if let Some(v) = env.scope.get(name) {
            return Ok(v);
        }
        if let Some(this) = &env.this {
            if let Some(v) = this.get(name) {
                return Ok(v);
            }
            if let Some(m) = self.bound_or_get(this, name) {
                return m;
            }
        }
        if let Some(class) = env.class
            && let Some(v) = self.statics.read().unwrap().get(&(class.name, name))
        {
            return Ok(v.clone());
        }
        if !env.library
            && let Some(v) = self.globals.get(name)
        {
            return Ok(v);
        }
        if let Some(decl) = self.program.function(name, env.library) {
            return Ok(Value::Func(Arc::new(Func::User { decl, this: None, class: None })));
        }
        if let Some(class) = self.program.classes.get(name) {
            return Ok(Value::Class(class));
        }
        if let Some(ns) = library::namespace(name) {
            return Ok(Value::Builtin(ns));
        }
        if let Some(g) = library::global_name(name) {
            return Ok(Value::native(move |it, args| library::global(it, g, args)));
        }
        Err(self.error(format!("{name} is not defined")))
    }

    /// A member read without a call: a field, a property of the library, a method as a value.
    pub fn member(&self, object: &Value, name: &str, lenient: bool) -> R {
        match object {
            Value::Object(o) => {
                if let Some(v) = o.get(name) {
                    return Ok(v);
                }
                if let Some(m) = self.bound_or_get(o, name) {
                    return m;
                }
                // a relation that was not loaded, a field never given
                if o.class.fields.iter().any(|f| f.name.name == name) {
                    return Ok(Value::Null);
                }
                if lenient {
                    return Ok(Value::Null);
                }
            }
            Value::Class(class) => {
                if let Some(items) = class.items.get()
                    && let Some(item) = items.iter().find(|i| matches!(i, Value::Enum(e) if e.name == name))
                {
                    return Ok(item.clone());
                }
                if name == "values"
                    && let Some(items) = class.items.get()
                {
                    return Ok(Value::list(items.clone()));
                }
                if let Some(v) = self.statics.read().unwrap().get(&(class.name, name)) {
                    return Ok(v.clone());
                }
                if let Some((decl, class)) = self.program.method(class, name) {
                    return Ok(Value::Func(Arc::new(Func::User { decl, this: None, class: Some(class) })));
                }
            }
            Value::Enum(e) => match name {
                "name" => return Ok(Value::str(e.name)),
                "value" => return Ok(Value::str(e.value.as_deref().unwrap_or(e.name))),
                _ => {}
            },
            Value::Result(r) => match name {
                "isOk" => return Ok(Value::Bool(r.0)),
                "isErr" => return Ok(Value::Bool(!r.0)),
                "value" => return Ok(if r.0 { r.1.clone() } else { Value::Null }),
                "error" => return Ok(if r.0 { Value::Null } else { r.1.clone() }),
                _ => {}
            },
            Value::Builtin(ns) => return library::static_get(self, ns, name),
            _ => {}
        }
        if let Some(v) = library::property(self, object, name) {
            return v;
        }
        if let Value::Map(m) = object {
            return Ok(m
                .read()
                .unwrap()
                .get(&HKey::Str(Arc::from(name)))
                .map(|(_, v)| v.clone())
                .unwrap_or(Value::Null));
        }
        Err(self.error(format!("{} has no member {name}", object.display())))
    }

    /// A call. `kept`: a `Result` it gives stays one. `awaited`: it runs to its end here (`~`).
    fn call_expr(&self, e: &'static Expr, env: &Env, kept: bool, awaited: bool) -> R {
        match self.call_link(e, env, kept, awaited) {
            Err(Flow::Short) => Ok(Value::Null),
            other => other,
        }
    }

    fn call_link(&self, e: &'static Expr, env: &Env, kept: bool, awaited: bool) -> R {
        let ExprKind::Call { callee, args, type_args } = &e.kind else { return self.eval(e, env) };
        // whether the call gives a Result of the program: the one that unwraps itself
        let mut propagating = false;
        let returns_result = |d: &'static Decl, c: &'static Class| {
            is_result(&synapsis::alias(self, Some(c), d).map_or(d, |(_, method)| method).ret)
        };
        let value = match &callee.kind {
            ExprKind::Name(name) => {
                let name = name.as_str();
                let args = self.args(args, env)?;
                if let Some(f) = env.scope.get(name) {
                    self.call_value(&f, args, awaited)?
                } else if let Some(this) = &env.this
                    && let Some((decl, class)) = self.program.method(this.class, name)
                {
                    propagating = returns_result(decl, class);
                    self.call_decl(decl, Some(this.clone()), Some(class), args, awaited)?
                } else if let Some(f) = env.this.as_ref().and_then(|t| t.get(name)) {
                    self.call_value(&f, args, awaited)?
                } else if let Some(class) = env.class
                    && let Some((decl, class)) = self.program.method(class, name)
                {
                    propagating = returns_result(decl, class);
                    self.call_decl(decl, None, Some(class), args, awaited)?
                } else if synapsis::is_query_word(name)
                    && let Some(Value::Object(query)) = env.scope.get("$query")
                {
                    propagating = true;
                    synapsis::method(self, &query, name, args)?
                } else if let Some(f) = self.globals.get(name).filter(|_| !env.library) {
                    self.call_value(&f, args, awaited)?
                } else if let Some(decl) = self.program.function(name, env.library) {
                    propagating = is_result(&decl.ret);
                    self.call_decl(decl, None, None, args, awaited)?
                } else if let Some(class) = self.program.classes.get(name) {
                    self.construct(class, args)?
                } else if synapsis::is_global(name) {
                    synapsis::global(self, name, type_args, args)?
                } else if let Some(g) = library::global_name(name) {
                    let v = library::global(self, g, args)?;
                    if awaited { self.wait(v)? } else { v }
                } else {
                    return Err(self.error(format!("{name} is not defined")));
                }
            }
            ExprKind::Member { object, name, optional } => {
                let name = name.name.as_str();
                if matches!(object.kind, ExprKind::Super) {
                    let args = self.args(args, env)?;
                    let found = env.class.and_then(|c| {
                        c.bases.iter().find_map(|b| self.program.method(self.program.classes.get(b)?, name))
                    });
                    let Some((decl, class)) = found else {
                        return Err(self.error(format!("no base has the method {name}")));
                    };
                    return self.call_decl(decl, env.this.clone(), Some(class), args, awaited);
                }
                let target = self.object(object, env)?;
                if target.is_null() && *optional {
                    return Err(Flow::Short);
                }
                match &target {
                    Value::Result(r) if name == "ok" || name == "error" => {
                        propagating = true;
                        self.result_callback(r, name == "ok", args, env)?
                    }
                    Value::Object(o) => {
                        let args = self.args(args, env)?;
                        if let Some((decl, class)) = self.program.method(o.class, name) {
                            propagating = returns_result(decl, class);
                            self.call_decl(decl, Some(o.clone()), Some(class), args, awaited)?
                        } else if let Some(f) = o.get(name) {
                            self.call_value(&f, args, awaited)?
                        } else if synapsis::has_method(o, name) {
                            propagating = true;
                            synapsis::method(self, o, name, args)?
                        } else {
                            library::method(self, &target, name, args)?
                        }
                    }
                    Value::Class(class) => {
                        let args = self.args(args, env)?;
                        match self.program.method(class, name) {
                            Some((decl, class)) => {
                                propagating = returns_result(decl, class);
                                self.call_decl(decl, None, Some(class), args, awaited)?
                            }
                            // a name that is a class and a part of the library: `Http(baseUrl)`, `Http.serve`
                            None => match library::namespace(class.name) {
                                Some(ns) => {
                                    let v = library::static_call(self, ns, name, args)?;
                                    if awaited { self.wait(v)? } else { v }
                                }
                                None => return Err(self.error(format!("{} has no method {name}", class.name))),
                            },
                        }
                    }
                    Value::Builtin(ns) => {
                        let v = library::static_call(self, ns, name, self.args(args, env)?)?;
                        if awaited { self.wait(v)? } else { v }
                    }
                    Value::Map(m) if !library::is_method(&target, name) => {
                        let f = m.read().unwrap().get(&HKey::Str(Arc::from(name))).map(|(_, v)| v.clone());
                        match f {
                            Some(f) => self.call_value(&f, self.args(args, env)?, awaited)?,
                            None => return Err(self.error(format!("a map has no method {name}"))),
                        }
                    }
                    _ => library::method(self, &target, name, self.args(args, env)?)?,
                }
            }
            _ => {
                let f = self.eval(callee, env)?;
                let v = self.call_value(&f, self.args(args, env)?, awaited)?;
                if awaited { self.wait(v)? } else { v }
            }
        };
        if propagating
            && env.propagates
            && !kept
            && let Value::Result(r) = &value
        {
            return if r.0 { Ok(r.1.clone()) } else { Err(Flow::Return(value)) };
        }
        Ok(value)
    }

    /// `.ok(callback)` and `.error(callback)`: what the callback's last line is decides what it does
    /// (nuclear-base.md §3.2).
    fn result_callback(&self, r: &Arc<(bool, Value)>, on_ok: bool, args: &'static [Arg], env: &Env) -> R {
        let Some(arg) = args.first() else { return Ok(Value::Result(r.clone())) };
        // a callback that gives a plain value recovers an error: the expression is then that value
        let gives_value = match &arg.value.kind {
            ExprKind::Lambda(l) => match &l.body {
                LambdaBody::Expr(e) => self.gives_value(e),
                LambdaBody::Block(b) => match b.stmts.last() {
                    Some(Stmt::Expr(e)) => self.gives_value(e),
                    _ => false,
                },
            },
            _ => false,
        };
        if r.0 != on_ok {
            return Ok(if !on_ok && gives_value { r.1.clone() } else { Value::Result(r.clone()) });
        }
        let callback = self.eval(&arg.value, env)?;
        let out = self.call(&callback, vec![r.1.clone()])?;
        Ok(match out {
            Value::Result(_) => out,
            _ if !gives_value => Value::Result(r.clone()),
            _ if on_ok => Value::ok(out),
            _ => out,
        })
    }

    fn gives_value(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Call { callee, .. } => match &callee.kind {
                ExprKind::Name(n) if n == "Ok" || n == "Err" => false,
                ExprKind::Name(n) => match self.program.functions.get(n.as_str()) {
                    Some(d) => !is_void(&d.ret) && !is_result(&d.ret) && d.ret.is_some(),
                    None => self.program.classes.contains_key(n.as_str()),
                },
                _ => false,
            },
            _ => true,
        }
    }

    pub fn is(&self, v: &Value, ty: &Type) -> bool {
        match &ty.kind {
            TypeKind::Named { name, .. } => match (name.as_str(), v) {
                ("any", _) => true,
                ("string", Value::Str(_)) | ("int", Value::Int(_)) | ("double", Value::Double(_)) => true,
                ("number", Value::Int(_) | Value::Double(_)) | ("boolean", Value::Bool(_)) => true,
                ("Set", Value::Set(_)) | ("List", Value::List(_)) | ("Map", Value::Map(_)) => true,
                ("Result", Value::Result(_)) | ("Future", Value::Future(_)) => true,
                (name, Value::Object(o)) => o.class.is_a(name),
                (name, Value::Enum(e)) => e.class.name == name,
                (name, v) => library::is_type(v, name),
            },
            TypeKind::List(_) => matches!(v, Value::List(_)),
            TypeKind::Map(..) => matches!(v, Value::Map(_)),
            TypeKind::Nullable(inner) => v.is_null() || self.is(v, inner),
            TypeKind::Union(types) => types.iter().any(|t| self.is(v, t)),
            TypeKind::StrLit(s) => matches!(v, Value::Str(t) if **t == **s),
            TypeKind::NumLit(n) => v.display() == *n,
            TypeKind::Func { .. } => matches!(v, Value::Func(_)),
        }
    }
}

/// Runs a call on its own thread: an asynchronous function that nobody waits for yet.
pub fn spawn(run: impl FnOnce() -> R + Send + 'static) -> Value {
    if cfg!(target_family = "wasm") {
        // no threads: the call runs now, and `~` finds its result
        let done = match run() {
            Ok(v) => Ok(v),
            Err(Flow::Throw(e)) => Err(e),
            Err(_) => Ok(Value::Null),
        };
        return Value::Future(Arc::new(Future { state: Mutex::new(FutureState::Done(done)) }));
    }
    match std::thread::Builder::new().stack_size(STACK).spawn(run) {
        Ok(handle) => Value::Future(Arc::new(Future { state: Mutex::new(FutureState::Running(handle)) })),
        // the system gives no more threads: the call's result is that it never ran
        Err(_) => Value::Future(Arc::new(Future { state: Mutex::new(FutureState::Taken) })),
    }
}

fn generator(run: impl FnOnce(Arc<Yielder>) -> R + Send + 'static) -> Value {
    let (ask_tx, ask_rx) = channel();
    let (answer_tx, answer_rx) = channel();
    let eager = cfg!(target_family = "wasm");
    let yielder = Arc::new(Yielder { ask: Mutex::new(ask_rx), answer: Mutex::new(answer_tx), eager });
    if eager {
        if let Err(Flow::Throw(e)) = run(yielder.clone()) {
            let _ = yielder.answer.lock().unwrap().send(Some(Err(Flow::Throw(e))));
        }
        return Value::Generator(Arc::new(Generator { ask: Mutex::new(ask_tx), answer: Mutex::new(answer_rx) }));
    }
    let _ = std::thread::Builder::new().stack_size(STACK).spawn(move || {
        // nothing runs until the first value is asked for
        if yielder.ask.lock().unwrap().recv().is_err() {
            return;
        }
        let end = match run(yielder.clone()) {
            Err(Flow::Throw(e)) => Some(Err(Flow::Throw(e))),
            _ => None,
        };
        let _ = yielder.answer.lock().unwrap().send(end);
    });
    Value::Generator(Arc::new(Generator { ask: Mutex::new(ask_tx), answer: Mutex::new(answer_rx) }))
}
