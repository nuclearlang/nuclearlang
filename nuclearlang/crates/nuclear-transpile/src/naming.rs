//! `options.snake_case_names` (Python): the camelCase names of the `.nuc` (variables, functions, methods, fields,
//! parameters, named arguments, members) are written in snake_case, as the target's convention asks. The `.nuc`
//! keeps Nuclear's rule (camelCase, nuclearlang/docs/07-reference/nuclear-base.md §2.4): only the output changes. A name that exists as
//! it is in the dialect's type definitions (`getLogger` of logging) is kept, unless the project declares it
//! ([`declared`]: a method `formatMessage` of the project is `format_message`, though `logging.Formatter` has one);
//! a member that overrides one of a class of the definitions the declaration extends or implements keeps its name.
//! Strings and map keys are data and are never renamed.

use nuclear_dialect::Dialect;
use nuclear_syntax::ast::*;
use nuclear_diag::Diagnostic;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

/// `getOne` → `get_one`, `parseHTMLText` → `parse_html_text`; PascalCase and names without capitals stay.
pub fn snake(name: &str) -> String {
    if !name.starts_with(|c: char| c.is_lowercase() || c == '_') || !name.chars().any(|c| c.is_uppercase()) {
        return name.to_string();
    }
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::with_capacity(name.len() + 4);
    for (i, &c) in chars.iter().enumerate() {
        if c.is_uppercase() {
            let prev = chars.get(i.wrapping_sub(1)).copied().filter(|_| i > 0);
            let next = chars.get(i + 1).copied();
            let starts_word = prev.is_some_and(|p| p.is_lowercase() || p.is_ascii_digit())
                || (prev.is_some_and(char::is_uppercase) && next.is_some_and(char::is_lowercase));
            if starts_word && !out.ends_with('_') {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// `find_all` → `findAll`: a target name as Nuclear writes it (for messages).
pub fn camel(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut up = false;
    for (i, c) in name.chars().enumerate() {
        if c == '_' && i > 0 {
            up = true;
        } else if up {
            out.extend(c.to_uppercase());
            up = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// The members of the classes of the definitions a declaration extends or implements (`: Formatter`): its members of
/// those names override them and keep the definitions' names.
fn inherited(decl: &Decl, d: &Dialect) -> HashSet<String> {
    decl.bases
        .iter()
        .chain(&decl.implements)
        .filter_map(|t| match &t.kind {
            TypeKind::Named { name, .. } => Some(name.clone()),
            _ => None,
        })
        .flat_map(|n| d.typedefs.members(&n).into_iter().map(|(_, m)| m.name.clone()).collect::<Vec<_>>())
        .collect()
}

/// The names the files declare (functions, methods, fields, parameters) that the type definitions also have: they are
/// the project's, written in the target's case. A member that overrides one of a class of the definitions the
/// declaration extends or implements (`: Formatter` with `formatMessage`) is not: it keeps the definitions' name.
pub fn declared<'f>(files: impl IntoIterator<Item = &'f File>, d: &Dialect) -> HashSet<String> {
    let mut out = HashSet::new();
    if !d.options.snake_case_names {
        return out;
    }
    for file in files {
        for item in &file.items {
            let Item::Decl(decl) = item else { continue };
            let inherited = inherited(decl, d);
            let mut add = |n: &str| {
                if !inherited.contains(n) {
                    out.insert(n.to_string());
                }
            };
            add(&decl.name.name);
            decl.params.iter().flat_map(|p| &p.list).for_each(|p| add(&p.name.name));
            if let Body::Members(ms) = &decl.body {
                for m in ms {
                    match m {
                        Member::Field(f) => add(&f.name.name),
                        Member::Method(md) => {
                            add(&md.name.name);
                            md.params.iter().flat_map(|p| &p.list).for_each(|p| add(&p.name.name));
                        }
                        Member::Ctor(c) => c.params.list.iter().for_each(|p| add(&p.name.name)),
                        Member::EnumItem(_) => {}
                    }
                }
            }
        }
    }
    out
}

/// Renames the file's names when the dialect asks for it; answers each output name with the source name it came from
/// (only the renamed ones), so messages can name what the `.nuc` writes ([`restore`]). `own`: the names the project
/// declares ([`declared`]), renamed even where the type definitions have them.
pub fn apply(file: &mut File, d: &Dialect, own: &HashSet<String>) -> HashMap<String, String> {
    if !d.options.snake_case_names {
        return HashMap::new();
    }
    let keep: HashSet<String> = d
        .typedefs
        .declarations()
        .flat_map(|(_, decl)| {
            std::iter::once(decl.name.clone())
                .chain(decl.members.iter().map(|m| m.name.clone()))
                .chain(decl.params.iter().map(|p| p.name.clone()))
                .chain(decl.constructors.iter().flat_map(|c| c.params.iter().map(|p| p.name.clone())))
        })
        .filter(|n| n.chars().any(char::is_uppercase) && !own.contains(n))
        .collect();
    let overrides = file
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Decl(decl) => Some((decl.name.name.clone(), inherited(decl, d))),
            _ => None,
        })
        .filter(|(_, names)| !names.is_empty())
        .collect();
    let r = Renamer { keep, overrides, renamed: RefCell::default() };
    for item in &mut file.items {
        match item {
            Item::Use(u) => u.names.iter_mut().for_each(|n| r.ident(n)),
            Item::Decl(decl) => r.decl(decl),
            Item::Stmt(s) => r.stmt(s),
        }
    }
    r.renamed.into_inner()
}

/// Writes back the source names in the messages and in the fixes: `'NewLoan' has no member 'id'; its members:
/// book_id` → `... bookId`, and a fix that writes a name writes the source's (`team_of_channel` → `teamOfChannel`:
/// a fix is Nuclear code). A renamed name always has an `_` (English words of a message never do), so only those
/// words change.
pub fn restore(diags: &mut [Diagnostic], names: &HashMap<String, String>) {
    if names.is_empty() {
        return;
    }
    let source = |text: &str| {
        let mut out = String::with_capacity(text.len());
        let mut word = String::new();
        let flush = |w: &mut String, out: &mut String| {
            out.push_str(names.get(w.as_str()).map_or(w.as_str(), String::as_str));
            w.clear();
        };
        for c in text.chars() {
            if c.is_alphanumeric() || c == '_' {
                word.push(c);
            } else {
                flush(&mut word, &mut out);
                out.push(c);
            }
        }
        flush(&mut word, &mut out);
        out
    };
    for d in diags {
        d.message = source(&d.message);
        if let Some(fix) = &mut d.fix {
            fix.replacement = source(&fix.replacement);
        }
    }
}

struct Renamer {
    keep: HashSet<String>,
    /// a declaration's members that override those of a class of the definitions it extends: their names stay
    overrides: HashMap<String, HashSet<String>>,
    renamed: RefCell<HashMap<String, String>>,
}

impl Renamer {
    fn name(&self, n: &mut String) {
        if !self.keep.contains(n.as_str()) {
            let out = snake(n);
            if out != *n {
                self.renamed.borrow_mut().entry(out.clone()).or_insert_with(|| n.clone());
                *n = out;
            }
        }
    }

    fn ident(&self, i: &mut Ident) {
        self.name(&mut i.name);
    }

    fn decl(&self, d: &mut Decl) {
        let overridden = self.overrides.get(&d.name.name).cloned().unwrap_or_default();
        self.ident(&mut d.name);
        d.decorators.iter_mut().for_each(|x| self.decorator(x));
        if let Some(p) = &mut d.params {
            p.list.iter_mut().for_each(|p| self.param(p));
        }
        match &mut d.body {
            Body::None => {}
            Body::Block(b) => self.block(b),
            Body::Expr(e) => self.expr(e),
            Body::Members(ms) => {
                for m in ms {
                    match m {
                        Member::Field(f) => {
                            if !overridden.contains(&f.name.name) {
                                self.ident(&mut f.name);
                            }
                            f.decorators.iter_mut().for_each(|x| self.decorator(x));
                            if let Some(e) = &mut f.default {
                                self.expr(e);
                            }
                        }
                        Member::Method(md) => {
                            let name = overridden.contains(&md.name.name).then(|| md.name.name.clone());
                            self.decl(md);
                            if let Some(name) = name {
                                md.name.name = name; // it overrides the definitions' member: its name stays
                            }
                        }
                        Member::Ctor(c) => {
                            c.params.list.iter_mut().for_each(|p| self.param(p));
                            if let Some(b) = &mut c.body {
                                self.block(b);
                            }
                        }
                        Member::EnumItem(e) => e.args.iter_mut().for_each(|a| self.expr(a)),
                    }
                }
            }
        }
    }

    fn decorator(&self, d: &mut Decorator) {
        for a in d.args.iter_mut().flatten() {
            self.arg(a);
        }
    }

    fn param(&self, p: &mut Param) {
        self.ident(&mut p.name);
        p.decorators.iter_mut().for_each(|x| self.decorator(x));
        if let Some(e) = &mut p.default {
            self.expr(e);
        }
    }

    fn arg(&self, a: &mut Arg) {
        if let Some(n) = &mut a.name {
            self.ident(n);
        }
        self.expr(&mut a.value);
    }

    fn block(&self, b: &mut Block) {
        b.stmts.iter_mut().for_each(|s| self.stmt(s));
    }

    fn if_(&self, i: &mut If) {
        for (c, b) in &mut i.branches {
            self.expr(c);
            self.block(b);
        }
        if let Some(b) = &mut i.otherwise {
            self.block(b);
        }
    }

    fn match_(&self, m: &mut Match) {
        self.expr(&mut m.subject);
        for arm in &mut m.arms {
            for p in &mut arm.patterns {
                if let Pattern::Value(e) = p {
                    self.expr(e);
                }
            }
            match &mut arm.body {
                ArmBody::Expr(e) => self.expr(e),
                ArmBody::Block(b) => self.block(b),
            }
        }
    }

    fn stmt(&self, s: &mut Stmt) {
        match s {
            Stmt::Expr(e) | Stmt::Throw { value: e, .. } | Stmt::Yield { value: e, .. } => self.expr(e),
            Stmt::Assign(a) => {
                self.expr(&mut a.target);
                self.expr(&mut a.value);
            }
            Stmt::If(i) => self.if_(i),
            Stmt::For(f) => {
                f.vars.iter_mut().for_each(|v| self.ident(v));
                self.expr(&mut f.iter);
                self.block(&mut f.body);
            }
            Stmt::While { cond, body, .. } => {
                self.expr(cond);
                self.block(body);
            }
            Stmt::Match(m) => self.match_(m),
            Stmt::Try(t) => {
                self.block(&mut t.body);
                if let Some((v, b)) = &mut t.catch {
                    if let Some(v) = v {
                        self.ident(v);
                    }
                    self.block(b);
                }
                if let Some(b) = &mut t.finally {
                    self.block(b);
                }
            }
            Stmt::Return { value, .. } => {
                if let Some(e) = value {
                    self.expr(e);
                }
            }
            Stmt::Break(_) | Stmt::Continue(_) => {}
        }
    }

    fn expr(&self, e: &mut Expr) {
        match &mut e.kind {
            ExprKind::Name(n) | ExprKind::SelfField(n) => self.name(n),
            ExprKind::Str(pieces) => {
                for p in pieces {
                    if let StrPiece::Interp(x) = p {
                        self.expr(x);
                    }
                }
            }
            ExprKind::List(xs) => xs.iter_mut().for_each(|x| self.expr(x)),
            ExprKind::Object(entries) => {
                for en in entries {
                    match en {
                        // a key is data (a JSON field, a column name): only its value is code
                        ObjEntry::Pair { value, .. } => self.expr(value),
                        ObjEntry::Shorthand(i) => self.ident(i),
                        ObjEntry::Spread(x) => self.expr(x),
                    }
                }
            }
            ExprKind::Unary { expr, .. }
            | ExprKind::Is { expr, .. }
            | ExprKind::Spread(expr)
            | ExprKind::NonNull(expr)
            | ExprKind::Cast { expr, .. } => self.expr(expr),
            ExprKind::Binary { left, right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            ExprKind::Ternary { cond, then, otherwise } => {
                self.expr(cond);
                self.expr(then);
                self.expr(otherwise);
            }
            ExprKind::Member { object, name, .. } => {
                self.expr(object);
                self.ident(name);
            }
            ExprKind::Index { object, index } => {
                self.expr(object);
                self.expr(index);
            }
            ExprKind::Call { callee, args, .. } => {
                self.expr(callee);
                args.iter_mut().for_each(|a| self.arg(a));
            }
            ExprKind::ListIf { cond, value } => {
                self.expr(cond);
                self.expr(value);
            }
            ExprKind::Cascade { target, sections } => {
                self.expr(target);
                for s in sections {
                    self.expr(&mut s.access);
                    if let Some((_, v)) = &mut s.assign {
                        self.expr(v);
                    }
                }
            }
            ExprKind::Lambda(l) => {
                l.params.iter_mut().for_each(|p| self.param(p));
                match &mut l.body {
                    LambdaBody::Expr(x) => self.expr(x),
                    LambdaBody::Block(b) => self.block(b),
                }
            }
            ExprKind::If(i) => self.if_(i),
            ExprKind::Match(m) => self.match_(m),
            ExprKind::This
            | ExprKind::Super
            | ExprKind::Number(_)
            | ExprKind::Bool(_)
            | ExprKind::Null
            | ExprKind::CascadeSelf => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{restore, snake};
    use nuclear_diag::{Diagnostic, Span, codes};

    #[test]
    fn camel_to_snake() {
        assert_eq!(snake("getOne"), "get_one");
        assert_eq!(snake("parseHTMLText"), "parse_html_text");
        assert_eq!(snake("toV2"), "to_v2");
        assert_eq!(snake("_privateName"), "_private_name");
        assert_eq!(snake("name"), "name");
        assert_eq!(snake("already_snake"), "already_snake");
        assert_eq!(snake("Character"), "Character");
        assert_eq!(super::camel("find_all"), "findAll");
        assert_eq!(super::camel("_private_name"), "_privateName");
    }

    #[test]
    fn messages_name_what_the_source_writes() {
        let names = [("book_id".to_string(), "bookId".to_string())].into_iter().collect();
        let mut d = vec![Diagnostic::error(codes::UNKNOWN_MEMBER, Span::default(), "'NewLoan' has no member 'id'; its members: book_id, reader")];
        restore(&mut d, &names);
        assert_eq!(d[0].message, "'NewLoan' has no member 'id'; its members: bookId, reader");
        // a fix is Nuclear code: it writes the name the source has
        let mut d = vec![Diagnostic::warning(codes::NEEDLESS_NON_NULL, Span::default(), "'book_id' is not null here").with_fix(Span::default(), "book_id")];
        restore(&mut d, &names);
        assert_eq!((d[0].message.as_str(), d[0].fix.as_ref().unwrap().replacement.as_str()), ("'bookId' is not null here", "bookId"));
    }
}
