//! The project diagram (`.nuclear/diagram.nucd`): the whole project as a text a tool draws (nuclearlang/docs/07-reference/
//! diagram.md). One fact per line, `keyword name key=value "text"`, indented by what holds it: the groups (components
//! and folders), their nodes (a declaration), a node's fields, methods and views (what its `build` draws), then the
//! systems outside the app and every link. It names no dialect: the same project gives the same diagram in each one.

use crate::analysis::{walk_expr, walk_stmt_exprs};
use crate::contract::{Lines, VERBS, call_args, callee, first_str, literal, named_or_first, named_str, type_text, walk_decl};
use crate::project::{self, Manifest};
use nuclear_dialect::Dialect;
use nuclear_syntax::ast::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::Path;

/// Where the diagram is written, next to the project card and the map.
pub const DIAGRAM_FILE: &str = ".nuclear/diagram.nucd";

/// The arguments of a view that say how it looks or behaves, never what it contains.
const LOOKS: [&str; 23] = [
    "style", "padding", "margin", "decoration", "duration", "curve", "shape", "border", "borderRadius", "constraints", "alignment", "controller",
    "physics", "theme", "color", "backgroundColor", "gradient", "boxShadow", "transform", "key", "className", "delegate", "gridDelegate",
];
/// The arguments whose text a view shows (the first one with a text is the view's; `""` is an argument with no name).
const TEXTS: [&str; 16] = [
    "", "children", "child", "title", "subtitle", "label", "labelText", "text", "content", "placeholder", "hint", "hintText", "message", "caption",
    "alt", "value",
];
/// The arguments `look` says: how a view is seen, its values as written (nested ones by their own name).
const SEEN: [&str; 44] = [
    "style", "padding", "margin", "decoration", "shape", "border", "borderRadius", "constraints", "alignment", "color", "backgroundColor",
    "foregroundColor", "gradient", "boxShadow", "gridDelegate", "width", "height", "size", "radius", "mainAxisAlignment", "crossAxisAlignment",
    "mainAxisSize", "textAlign", "elevation", "spacing", "runSpacing", "flex", "scrollDirection", "centerTitle", "obscureText", "maxLines",
    "fit", "thickness", "itemCount", "crossAxisCount", "selectedIndex", "value", "theme", "label", "labelText", "hint", "hintText", "placeholder",
    "type",
];
/// The arguments whose text is an address of the app.
const ADDRESSES: [&str; 6] = ["href", "to", "path", "route", "forward", "redirect"];

/// A file of the project, read and parsed (a file with errors gives what could be parsed).
struct Source {
    rel: String,
    text: String,
    file: File,
}

/// A declaration of the project: a box of the diagram.
struct Node<'a> {
    id: String,
    group: String,
    kind: String,
    src: &'a Source,
    decl: &'a Decl,
    /// The address of a screen (`@screen(route = "/todos/:id")`).
    route: Option<String>,
}

/// Where an expression leads: a node, the member of it that is called, and whether it opens a screen.
struct Ref {
    node: usize,
    member: Option<String>,
    opens: bool,
}

struct Project<'a> {
    nodes: Vec<Node<'a>>,
    by_name: HashMap<&'a str, Vec<usize>>,
    /// The app's texts by component (`"characters.list.title".tr()`), in English when it has it, else its first language.
    texts: serde_json::Map<String, serde_json::Value>,
}

/// `assets/i18n/<language>/<component>.json`.
fn translations(root: &Path) -> serde_json::Map<String, serde_json::Value> {
    let files = |dir: &Path| {
        let mut all: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
        all.sort();
        all
    };
    let languages = files(&root.join("assets/i18n"));
    let Some(dir) = languages.iter().find(|d| d.ends_with("en")).or(languages.first()) else { return Default::default() };
    let read = |f: &Path| Some((f.file_stem()?.to_str()?.to_string(), serde_json::from_str(&std::fs::read_to_string(f).ok()?).ok()?));
    files(dir).iter().filter_map(|f| read(f)).collect()
}

/// The names in sight of a member and the type of each: the parameters, the fields, the constructor's.
type Scope = HashMap<String, String>;

