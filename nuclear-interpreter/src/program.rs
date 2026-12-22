//! The declarations of a program, by name. It holds only references into the parsed files.

use crate::value::Value;
use nuclear_syntax::ast::*;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum ClassKind {
    Module,
    Enum,
    Interface,
}

pub struct Class {
    pub name: &'static str,
    pub decl: &'static Decl,
    pub kind: ClassKind,
    /// The kind of the framework: the word before the name (`usecase`), or what its folder or `@entity` says.
    pub word: &'static str,
    /// The constructor's parameters: the header's, or the ones of the `(...)` line.
    pub params: &'static [Param],
    pub ctor_body: Option<&'static Block>,
    pub fields: Vec<&'static Field>,
    pub methods: HashMap<&'static str, &'static Decl>,
    /// Every base and interface, direct or not, this one included.
    pub ancestors: Vec<&'static str>,
    /// The direct bases that are modules of the program, in order.
    pub bases: Vec<&'static str>,
    /// The fields declared `double`, here or in a base: an `int` written there becomes a `double`.
    pub doubles: Vec<&'static str>,
    /// The fields whose name in JSON is another (`@key("air_date")`), here or in a base: the field, its key.
    pub keys: Vec<(&'static str, &'static str)>,
    pub items: OnceLock<Vec<Value>>,
}

impl Class {
    pub fn is_a(&self, name: &str) -> bool {
        self.ancestors.contains(&name)
    }
}

#[derive(Default)]
pub struct Program {
    pub functions: HashMap<&'static str, &'static Decl>,
    pub classes: HashMap<&'static str, Class>,
    /// The lines of the top level, in order.
    pub top: Vec<&'static Stmt>,
    /// The declarations of the embedded library, by address.
    pub library: std::collections::HashSet<usize>,
    /// The library's own functions: what its code calls, whatever the program declares under the same name.
    pub library_functions: HashMap<&'static str, &'static Decl>,
}