/// The diagram of the project in `root`.
pub fn diagram(root: &Path, manifest: &Manifest, dialect: &Dialect) -> String {
    let out_dir = root.join(project::output_dir(manifest, dialect));
    let mut sources = Vec::new();
    for rel in project::sources(root, &out_dir) {
        let rel_text = rel.to_string_lossy().replace('\\', "/");
        let kind = project::default_kind(dialect, rel_text.trim_end_matches(".nuc"));
        // the tests are not part of what the app is
        if dialect.project.manifest.as_ref().is_some_and(|m| rel_text == m.file) || matches!(kind.as_deref(), Some("tests" | "integration")) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(root.join(&rel)) else { continue };
        let file = nuclear_syntax::parse(&text).file;
        sources.push(Source { rel: rel_text, text, file });
    }
    let mut project = Project::new(&sources, dialect);
    project.texts = translations(root);
    let project = project;
    let mut out = String::from("diagram 1\n");
    let _ = write!(out, "app {}", word(&manifest.name));
    if let Some(p) = &manifest.platform {
        let _ = write!(out, " platform={}", word(p));
    }
    out.push('\n');

    // the components first, then the shared folders and the app's root files
    let mut groups: BTreeMap<(bool, &str), Vec<usize>> = BTreeMap::new();
    for (i, n) in project.nodes.iter().enumerate() {
        groups.entry((!n.src.rel.starts_with("components/"), &n.group)).or_default().push(i);
    }
    let mut links = Links::default();
    for ((folder, group), nodes) in &groups {
        let _ = writeln!(out, "\n{} {}", if *folder { "folder" } else { "component" }, word(group));
        for &i in nodes {
            project.write_node(i, &mut out, &mut links);
        }
    }
    let systems = project.systems(&mut links);
    if !systems.is_empty() {
        let _ = write!(out, "\n{systems}");
    }
    out.push('\n');
    for l in &links.all {
        // a call already joins the two: a plain `uses` of the same pair says nothing more
        if l.kind != "uses" || !links.joined.contains(&(l.from.clone(), l.to.clone())) {
            let _ = writeln!(out, "link {} -> {} {}{}", l.from, l.to, l.kind, l.rest);
        }
    }
    out.truncate(out.trim_end().len());
    out.push('\n');
    out
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Link {
    from: String,
    to: String,
    kind: &'static str,
    rest: String,
}

/// The links in the order they are found, each once.
#[derive(Default)]
struct Links {
    all: Vec<Link>,
    seen: BTreeSet<Link>,
    /// The pairs of nodes a call or an address joins.
    joined: BTreeSet<(String, String)>,
}

impl Links {
    fn add(&mut self, from: &str, to: &str, kind: &'static str, rest: &str) {
        let link = Link { from: from.into(), to: to.into(), kind, rest: rest.into() };
        if self.seen.insert(link.clone()) {
            self.all.push(link);
        }
    }
}

impl<'a> Project<'a> {
    fn new(sources: &'a [Source], dialect: &Dialect) -> Project<'a> {
        let mut nodes = Vec::new();
        let mut by_name: HashMap<&str, Vec<usize>> = HashMap::new();
        for src in sources {
            let by_folder = project::default_kind(dialect, src.rel.trim_end_matches(".nuc"));
            let parts: Vec<&str> = src.rel.split('/').collect();
            let group = match parts[..] {
                ["components", c, _, ..] => c.to_string(),
                [folder, _, ..] => folder.to_string(),
                _ => ".".to_string(),
            };
            for item in &src.file.items {
                let Item::Decl(d) = item else { continue };
                let own = d.words.iter().map(|w| w.name.clone()).find(|w| dialect.kinds.contains_key(w));
                let plain = if d.name.is_pascal() { "module" } else { "function" };
                // a folder's kind is of its modules: a function beside them is a function
                let kind = own.or_else(|| by_folder.clone().filter(|_| d.name.is_pascal())).unwrap_or_else(|| plain.into());
                let route = d.decorators.iter().find(|x| x.name == "screen").and_then(|x| named_or_first(x.args.as_deref(), "route"));
                by_name.entry(&d.name.name).or_default().push(nodes.len());
                nodes.push(Node { id: d.name.name.clone(), group: group.clone(), kind, src, decl: d, route });
            }
        }
        // a name declared twice is told apart by its file
        for same in by_name.values().filter(|v| v.len() > 1) {
            for &i in same {
                let n: &mut Node = &mut nodes[i];
                n.id = format!("{}:{}", n.src.rel.trim_end_matches(".nuc"), n.id);
            }
        }
        Project { nodes, by_name, texts: Default::default() }
    }

    /// The node a name means from `group`: the one of the same group when several share it.
    fn find(&self, name: &str, group: &str) -> Option<usize> {
        let all = self.by_name.get(name)?;
        all.iter().find(|&&i| self.nodes[i].group == group).or(all.first()).copied()
    }

    fn write_node(&self, i: usize, out: &mut String, links: &mut Links) {
        let n = &self.nodes[i];
        let (d, source) = (n.decl, &n.src.text);
        let lines = Lines::new(source, &n.src.file.comments);
        // its last line with code (a block's span reaches the next declaration)
        let last = |s: nuclear_diag::Span| s.start + source.get(s.start..s.end).map_or(0, |t| t.trim_end().len().saturating_sub(1));
        let span = |s: nuclear_diag::Span| format!(" line={} end={}", lines.line(s.start), lines.line(last(s)));
        let text = |pos: usize| lines.doc(pos).map(|t| format!(" {}", quoted(&t))).unwrap_or_default();
        let _ = write!(out, "  node {} kind={} file={}{}", word(&n.id), word(&n.kind), word(&n.src.rel), span(d.span));
        if let Some(route) = &n.route {
            let _ = write!(out, " route={}", word(route));
        }
        // the piece that frames the screen (its tabs) and the place it has there: `shell = { widget: MainShell, tab: 0 }`
        for a in d.decorators.iter().filter(|x| x.name == "screen").flat_map(|x| x.args.iter().flatten()) {
            let ExprKind::Object(all) = &a.value.kind else { continue };
            for (key, value) in all.iter().filter_map(pair).filter(|_| a.name.as_ref().is_some_and(|n| n.name == "shell")) {
                match (&value.kind, key) {
                    (ExprKind::Name(w), "widget") => {
                        if let Some(i) = self.find(w, &n.group) {
                            let _ = write!(out, " shell={}", word(&self.nodes[i].id));
                        }
                    }
                    (ExprKind::Number(_), "tab") => _ = write!(out, " tab={}", &source[value.span.start..value.span.end]),
                    _ => {}
                }
            }
        }
        let _ = writeln!(out, "{}", text(d.span.start));

        let mut scope = Scope::new();
        let mut names = |ps: &Params| ps.list.iter().for_each(|p| scope_add(&mut scope, &p.name.name, p.ty.as_ref()));
        d.params.iter().for_each(&mut names);
        if let Body::Members(ms) = &d.body {
            ms.iter().for_each(|m| if let Member::Ctor(c) = m { names(&c.params) });
            ms.iter().for_each(|m| if let Member::Field(f) = m { scope_add(&mut scope, &f.name.name, f.ty.as_ref()) });
        }

        let base = d.decorators.iter().find(|x| x.name == "controller" || x.name == "repository");
        let base = base.and_then(|x| named_or_first(x.args.as_deref(), "path")).unwrap_or_default();
        if let Some(p) = &d.params {
            for x in &p.list {
                let _ = writeln!(out, "    param {} type={}", word(&x.name.name), word(&type_text(x.ty.as_ref())));
            }
        }
        for x in &d.decorators {
            for a in x.args.iter().flatten() {
                self.link_expr(n, &n.id, &a.value, &scope, links);
            }
        }
        let mut types: Vec<&Type> = Vec::new();
        let sign = |ps: &'a Option<Params>, ret: &'a Option<Type>, types: &mut Vec<&'a Type>| {
            types.extend(ps.iter().flat_map(|p| &p.list).filter_map(|p| p.ty.as_ref()));
            types.extend(ret.iter());
        };
        types.extend(&d.bases);
        types.extend(&d.implements);
        sign(&d.params, &d.ret, &mut types);
        match &d.body {
            Body::Members(ms) => {
                for m in ms {
                    match m {
                        Member::Field(f) => {
                            types.extend(f.ty.iter());
                            let opt = if f.optional { "?" } else { "" };
                            let ty = f.ty.as_ref().map(|t| format!(" type={}", word(&(type_text(Some(t)) + opt)))).unwrap_or_default();
                            let _ = writeln!(out, "    field {} line={}{ty}{}", word(&f.name.name), lines.line(f.span.start), text(f.span.start));
                            f.default.iter().for_each(|e| self.link_expr(n, &n.id, e, &scope, links));
                        }
                        Member::EnumItem(e) => {
                            let _ = writeln!(out, "    field {} line={}{}", word(&e.name.name), lines.line(e.span.start), text(e.span.start));
                        }
                        Member::Ctor(c) => {
                            types.extend(c.params.list.iter().filter_map(|p| p.ty.as_ref()));
                            // a module written as its constructor alone: its parameters are its fields
                            let only = ms.len() == 1 && c.body.is_none();
                            for x in &c.params.list {
                                let word_ = if only { "field" } else { "param" };
                                let _ = writeln!(out, "    {word_} {} type={}", word(&x.name.name), word(&type_text(x.ty.as_ref())));
                            }
                            for s in c.body.iter().flat_map(|b| &b.stmts) {
                                walk_stmt_exprs(s, &mut |e| self.link_one(n, &n.id, e, &scope, links));
                            }
                        }
                        Member::Method(x) => {
                            sign(&x.params, &x.ret, &mut types);
                            let route = x.decorators.iter().find(|y| VERBS.contains(&y.name.as_str())).map(|v| {
                                let own = named_or_first(v.args.as_deref(), "path").unwrap_or_default();
                                let path = [base.as_str(), &own].iter().map(|p| p.trim_matches('/')).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("/");
                                format!(" route={}", word(&format!("{} /{path}", v.name.to_uppercase())))
                            });
                            let ps = x.params.iter().flat_map(|p| &p.list).map(|p| {
                                let opt = if p.optional { "?" } else { "" };
                                format!("{}{opt}{}", p.name.name, p.ty.as_ref().map(|t| format!(": {}", type_text(Some(t)))).unwrap_or_default())
                            });
                            let ret = x.ret.as_ref().map(|t| format!(" {}", type_text(Some(t)))).unwrap_or_default();
                            let sign = word(&format!("({}){ret}", ps.collect::<Vec<_>>().join(", ")));
                            let _ = writeln!(out, "    method {}{} sign={sign}{}{}", word(&x.name.name), span(x.span), route.unwrap_or_default(), text(x.span.start));
                            let mut own = scope.clone();
                            x.params.iter().flat_map(|p| &p.list).for_each(|p| scope_add(&mut own, &p.name.name, p.ty.as_ref()));
                            let from = format!("{}.{}", n.id, x.name.name);
                            walk_decl(x, &mut |e| self.link_one(n, &from, e, &own, links));
                            if x.name.name == "build" {
                                self.views(n, &x.body, &own, 4, out);
                            }
                        }
                    }
                }
            }
            _ => {
                walk_decl(d, &mut |e| self.link_one(n, &n.id, e, &scope, links));
            }
        }
        // what it is given and what it handles: a piece it did not call is used, a type of data is carried
        for t in types {
            let mut found = Vec::new();
            type_names(t, &mut found);
            for name in found {
                let Some(to) = self.find(name, &n.group).filter(|&t| t != i) else { continue };
                let to = &self.nodes[to];
                if is_data(&to.kind) {
                    links.add(&n.id, &to.id, "data", "");
                } else {
                    links.add(&n.id, &to.id, "uses", "");
                }
            }
        }
    }

    fn link_expr(&self, n: &Node, from: &str, e: &Expr, scope: &Scope, links: &mut Links) {
        walk_expr(e, &mut |x| self.link_one(n, from, x, scope, links));
        // `{ forward: "/login" }` in a decorator: where the screen sends its visitor
        walk_expr(e, &mut |x| {
            if let ExprKind::Object(entries) = &x.kind {
                for en in entries {
                    if let ObjEntry::Pair { key: ObjKey::Ident(k), value } = en
                        && ADDRESSES.contains(&k.name.as_str())
                        && let Some(to) = self.at_address(value)
                    {
                        links.add(from, &self.nodes[to].id, "opens", "");
                    }
                }
            }
        });
    }

    /// The links of one expression (its children are walked by the caller).
    fn link_one(&self, n: &Node, from: &str, e: &Expr, scope: &Scope, links: &mut Links) {
        // `~publish("tasks.created", value)`: to each method that listens to the topic
        if callee(e) == Some("publish")
            && let Some(topic) = first_str(call_args(e))
        {
            for to in &self.nodes {
                let Body::Members(ms) = &to.decl.body else { continue };
                for m in ms {
                    if let Member::Method(x) = m
                        && x.decorators.iter().any(|y| y.name == "consumer" && first_str(y.args.as_deref()).as_deref() == Some(&topic))
                    {
                        links.add(from, &format!("{}.{}", to.id, x.name.name), "publishes", &format!(" {}", quoted(&topic)));
                    }
                }
            }
        }
        for r in self.refs(n, e, scope) {
            let to = &self.nodes[r.node];
            if to.id == n.id {
                continue;
            }
            let (kind, target) = match (&r.member, r.opens) {
                (_, true) => ("opens", to.id.clone()),
                // a field read is data carried, not a call
                _ if is_data(&to.kind) => ("data", to.id.clone()),
                (Some(m), _) => ("calls", format!("{}.{m}", to.id)),
                // a function is called, a view is drawn, the rest is named
                (None, _) if to.kind == "function" => ("calls", to.id.clone()),
                (None, _) => ("uses", to.id.clone()),
            };
            if kind == "calls" || kind == "opens" {
                links.joined.insert((n.id.clone(), to.id.clone()));
            }
            if kind == "uses" || kind == "data" {
                links.add(&n.id, &target, kind, "");
            } else {
                links.add(from, &target, kind, "");
            }
        }
    }

    /// What one expression names: `Manager.load`, `tasks.list` (by the type of `tasks`), `NewScreen(...)`, an address.
    fn refs(&self, n: &Node, e: &Expr, scope: &Scope) -> Vec<Ref> {
        let mut out = Vec::new();
        match &e.kind {
            ExprKind::Member { object, name, .. } => {
                let ty = match &object.kind {
                    ExprKind::Name(o) => scope.get(o).cloned().or_else(|| o.starts_with(char::is_uppercase).then(|| o.clone())),
                    ExprKind::SelfField(o) => scope.get(o).cloned(),
                    // `inject<TasksComponent>().list()`
                    ExprKind::Call { type_args, .. } if callee(object) == Some("inject") => type_args.first().map(|t| type_text(Some(t))),
                    _ => None,
                };
                if let Some(node) = ty.and_then(|t| self.find(&t, &n.group)) {
                    out.push(Ref { node, member: Some(name.name.clone()), opens: false });
                }
            }
            ExprKind::Name(name) if !scope.contains_key(name) => {
                if let Some(node) = self.find(name, &n.group) {
                    let to = &self.nodes[node];
                    let member = to.decl.name.is_pascal() || to.kind == "function";
                    if member {
                        out.push(Ref { node, member: None, opens: to.route.is_some() });
                    }
                }
            }
            ExprKind::Call { args, .. } if n.kind != "repository" => {
                for a in args {
                    let address = a.name.as_ref().is_some_and(|x| ADDRESSES.contains(&x.name.as_str()));
                    let go = callee(e).is_some_and(|c| c.starts_with("goTo") || c.starts_with("navigate"))
                        || matches!(&e.kind, ExprKind::Call { callee, .. } if matches!(&callee.kind, ExprKind::Member { name, .. } if ["goTo", "pushTo", "go", "push", "navigate"].contains(&name.name.as_str())));
                    if (address || (go && a.name.is_none()))
                        && let Some(node) = self.at_address(&a.value)
                    {
                        out.push(Ref { node, member: None, opens: true });
                    }
                }
            }
            _ => {}
        }
        out
    }

    /// The screen at an address written in the code: `"/todos/${id}"` is the screen of `/todos/:id`.
    fn at_address(&self, e: &Expr) -> Option<usize> {
        let ExprKind::Str(pieces) = &e.kind else { return None };
        let text: String = pieces.iter().map(|p| if let StrPiece::Text(t) = p { t.as_str() } else { "\u{0}" }).collect();
        let path = text.split(['?', '#']).next().unwrap_or_default();
        if !path.starts_with('/') {
            return None;
        }
        let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
        // the parts written the same: the most of them is the closest address, as the routers choose
        let same = |route: &str| {
            let own: Vec<&str> = route.trim_matches('/').split('/').collect();
            let fits = own.len() == parts.len() && own.iter().zip(&parts).all(|(r, p)| r == p || (r.starts_with(':') && !p.is_empty()));
            fits.then(|| own.iter().zip(&parts).filter(|(r, p)| r == p).count())
        };
        let found = self.nodes.iter().enumerate().filter_map(|(i, n)| Some((same(n.route.as_deref()?)?, i)));
        found.max_by_key(|&(same, i)| (same, std::cmp::Reverse(i))).map(|(_, i)| i)
    }

    // ---------- what a screen draws ----------

    fn views(&self, n: &Node, body: &Body, scope: &Scope, depth: usize, out: &mut String) {
        let mut v = Views { project: self, node: n, scope, locals: HashMap::new(), out };
        match body {
            Body::Expr(e) => v.expr(e, "", depth),
            Body::Block(b) => v.block(&b.stmts, "", depth),
            _ => {}
        }
    }

    // ---------- the systems outside the app ----------

    /// Who uses the app and what it connects to (`connections` of its configuration), with their links.
    fn systems(&self, links: &mut Links) -> String {
        let mut out = String::new();
        let screens: Vec<&Node> = self.nodes.iter().filter(|n| n.route.is_some()).collect();
        let of = |kind: &str| self.nodes.iter().filter(|n| n.kind == kind).collect::<Vec<_>>();
        let (controllers, servers) = (of("controller"), of("mcp"));
        if !screens.is_empty() {
            out += "system user kind=person \"Who uses the app\"\n";
            // the user enters by `/`; an app without it, by any address that needs no parameter
            let at = |f: &dyn Fn(&str) -> bool| screens.iter().filter(|n| n.route.as_deref().is_some_and(f)).collect::<Vec<_>>();
            let first = at(&|r| r == "/");
            for n in if first.is_empty() { at(&|r| !r.contains(':')) } else { first } {
                links.add("user", &n.id, "opens", "");
            }
        }
        for (who, text, nodes) in [("client", "Who calls the API", &controllers), ("agent", "An AI client that uses the tools", &servers)] {
            if !nodes.is_empty() {
                let _ = writeln!(out, "system {who} kind=person {}", quoted(text));
                nodes.iter().for_each(|n| links.add(who, &n.id, "calls", ""));
            }
        }
        // each connection: (its id, its kind, the name a repository picks it by)
        let mut found: Vec<(String, &str, String)> = Vec::new();
        for n in self.nodes.iter().filter(|n| n.kind == "appConfig" || n.kind == "config") {
            let Body::Members(ms) = &n.decl.body else { continue };
            for m in ms {
                let Member::Field(f) = m else { continue };
                let items: Vec<&Expr> = match f.default.as_ref().map(|e| &e.kind) {
                    Some(ExprKind::List(items)) if f.name.name == "connections" => items.iter().collect(),
                    _ => continue,
                };
                for e in items {
                    let Some(what) = callee(e) else { continue };
                    let args = call_args(e);
                    let name = named_str(args, "connectionName").or_else(|| named_str(args, "name")).unwrap_or_else(|| "default".into());
                    let kind = system_kind(what);
                    let mut id = if name == "default" { what.to_string() } else { format!("{what}:{name}") };
                    if found.iter().any(|(i, ..)| *i == id) {
                        id = format!("{id}:{}", n.group);
                    }
                    if found.iter().any(|(i, ..)| *i == id) {
                        continue;
                    }
                    let host = address(args).map(|h| format!(" at={}", word(&h))).unwrap_or_default();
                    let _ = writeln!(out, "system {} kind={kind}{host}", word(&id));
                    links.add(&n.id, &id, "configures", "");
                    found.push((id, kind, name));
                }
            }
        }
        let on_device = self.nodes.iter().any(|n| n.kind == "repository" && has_flag(n.decl, "repository", "saveLocal"));
        if on_device {
            out += "system device kind=database \"What the app keeps on the device\"\n";
        }
        for n in &self.nodes {
            let pick = |kind: &str, name: &str| {
                let all: Vec<_> = found.iter().filter(|(_, k, _)| *k == kind).collect();
                all.iter().find(|(.., own)| own == name).or(if name == "default" && all.len() == 1 { all.first() } else { None }).map(|(id, ..)| id.clone())
            };
            match n.kind.as_str() {
                "repository" => {
                    let head = n.decl.decorators.iter().find(|x| x.name == "repository");
                    let args = head.and_then(|x| x.args.as_deref());
                    let name = named_str(args, "connection").or_else(|| named_str(args, "connectionName")).unwrap_or_else(|| "default".into());
                    let http = matches!(&n.decl.body, Body::Members(ms) if ms.iter().any(|m| matches!(m, Member::Method(x) if x.decorators.iter().any(|y| VERBS.contains(&y.name.as_str())))));
                    if let Some(id) = pick(if http { "api" } else { "database" }, &name) {
                        links.add(&n.id, &id, if http { "requests" } else { "stores" }, "");
                    }
                    if has_flag(n.decl, "repository", "saveLocal") {
                        links.add(&n.id, "device", "stores", "");
                    }
                }
                "agent" | "graph" | "flow" | "chat" => {
                    if let Some(id) = pick("model", "default") {
                        links.add(&n.id, &id, "asks", "");
                    }
                }
                _ => {}
            }
        }
        out
    }
}

/// The views of a `build`, written as it nests them.
struct Views<'p, 'a, 's> {
    project: &'p Project<'a>,
    node: &'p Node<'a>,
    scope: &'p Scope,
    /// A view kept in a name before it is used: `header = Row(...)`.
    locals: HashMap<&'s str, &'s Expr>,
    out: &'p mut String,
}

impl<'s> Views<'_, '_, 's> {
    fn block(&mut self, stmts: &'s [Stmt], slot: &str, depth: usize) {
        for (i, s) in stmts.iter().enumerate() {
            match s {
                Stmt::Assign(a) => {
                    if let ExprKind::Name(n) = &a.target.kind {
                        self.locals.insert(n, &a.value);
                    }
                }
                Stmt::Return { value: Some(e), .. } => self.expr(e, slot, depth),
                Stmt::Expr(e) if i + 1 == stmts.len() => self.expr(e, slot, depth),
                Stmt::If(x) => self.either(x, slot, depth),
                Stmt::Match(x) => self.arms(x, slot, depth),
                _ => {}
            }
        }
    }

    fn either(&mut self, x: &'s If, slot: &str, depth: usize) {
        x.branches.iter().map(|(_, b)| b).chain(&x.otherwise).for_each(|b| self.block(&b.stmts, slot, depth));
    }

    fn arms(&mut self, x: &'s Match, slot: &str, depth: usize) {
        for a in &x.arms {
            match &a.body {
                ArmBody::Expr(e) => self.expr(e, slot, depth),
                ArmBody::Block(b) => self.block(&b.stmts, slot, depth),
            }
        }
    }

    fn line(&mut self, name: &str, slot: &str, rest: &str, text: Option<&str>, depth: usize) {
        let slot = if slot.is_empty() || slot == "children" || slot == "child" { String::new() } else { format!(" slot={}", word(slot)) };
        let text = text.map(|t| format!(" {}", quoted(t))).unwrap_or_default();
        let _ = writeln!(self.out, "{}view {}{slot}{rest}{text}", "  ".repeat(depth - 1), word(name));
    }