fn type_name(t: &'static Type) -> Option<&'static str> {
    match &t.kind {
        TypeKind::Named { name, .. } => Some(name.as_str()),
        _ => None,
    }
}

pub fn is_double(t: &Type) -> bool {
    match &t.kind {
        TypeKind::Named { name, .. } => name == "double",
        TypeKind::Nullable(inner) => is_double(inner),
        _ => false,
    }
}

impl Program {
    /// `library`: the embedded files; a declaration of `files` with the same name replaces theirs.
    /// Each file of the program comes with the kind its folder gives its declarations (`""`: none).
    pub fn load(library: &[&'static File], files: &[(&'static File, &'static str)]) -> Program {
        let mut p = Program::default();
        let all = library.iter().map(|f| (*f, "")).chain(files.iter().copied());
        for (i, (file, folder)) in all.enumerate() {
            for item in &file.items {
                if i < library.len()
                    && let Item::Decl(d) = item
                {
                    p.library.insert(d as *const Decl as usize);
                }
                match item {
                    Item::Use(_) => {}
                    Item::Stmt(s) => p.top.push(s),
                    Item::Decl(d) if d.name.is_pascal() => {
                        p.classes.insert(d.name.name.as_str(), class_of(d, folder));
                    }
                    Item::Decl(d) => {
                        if i < library.len() {
                            p.library_functions.insert(d.name.name.as_str(), d);
                        }
                        p.functions.insert(d.name.name.as_str(), d);
                    }
                }
            }
        }
        // ancestors and inherited doubles need every class: a second pass
        let names: Vec<&'static str> = p.classes.keys().copied().collect();
        for name in names {
            let mut seen = vec![name];
            let mut doubles = Vec::new();
            let mut keys = Vec::new();
            let mut i = 0;
            while i < seen.len() {
                if let Some(c) = p.classes.get(seen[i]) {
                    doubles.extend(c.doubles.iter().copied());
                    keys.extend(c.keys.iter().copied());
                    for t in c.decl.bases.iter().chain(&c.decl.implements) {
                        if let Some(n) = type_name(t)
                            && !seen.contains(&n)
                        {
                            seen.push(n);
                        }
                    }
                }
                i += 1;
            }
            let c = p.classes.get_mut(name).unwrap();
            c.ancestors = seen;
            c.doubles = doubles;
            c.keys = keys;
        }
        p
    }

    /// A function by name, as the code that names it sees it.
    pub fn function(&self, name: &str, from_library: bool) -> Option<&'static Decl> {
        let own = if from_library { self.library_functions.get(name) } else { None };
        own.or_else(|| self.functions.get(name)).copied()
    }

    /// A method of a class or of its bases, with the class that declares it.
    pub fn method(&'static self, class: &'static Class, name: &str) -> Option<(&'static Decl, &'static Class)> {
        if let Some(m) = class.methods.get(name) {
            return Some((m, class));
        }
        class.bases.iter().find_map(|b| self.method(self.classes.get(b)?, name))
    }
}

fn class_of(d: &'static Decl, folder: &'static str) -> Class {
    let word = match d.words.iter().find(|w| w.name != "static" && w.name != "abstract") {
        Some(w) => w.name.as_str(),
        None if d.decorators.iter().any(|x| x.name == "entity") => "entity",
        None => folder,
    };
    let mut c = Class {
        name: d.name.name.as_str(),
        decl: d,
        kind: ClassKind::Module,
        word,
        params: d.params.as_ref().map(|p| p.list.as_slice()).unwrap_or(&[]),
        ctor_body: None,
        fields: Vec::new(),
        methods: HashMap::new(),
        ancestors: Vec::new(),
        bases: d.bases.iter().filter_map(type_name).collect(),
        doubles: Vec::new(),
        keys: Vec::new(),
        items: OnceLock::new(),
    };
    let mut bodies = d.params.is_some();
    let mut enum_items = 0;
    if let Body::Members(members) = &d.body {
        for m in members {
            match m {
                Member::Field(f) => c.fields.push(f),
                Member::Method(m) => {
                    bodies |= !matches!(m.body, Body::None);
                    c.methods.insert(m.name.name.as_str(), m);
                }
                Member::Ctor(ctor) => {
                    bodies = true;
                    c.params = ctor.params.list.as_slice();
                    c.ctor_body = ctor.body.as_ref();
                }
                Member::EnumItem(_) => enum_items += 1,
            }
        }
        if enum_items > 0 {
            c.kind = ClassKind::Enum;
        } else if !bodies
            && !members.is_empty()
            && c.fields.iter().all(|f| f.default.is_none())
            && !c.methods.is_empty()
            // a repository whose methods have no body is another API, not an interface
            && c.word != "repository"
            && !d.decorators.iter().any(|decorator| decorator.name == "repository")
        {
            c.kind = ClassKind::Interface;
        }
    }
    let typed = c.params.iter().map(|p| (&p.name, &p.ty)).chain(c.fields.iter().map(|f| (&f.name, &f.ty)));
    let named =
        c.params.iter().map(|p| (&p.name, &p.decorators)).chain(c.fields.iter().map(|f| (&f.name, &f.decorators)));
    c.keys = named.filter_map(|(name, decorators)| Some((name.name.as_str(), json_key(decorators)?))).collect();
    c.doubles = typed.filter(|(_, t)| t.as_ref().is_some_and(is_double)).map(|(n, _)| n.name.as_str()).collect();
    c
}

/// The name `@key("...")` gives a field in JSON.
fn json_key(decorators: &'static [Decorator]) -> Option<&'static str> {
    let args = decorators.iter().find(|d| d.name == "key")?.args.as_ref()?;
    match &args.first()?.value.kind {
        ExprKind::Str(pieces) => match pieces.as_slice() {
            [StrPiece::Text(text)] => Some(text.as_str()),
            _ => None,
        },
        _ => None,
    }
}

/// Whether a function's own body (not its lambdas) uses `~` and `yield`.
#[derive(Clone, Copy, Default)]
pub struct Uses {
    pub awaits: bool,
    pub yields: bool,
}

pub fn uses_of_body(body: &Body) -> Uses {
    let mut u = Uses::default();
    match body {
        Body::Block(b) => block(b, &mut u),
        Body::Expr(e) => expr(e, &mut u),
        _ => {}
    }
    u
}

pub fn uses_of_lambda(l: &Lambda) -> Uses {
    let mut u = Uses::default();
    match &l.body {
        LambdaBody::Block(b) => block(b, &mut u),
        LambdaBody::Expr(e) => expr(e, &mut u),
    }
    u
}

fn block(b: &Block, u: &mut Uses) {
    for s in &b.stmts {
        stmt(s, u);
    }
}

fn if_(i: &If, u: &mut Uses) {
    for (c, b) in &i.branches {
        expr(c, u);
        block(b, u);
    }
    if let Some(b) = &i.otherwise {
        block(b, u);
    }
}

fn match_(m: &Match, u: &mut Uses) {
    expr(&m.subject, u);
    for arm in &m.arms {
        match &arm.body {
            ArmBody::Expr(e) => expr(e, u),
            ArmBody::Block(b) => block(b, u),
        }
    }
}

fn stmt(s: &Stmt, u: &mut Uses) {
    match s {
        Stmt::Expr(e) => expr(e, u),
        Stmt::Assign(a) => {
            expr(&a.target, u);
            expr(&a.value, u);
        }
        Stmt::If(i) => if_(i, u),
        Stmt::For(f) => {
            expr(&f.iter, u);
            block(&f.body, u);
        }
        Stmt::While { cond, body, .. } => {
            expr(cond, u);
            block(body, u);
        }
        Stmt::Match(m) => match_(m, u),
        Stmt::Try(t) => {
            block(&t.body, u);
            if let Some((_, b)) = &t.catch {
                block(b, u);
            }
            if let Some(b) = &t.finally {
                block(b, u);
            }
        }
        Stmt::Return { value, .. } => {
            if let Some(e) = value {
                expr(e, u);
            }
        }
        Stmt::Throw { value, .. } => expr(value, u),
        Stmt::Yield { value, .. } => {
            u.yields = true;
            expr(value, u);
        }
        Stmt::Break(_) | Stmt::Continue(_) => {}
    }
}

fn expr(e: &Expr, u: &mut Uses) {
    match &e.kind {
        ExprKind::Unary { op, expr: inner } => {
            u.awaits |= *op == UnaryOp::Await;
            expr(inner, u);
        }
        ExprKind::List(items) => items.iter().for_each(|i| expr(i, u)),
        ExprKind::Object(entries) => {
            for entry in entries {
                match entry {
                    ObjEntry::Pair { value, .. } => expr(value, u),
                    ObjEntry::Spread(v) => expr(v, u),
                    ObjEntry::Shorthand(_) => {}
                }
            }
        }
        ExprKind::Str(pieces) => {
            for p in pieces {
                if let StrPiece::Interp(i) = p {
                    expr(i, u);
                }
            }
        }
        ExprKind::Binary { left, right, .. } => {
            expr(left, u);
            expr(right, u);
        }
        ExprKind::Ternary { cond, then, otherwise } => {
            expr(cond, u);
            expr(then, u);
            expr(otherwise, u);
        }
        ExprKind::Is { expr: inner, .. }
        | ExprKind::Spread(inner)
        | ExprKind::NonNull(inner)
        | ExprKind::Cast { expr: inner, .. } => expr(inner, u),
        ExprKind::Member { object, .. } => expr(object, u),
        ExprKind::Index { object, index } => {
            expr(object, u);
            expr(index, u);
        }
        ExprKind::Call { callee, args, .. } => {
            expr(callee, u);
            args.iter().for_each(|a| expr(&a.value, u));
        }
        ExprKind::ListIf { cond, value } => {
            expr(cond, u);
            expr(value, u);
        }
        ExprKind::Cascade { target, sections } => {
            expr(target, u);
            for s in sections {
                expr(&s.access, u);
                if let Some((_, v)) = &s.assign {
                    expr(v, u);
                }
            }
        }
        ExprKind::If(i) => if_(i, u),
        ExprKind::Match(m) => match_(m, u),
        // a lambda is its own function
        ExprKind::Lambda(_) => {}
        _ => {}
    }
}