    fn expr(&mut self, e: &'s Expr, slot: &str, depth: usize) {
        // shortcut: a build nested deeper than 40 views is cut there, raise it when a real screen reaches it
        if depth > 40 {
            return;
        }
        match &e.kind {
            ExprKind::Call { callee: c, args, .. } => {
                let (name, element) = match &c.kind {
                    ExprKind::Name(n) => (n.clone(), n.starts_with(char::is_uppercase) || args.iter().any(|a| a.name.is_some())),
                    // `ListView.builder(...)`; `items.map(...)` only leads to the views of its lambda
                    ExprKind::Member { object, name, .. } => match &object.kind {
                        ExprKind::Name(o) if o.starts_with(char::is_uppercase) => (format!("{o}.{}", name.name), true),
                        _ => (String::new(), false),
                    },
                    _ => (String::new(), false),
                };
                if !element {
                    args.iter().for_each(|a| self.expr(&a.value, slot, depth));
                    return;
                }
                let own = self.project.find(&name, &self.node.group).map(|i| &self.project.nodes[i]);
                if own.is_some_and(|n| is_data(&n.kind)) {
                    return;
                }
                let mut rest = String::new();
                if let Some(n) = own {
                    let _ = write!(rest, " node={}", word(&n.id));
                }
                // what it does when it is used: the screens it opens and the methods it calls
                let (mut on, mut opens, mut calls) = (Vec::new(), BTreeSet::new(), BTreeSet::new());
                let (mut text, mut look) = (None, Vec::new());
                for a in args {
                    let arg = a.name.as_ref().map(|n| n.name.as_str()).unwrap_or("");
                    let event = is_event(arg);
                    if event {
                        on.push(arg);
                    }
                    if event || ADDRESSES.contains(&arg) {
                        let (p, n, scope) = (self.project, self.node, self.scope);
                        if ADDRESSES.contains(&arg) {
                            opens.extend(p.at_address(&a.value).map(|i| p.nodes[i].id.clone()));
                        }
                        walk_expr(&a.value, &mut |x| {
                            for r in p.refs(n, x, scope) {
                                let to = &p.nodes[r.node];
                                match r.member {
                                    _ if r.opens => _ = opens.insert(to.id.clone()),
                                    Some(m) => _ = calls.insert(format!("{}.{m}", to.id)),
                                    None => {}
                                }
                            }
                            // `onClick = () => enter()`: a method of the view itself
                            if let Some(c) = callee(x)
                                && let Body::Members(ms) = &n.decl.body
                                && ms.iter().any(|m| matches!(m, Member::Method(d) if d.name.name == c))
                            {
                                calls.insert(format!("{}.{c}", n.id));
                            }
                        });
                    } else {
                        let own = if text.is_none() && TEXTS.contains(&arg) { self.text_of(&a.value, arg) } else { None };
                        if own.is_some() {
                            text = own;
                        } else if SEEN.contains(&arg) {
                            self.look(arg, &a.value, &mut look, 0);
                        }
                    }
                }
                // a piece that paints itself: the first colour of its `paint`
                if let Some(Body::Members(ms)) = own.map(|n| &n.decl.body)
                    && let Some(paint) = ms.iter().find_map(|m| if let Member::Method(x) = m { (x.name.name == "paint").then_some(x) } else { None })
                {
                    let mut ink = None;
                    walk_decl(paint, &mut |x| {
                        if ink.is_none() && callee(x) == Some("Color") {
                            ink = self.value(x, 0);
                        }
                    });
                    look.extend(ink.map(|v| ("color".to_string(), v)));
                }
                for (key, all) in [("on", on.join(",")), ("opens", join(&opens)), ("calls", join(&calls))] {
                    if !all.is_empty() {
                        let _ = write!(rest, " {key}={}", word(&all));
                    }
                }
                if !look.is_empty() {
                    let all: Vec<String> = look.iter().map(|(k, v)| format!("{k}:{v}")).collect();
                    let _ = write!(rest, " look={}", word(&all.join(";")));
                }
                let before = self.out.len();
                self.line(&name, slot, &rest, text.as_deref(), depth);
                let own_line = self.out.len();
                for a in args {
                    let arg = a.name.as_ref().map(|n| n.name.as_str()).unwrap_or("");
                    if !is_event(arg) && !LOOKS.contains(&arg) {
                        self.expr(&a.value, arg, depth + 1);
                    }
                }
                // `EdgeInsets.all(8)`, `Colors.of(context)`: a value, not a view
                if self.out.len() == own_line && text.is_none() && (is_value(&name) || (name.contains('.') && rest.is_empty())) {
                    self.out.truncate(before);
                }
            }
            ExprKind::List(items) => {
                for x in items {
                    match literal(x).and_then(|v| v.as_str().map(|s| s.trim().to_string())) {
                        Some(t) if !t.is_empty() => self.line("text", slot, "", Some(&t), depth),
                        Some(_) => {}
                        None => self.expr(x, slot, depth),
                    }
                }
            }
            ExprKind::Lambda(l) => match &l.body {
                LambdaBody::Expr(x) => self.expr(x, slot, depth),
                LambdaBody::Block(b) => self.block(&b.stmts, slot, depth),
            },
            ExprKind::Name(n) => {
                // taken out while it is drawn: `x = wrap(x)` does not turn on itself
                if let Some(x) = self.locals.remove(n.as_str()) {
                    self.expr(x, slot, depth);
                    self.locals.insert(n, x);
                }
            }
            ExprKind::Ternary { then, otherwise, .. } => {
                self.expr(then, slot, depth);
                self.expr(otherwise, slot, depth);
            }
            ExprKind::Member { object, .. } => self.expr(object, slot, depth),
            ExprKind::Spread(x) | ExprKind::NonNull(x) | ExprKind::Cast { expr: x, .. } | ExprKind::ListIf { value: x, .. } => self.expr(x, slot, depth),
            ExprKind::Binary { op: BinaryOp::Coalesce, left, right } => {
                self.expr(left, slot, depth);
                self.expr(right, slot, depth);
            }
            ExprKind::If(x) => self.either(x, slot, depth),
            ExprKind::Match(x) => self.arms(x, slot, depth),
            _ => {}
        }
    }

    /// The text an argument shows: a text as written (`${todo.title}` as `{todo.title}`), or the value it reads.
    fn text_of(&self, e: &Expr, arg: &str) -> Option<String> {
        match &e.kind {
            ExprKind::Str(pieces) => {
                let t: String = pieces
                    .iter()
                    .map(|p| match p {
                        StrPiece::Text(t) => t.clone(),
                        StrPiece::Interp(x) => format!("{{{}}}", self.source(x)),
                    })
                    .collect();
                (!t.trim().is_empty()).then(|| cut(&t, 160))
            }
            // `"characters.list.title".tr()`: the app's own text, the key when it has none
            ExprKind::Call { callee: c, .. } => match &c.kind {
                ExprKind::Member { object, name, .. } if name.name == "tr" => {
                    let key = self.text_of(object, arg)?;
                    let mut at = self.project.texts.get(key.split('.').next()?);
                    for k in key.split('.').skip(1) {
                        at = at.and_then(|v| v.get(k));
                    }
                    Some(at.and_then(|v| v.as_str()).map_or(key.clone(), |t| cut(t, 160)))
                }
                _ => None,
            },
            ExprKind::Name(n) if (arg.is_empty() || arg == "children") && !self.locals.contains_key(n.as_str()) && !n.starts_with(char::is_uppercase) => {
                Some(format!("{{{n}}}"))
            }
            ExprKind::Member { .. } | ExprKind::Index { .. } if arg.is_empty() || arg == "children" => Some(format!("{{{}}}", self.source(e))),
            ExprKind::Ternary { then, otherwise, .. } if arg.is_empty() || arg == "children" => {
                self.text_of(then, arg).or_else(|| self.text_of(otherwise, arg))
            }
            _ => None,
        }
    }

    /// How an argument is seen, as `name:value` pairs: a value under the argument's name, and what a value is made of
    /// (`TextStyle(fontSize = 36)`) under its own (`fontSize:36`). What only the running app knows is left out.
    fn look(&self, key: &str, e: &Expr, out: &mut Vec<(String, String)>, depth: usize) {
        // a constant that names itself, or a value made of too many, ends here
        if depth > 8 || out.len() > 24 {
            return;
        }
        if let Some(v) = self.value(e, depth) {
            if !out.iter().any(|(k, _)| k == key) {
                out.push((key.to_string(), v));
            }
            return;
        }
        match &e.kind {
            ExprKind::Name(_) | ExprKind::Member { .. } => {
                if let Some(x) = self.constant(e) {
                    self.look(key, x, out, depth + 1);
                }
            }
            ExprKind::List(items) => {
                // one shadow says there is one; the colours of a gradient are a value
                items.first().into_iter().for_each(|x| self.look(key, x, out, depth + 1));
            }
            ExprKind::Object(all) => all.iter().filter_map(pair).for_each(|(k, v)| self.look(k, v, out, depth + 1)),
            ExprKind::Ternary { then, .. } => self.look(key, then, out, depth + 1),
            ExprKind::NonNull(x) | ExprKind::Cast { expr: x, .. } => self.look(key, x, out, depth + 1),
            ExprKind::Call { callee: c, args, .. } => {
                let name = match &c.kind {
                    ExprKind::Name(n) => n.as_str(),
                    ExprKind::Member { object, name, .. } => {
                        // `textTheme.titleLarge.copyWith(color = ...)`: the style it starts from too
                        if name.name == "copyWith" {
                            self.look(key, object, out, depth + 1);
                        }
                        match (&object.kind, name.name.as_str()) {
                            (ExprKind::Name(o), _) if o == "Border" => "Border",
                            (ExprKind::Name(o), "dark") if o == "ThemeData" || o == "ColorScheme" => "dark",
                            _ => "",
                        }
                    }
                    _ => "",
                };
                match name {
                    "OutlineInputBorder" | "UnderlineInputBorder" | "StadiumBorder" | "CircleBorder" => out.push((key.into(), name.into())),
                    "dark" => out.push(("brightness".into(), "dark".into())),
                    _ => {}
                }
                // the parts of these are told from the view's own colour and width
                let of = match name {
                    "Border" | "BorderSide" | "OutlineInputBorder" => "border",
                    "BoxShadow" => "shadow",
                    "AppBarTheme" | "AppBarThemeData" => "appBar",
                    _ => "",
                };
                for a in args {
                    let own = a.name.as_ref().map(|n| n.name.as_str());
                    match own {
                        None => self.look(key, &a.value, out, depth + 1),
                        // the styles of what is around a text are not the text's; the colours of a gradient are it
                        Some(x) if is_event(x) || (x.ends_with("Style") && x != "textStyle") || (x.ends_with("Theme") && x != "appBarTheme") => {}
                        Some("colors") => self.look("gradient", &a.value, out, depth + 1),
                        Some(x) if of.is_empty() || x.starts_with(of) => self.look(x, &a.value, out, depth + 1),
                        Some("side") => self.look("border", &a.value, out, depth + 1),
                        Some(x) => {
                            let part = format!("{of}{}{}", x[..1].to_uppercase(), &x[1..]);
                            self.look(&part, &a.value, out, depth + 1);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// What a name written once stands for: a view's local, or a field of a module (`AppColors.lime`).
    fn constant(&self, e: &Expr) -> Option<&Expr> {
        match &e.kind {
            ExprKind::Name(n) => self.locals.get(n.as_str()).copied(),
            ExprKind::Member { object, name, .. } => {
                let ExprKind::Name(o) = &object.kind else { return None };
                let i = self.project.find(o, &self.node.group)?;
                let decl = self.project.nodes[i].decl;
                let Body::Members(ms) = &decl.body else { return None };
                ms.iter().find_map(|m| if let Member::Field(f) = m { f.default.as_ref().filter(|_| f.name.name == name.name) } else { None })
            }
            _ => None,
        }
    }

    /// A value a reader can draw: a number, a text, a colour (`#A3F400`), the sides of a margin, a name of a set
    /// (`Colors.indigo` → `indigo`), or what the view was given (`{size}`).
    fn value(&self, e: &Expr, depth: usize) -> Option<String> {
        if depth > 8 {
            return None;
        }
        let inner = |x: &Expr| self.value(x, depth + 1);
        let clean = |t: String| cut(&t.replace([';', '\n'], " "), 80);
        match &e.kind {
            // by what they hold, never by their place: a constant may be of another file
            ExprKind::Number(n) => Some(n.text.clone()),
            ExprKind::Bool(b) => Some(b.to_string()),
            ExprKind::Unary { op: UnaryOp::Neg, expr } if matches!(expr.kind, ExprKind::Number(_)) => Some(format!("-{}", inner(expr)?)),
            ExprKind::Str(all) if depth > 0 && all.iter().any(|p| matches!(p, StrPiece::Interp(_))) => None,
            ExprKind::Str(_) => self.text_of(e, "").map(clean),
            ExprKind::SelfField(n) => Some(format!("{{{n}}}")),
            ExprKind::Name(n) => match self.locals.get(n.as_str()) {
                Some(x) => inner(x),
                None => (self.scope.contains_key(n) && !n.starts_with(char::is_uppercase)).then(|| format!("{{{n}}}")),
            },
            ExprKind::NonNull(x) => inner(x),
            ExprKind::Index { object, index } => Some(inner(object)? + &inner(index)?),
            ExprKind::List(all) if !all.is_empty() => all.iter().map(inner).collect::<Option<Vec<_>>>().map(|v| v.join(",")),
            ExprKind::Member { object, name, .. } => {
                if let Some(x) = self.constant(e) {
                    return inner(x);
                }
                if let Some(shade) = name.name.strip_prefix("shade") {
                    return Some(inner(object)? + shade);
                }
                // `Colors.indigo`, `Theme.of(context).colorScheme.primary`; never a value of the app's data
                let mut root = object;
                loop {
                    root = match &root.kind {
                        ExprKind::Member { object, .. } | ExprKind::Index { object, .. } | ExprKind::NonNull(object) => object,
                        ExprKind::Call { callee, .. } => callee,
                        ExprKind::Name(n) if n.starts_with(char::is_uppercase) => return Some(name.name.clone()),
                        _ => return None,
                    }
                }
            }
            ExprKind::Call { callee: c, args, .. } => {
                let (of, name) = match &c.kind {
                    ExprKind::Name(n) => ("", n.as_str()),
                    ExprKind::Member { object, name, .. } => (if let ExprKind::Name(o) = &object.kind { o.as_str() } else { "" }, name.name.as_str()),
                    _ => return None,
                };
                let at = |i: usize| args.iter().filter(|a| a.name.is_none()).nth(i).and_then(|a| inner(&a.value));
                let named = |n: &str| args.iter().find(|a| a.name.as_ref().is_some_and(|x| x.name == n)).and_then(|a| inner(&a.value));
                let side = |n: &[&str]| n.iter().find_map(|n| named(n)).unwrap_or_else(|| "0".into());
                match (of, name) {
                    ("", "Color") => hex(&at(0)?),
                    ("Color", "fromARGB") => Some(format!("rgba({},{},{},{:.2})", at(1)?, at(2)?, at(3)?, at(0)?.parse::<f64>().ok()? / 255.0)),
                    ("Color", "fromRGBO") => Some(format!("rgba({},{},{},{})", at(0)?, at(1)?, at(2)?, at(3)?)),
                    ("EdgeInsets" | "BorderRadius" | "Radius", "all" | "circular") => at(0),
                    ("EdgeInsets", "symmetric") => Some(format!("{} {}", side(&["vertical"]), side(&["horizontal"]))),
                    ("EdgeInsets", "only") => Some(format!("{} {} {} {}", side(&["top"]), side(&["right"]), side(&["bottom"]), side(&["left"]))),
                    ("EdgeInsets", "fromLTRB") => Some(format!("{} {} {} {}", at(1)?, at(2)?, at(3)?, at(0)?)),
                    ("Size", "fromHeight") => at(0),
                    // the same colour, seen through: `Colors.black.withOpacity(0.5)`
                    (_, "withOpacity") => {
                        let ExprKind::Member { object, .. } = &c.kind else { return None };
                        Some(format!("{}/{}", inner(object)?, at(0)?))
                    }
                    (_, "withValues") => {
                        let ExprKind::Member { object, .. } = &c.kind else { return None };
                        Some(format!("{}/{}", inner(object)?, named("alpha")?))
                    }
                    (_, "tr") => self.text_of(e, "").map(clean),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn source(&self, e: &Expr) -> String {
        short(self.node.src.text.get(e.span.start..e.span.end).unwrap_or_default())
    }
}

/// `onTap`, `onPressed`: what a view does when it is used.
fn is_event(arg: &str) -> bool {
    arg.strip_prefix("on").is_some_and(|r| r.starts_with(char::is_uppercase))
}

/// `EdgeInsets.all`, `Theme.of`: a value written where a view goes, never one.
fn is_value(name: &str) -> bool {
    let of = name.split('.').next().unwrap_or_default();
    matches!(of, "EdgeInsets" | "BorderRadius" | "Radius" | "Border" | "Theme" | "ThemeData" | "ColorScheme" | "Color" | "Colors" | "Size" | "Duration")
}

/// `0xFFA3F400` as the web writes it: `#A3F400`, with its transparency at the end when it has one.
fn hex(number: &str) -> Option<String> {
    let digits = number.strip_prefix("0x").or(number.strip_prefix("0X"))?.replace('_', "");
    let ok = digits.len() == 8 && digits.bytes().all(|b| b.is_ascii_hexdigit());
    ok.then(|| format!("#{}{}", &digits[2..], if digits[..2].eq_ignore_ascii_case("ff") { "" } else { &digits[..2] }))
}

/// A pair of an object by its key: `{ widget: MainShell }`.
fn pair(e: &ObjEntry) -> Option<(&str, &Expr)> {
    let ObjEntry::Pair { key, value } = e else { return None };
    match key {
        ObjKey::Ident(n) => Some((&n.name, value)),
        ObjKey::Str(n) => Some((n, value)),
    }
}

/// The kinds that hold data and do nothing: a link to one says what is carried.
fn is_data(kind: &str) -> bool {
    matches!(kind, "model" | "entity" | "event" | "statemodel" | "form" | "state")
}

/// What a connection of the configuration is, for the shape it is drawn with.
fn system_kind(connection: &str) -> &'static str {
    match connection {
        "Http" => "api",
        "WebSocket" | "WebSocketServer" => "socket",
        "Kafka" => "queue",
        "Redis" => "cache",
        "Storage" => "storage",
        "Ollama" | "OpenAI" | "OpenAi" | "Anthropic" | "GoogleAI" | "VertexAI" | "FirebaseAI" | "Embeddings" => "model",
        _ => "database",
    }
}

/// The server of a connection (`https://api.example.com`): never a user, a password, a path nor a query.
fn address(args: Option<&[Arg]>) -> Option<String> {
    let arg = args?.iter().find(|a| a.name.as_ref().is_some_and(|n| n.name == "baseUrl"))?;
    // `env("API_URL", "http://localhost:8000")`: its default
    let text = match call_args(&arg.value) {
        Some(inner) => inner.get(1).and_then(|a| literal(&a.value)),
        None => literal(&arg.value),
    };
    let text = text?.as_str()?.to_string();
    let (scheme, rest) = text.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next()?.rsplit('@').next()?;
    (!host.is_empty()).then(|| format!("{scheme}://{host}"))
}

fn has_flag(d: &Decl, decorator: &str, name: &str) -> bool {
    d.decorators.iter().filter(|x| x.name == decorator).flat_map(|x| x.args.iter().flatten()).any(|a| {
        a.name.as_ref().is_some_and(|n| n.name == name) && matches!(a.value.kind, ExprKind::Bool(true))
    })
}

fn scope_add(scope: &mut Scope, name: &str, ty: Option<&Type>) {
    scope.insert(name.to_string(), ty.map(|t| type_text(Some(t)).trim_end_matches('?').to_string()).unwrap_or_default());
}

/// Every name a type is made of: `Result<Error, Task[]>` → Result, Error, Task.
fn type_names<'t>(t: &'t Type, out: &mut Vec<&'t str>) {
    match &t.kind {
        TypeKind::Named { name, args } => {
            out.push(name);
            args.iter().for_each(|a| type_names(a, out));
        }
        TypeKind::List(x) | TypeKind::Nullable(x) => type_names(x, out),
        TypeKind::Map(k, v) => {
            type_names(k, out);
            type_names(v, out);
        }
        TypeKind::Union(all) => all.iter().for_each(|x| type_names(x, out)),
        TypeKind::Func { params, ret } => {
            params.iter().filter_map(|p| p.ty.as_ref()).for_each(|x| type_names(x, out));
            type_names(ret, out);
        }
        _ => {}
    }
}

fn join(all: &BTreeSet<String>) -> String {
    all.iter().cloned().collect::<Vec<_>>().join(",")
}

/// One line of at most 60 letters.
fn short(text: &str) -> String {
    cut(text, 60)
}

/// One line of at most `max` letters.
fn cut(text: &str, max: usize) -> String {
    let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match one.char_indices().nth(max) {
        Some((at, _)) => format!("{}…", &one[..at]),
        None => one,
    }
}

/// A word as it is, or between quotes when it has a space, a quote or an `=`.
fn word(text: &str) -> String {
    let plain = !text.is_empty() && !text.contains(|c: char| c.is_whitespace() || c == '"' || c == '=' || c == '\\');
    if plain { text.to_string() } else { quoted(text) }
}

/// A text between quotes, escaped as in JSON, so it is always one line.
fn quoted(text: &str) -> String {
    serde_json::Value::String(text.to_string()).to_string()
}

/// Writes the diagram next to the card when it changed.
pub fn write(root: &Path, manifest: &Manifest, dialect: &Dialect) -> std::io::Result<()> {
    let text = diagram(root, manifest, dialect);
    let path = root.join(DIAGRAM_FILE);
    if std::fs::read_to_string(&path).ok().as_deref() == Some(text.as_str()) {
        return Ok(());
    }
    std::fs::create_dir_all(path.parent().expect("file in a folder"))?;
    std::fs::write(path, text)
}
