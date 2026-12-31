//! Emitter: walks the AST, resolves names (locals, implicit `this`, constructors, shortcuts,
//! auto-imports) and renders every construct with the active dialect's templates.
//!
//! Nothing here knows a target language: TypeScript, Dart or any other target is described by its
//! dialect files. This file only decides *what* to render and passes the values to the templates.

use crate::analysis;
use nuclear_diag::{Code, Diagnostic, Span, codes};
use nuclear_dialect::Dialect;
use nuclear_dialect::library;
use nuclear_dialect::model::{FunctionShortcut, ImportShortcut, Kind, SuperCall, closest};
use nuclear_dialect::template::{Ctx, Template, Value};
use nuclear_syntax::DocComment;
use nuclear_syntax::ast::*;
use nuclear_syntax::token::{Comment, NumberKind};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Path of the project file that holds the dialect's Result runtime (project mode).
pub(crate) const RESULT_PATH: &str = "nuclear/result";
/// The monitor's runtime in a project built with `--monitor` (spec 015).
pub(crate) const MONITOR_PATH: &str = "nuclear/monitor";

// precedence of rendered expressions (higher binds tighter)
const P_LAMBDA: u8 = 0;
const P_TERNARY: u8 = 1;
/// 2^53 − 1: the largest whole number every target's `int` holds exactly (TypeScript's numbers are doubles).
const MAX_EXACT_INT: u64 = 9_007_199_254_740_991;
const P_UNARY: u8 = 14;
const P_POSTFIX: u8 = 16;
const P_PRIMARY: u8 = 17;

/// What a top-level declaration turned out to be.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum DeclKind {
    Function,
    Class,
    Interface,
    Enum,
    Kind(String),
    /// `PORTS = {...}` at the top of a file, never assigned again: the other files of a project see it.
    Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NumKind {
    Int,
    Double,
    /// The exact numbers (ADR-lang-0015): never mixed with another kind without a conversion (N0119).
    BigInt,
    BigDouble,
}

impl NumKind {
    fn is_big(self) -> bool {
        matches!(self, NumKind::BigInt | NumKind::BigDouble)
    }

    /// The Nuclear name of the type, which also prefixes its `[syntax]` and `[operators]` keys (`bigdouble_add`).
    fn name(self) -> &'static str {
        match self {
            NumKind::Int => "int",
            NumKind::Double => "double",
            NumKind::BigInt => "bigint",
            NumKind::BigDouble => "bigdouble",
        }
    }
}

/// An exact number, or a list or a map of them (`bigdouble?`, `bigint[]`).
fn holds_exact(t: &Type) -> bool {
    match &strip_nullable(t.clone()).kind {
        TypeKind::List(x) | TypeKind::Map(_, x) => holds_exact(x),
        _ => num_kind_of(&strip_nullable(t.clone())).is_some_and(|k| k.is_big()),
    }
}

fn num_kind_of(t: &Type) -> Option<NumKind> {
    match &t.kind {
        TypeKind::Named { name, .. } if name == "int" => Some(NumKind::Int),
        TypeKind::Named { name, .. } if name == "double" => Some(NumKind::Double),
        TypeKind::Named { name, .. } if name == "bigint" => Some(NumKind::BigInt),
        TypeKind::Named { name, .. } if name == "bigdouble" => Some(NumKind::BigDouble),
        _ => None,
    }
}

/// A number literal, alone or with its sign (`5`, `-0.1`): it takes the exact type of the place it is in.
fn number_literal(e: &Expr) -> Option<&nuclear_syntax::token::Number> {
    match &e.kind {
        ExprKind::Number(n) => Some(n),
        ExprKind::Unary { op: UnaryOp::Neg, expr } => match &expr.kind {
            ExprKind::Number(n) => Some(n),
            _ => None,
        },
        _ => None,
    }
}

/// The types of the language a name can be (`x: string`).
const PRIMITIVES: &[&str] =
    &["string", "int", "double", "number", "boolean", "bool", "dynamic", "any", "void", "bigint", "bigdouble"];

/// The classes of the language and its library a name can be, besides the primitives.
const NUCLEAR_TYPES: &[&str] = &[
    "Set", "Bytes", "DateTime", "Duration", "Regex", "Match", "Error", "Result", "Object", "Future", "Stream",
];

/// What other code needs to know about a top-level declaration.
#[derive(Debug, Clone)]
pub(crate) struct DeclInfo {
    pub(crate) kind: DeclKind,
    /// Parameters when called (function) or constructed (module).
    params: Vec<Param>,
    methods: HashMap<String, Vec<Param>>,
    /// Fields, methods and constructor parameters (modules).
    members: HashSet<String>,
    /// Names of the bases and clause types (`: Animal`, `with Flyer`, `on String`).
    bases: Vec<String>,
    /// Its type parameters (`Box<T>`, `first<T>(...)`).
    generics: Vec<String>,
    /// Return type and async flag (functions).
    sig: Sig,
    /// Return type and async flag of each method (modules).
    method_sigs: HashMap<String, Sig>,
    /// Types of the fields and constructor parameters (modules).
    field_types: HashMap<String, Type>,
    /// The first field with each decorator (`primary` → `id`), for `fields_decor` of a type.
    field_decor: HashMap<String, String>,
    /// The declaration's decorators as templates read them (`decor.entity.arg`), for `tinfo.decor` of a type.
    decor: Value,
    /// Alias methods (`list() = ListTasks.exec`) → (module, method): their signature is the target's.
    aliases: HashMap<String, (String, String)>,
    /// An enum whose items have values (`low("Low")`): its text is the value, else the item's name.
    valued: bool,
}

impl DeclInfo {
    /// A constant of a file: only its name is known to the other files.
    fn value(ty: Option<Type>) -> Self {
        DeclInfo {
            kind: DeclKind::Value,
            params: Vec::new(),
            methods: HashMap::new(),
            members: HashSet::new(),
            bases: Vec::new(),
            generics: Vec::new(),
            sig: Sig { ret: ty, ..Sig::default() },
            method_sigs: HashMap::new(),
            field_types: HashMap::new(),
            field_decor: HashMap::new(),
            decor: Value::Map(BTreeMap::new()),
            aliases: HashMap::new(),
            valued: false,
        }
    }
}

/// The constants of a file: a name assigned once at its top level (`PORTS = {...}`, `NAME: string = "x"`).
pub(crate) fn file_values(f: &File) -> Vec<(String, &Assign)> {
    let stmts: Vec<Stmt> = f.items.iter().filter_map(|i| if let Item::Stmt(s) = i { Some(s.clone()) } else { None }).collect();
    let mut reassigned = analysis::reassigned_after(&stmts);
    reassigned.extend(analysis::assigned_in_functions(f));
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in &f.items {
        if let Item::Stmt(Stmt::Assign(a)) = item
            && a.op == AssignOp::Set
            && let ExprKind::Name(n) = &a.target.kind
            && !reassigned.contains(n)
            && seen.insert(n.clone())
        {
            out.push((n.clone(), a));
        }
    }
    out
}

/// The names the top-level statements of a file assign.
fn file_names(stmts: &[Stmt]) -> HashSet<String> {
    stmts
        .iter()
        .filter_map(|s| match s {
            Stmt::Assign(a) => match &a.target.kind {
                ExprKind::Name(n) => Some(n.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// What a call returns: its declared return type and whether it is async.
#[derive(Debug, Clone, Default)]
pub(crate) struct Sig {
    ret: Option<Type>,
    is_async: bool,
    /// A body written in Nuclear that awaits nothing and yields nothing, with no decorator (one can make the target's
    /// method async): `~` on it is N0224 when its returned value (`tail`) is not a call that may give a Future either.
    sync: bool,
    /// The call its last line returns, if any: `Unknown` when it cannot be followed.
    tail: Option<TailCall>,
    /// A `static` method: called on the module itself.
    is_static: bool,
}

/// The call a body returns as its last line, to know whether what it returns can be awaited.
#[derive(Debug, Clone)]
pub(crate) enum TailCall {
    /// `helper(x)`: a function, or a method of the same module.
    Name(String),
    /// `registry.register(x)`: a method of a field or a constructor parameter.
    Member(String, String),
    /// `Users().find(id)`, `Users.find(id)`, `inject<Users>().find(id)`: a method of a module (an alias, expanded).
    Of(String, String),
    Unknown,
}

/// What a body's last line returns, when it is a call that could give a Future.
fn tail_call(e: &Expr) -> Option<TailCall> {
    match &e.kind {
        ExprKind::Call { callee, .. } => Some(match &callee.kind {
            ExprKind::Name(n) if is_pascal(n) => return None,
            ExprKind::Name(n) => TailCall::Name(n.clone()),
            ExprKind::Member { object, name, .. } => match &object.kind {
                ExprKind::Name(o) if is_pascal(o) => TailCall::Of(o.clone(), name.name.clone()),
                ExprKind::Name(o) => TailCall::Member(o.clone(), name.name.clone()),
                ExprKind::This => TailCall::Name(name.name.clone()),
                ExprKind::Call { callee, type_args, .. } => match (&callee.kind, type_args.as_slice()) {
                    (ExprKind::Name(m), []) if is_pascal(m) => TailCall::Of(m.clone(), name.name.clone()),
                    (ExprKind::Name(_), [Type { kind: TypeKind::Named { name: m, .. }, .. }]) => TailCall::Of(m.clone(), name.name.clone()),
                    _ => TailCall::Unknown,
                },
                _ => TailCall::Unknown,
            },
            _ => TailCall::Unknown,
        }),
        ExprKind::Str(_) | ExprKind::Number(_) | ExprKind::Bool(_) | ExprKind::Null | ExprKind::Name(_) => None,
        ExprKind::Binary { .. } | ExprKind::List(_) | ExprKind::Object(_) | ExprKind::Lambda(_) => None,
        _ => Some(TailCall::Unknown),
    }
}

/// A value of type Result<E, T>: what is known about the error E and the value T.
#[derive(Debug, Clone, Default)]
struct ResInfo {
    ok: Option<Type>,
    err: Option<Type>,
}

/// The function (or lambda) whose body is being emitted, as Result propagation sees it.
#[derive(Debug, Clone, Default)]
struct FnCtx {
    /// It returns Result<_, E>: errors propagate to it. The inner option is E, when it is written.
    result: Option<Option<Type>>,
    /// Its last line returns a Result as it is (it returns Result, or its type is not written).
    keep_tail: bool,
    /// Its return type is written and is not `void`: an assignment as its last line returns what it assigned.
    typed_return: bool,
    /// Its return type, when it is an exact number (a literal returned is written as one: `0` → `0n`) or a `double`
    /// (an `int` returned is converted).
    num_ret: Option<Type>,
    /// Its return type, when it is a function: a lambda returned takes its parameters' types from it.
    fn_ret: Option<Type>,
}

/// One arm of a match on a Result: `Ok(user) ->`, `Err(e) ->` or `_ ->`.
struct ResultArm<'m> {
    /// Some(true) = Ok, Some(false) = Err, None = `_`
    ok: Option<bool>,
    bind: Option<String>,
    body: &'m ArmBody,
    span: Span,
}

/// A block lambda being emitted: the variables outside it that it assigns.
#[derive(Default)]
struct Closure {
    /// The index of its own frame: a variable of a frame below it is outside.
    base: usize,
    /// Variables of the functions around it.
    outer: Vec<String>,
    /// Variables of the file.
    globals: Vec<String>,
}

/// How the last statement of a block is used.
enum Tail {
    None,
    /// `return <last>`
    Return,
    /// `<target> = <last>` (an if/match used as the value of an assignment)
    Assign(String),
}

/// One function body being emitted.
#[derive(Default)]
struct Frame {
    /// The optional parameters (`name?: string`): they may be null, though their type does not say it.
    optional: HashSet<String>,
    /// source name → emitted name
    vars: HashMap<String, String>,
    mutable: HashSet<String>,
    /// Variables of blocks that already ended: using them is error N0105.
    gone: HashSet<String>,
    /// Known types of the variables (parameters, typed or constructed values): source name → type.
    types: HashMap<String, Type>,
}

/// The module whose members are being emitted.
#[derive(Clone)]
struct ModCtx {
    /// Source name of the module.
    name: String,
    members: HashSet<String>,
    ctor_params: HashSet<String>,
    /// The default value of each constructor parameter that has one, written in the target (`param_access` gets it
    /// as `default`, so a kind whose parameters are read from an object can fill the missing ones).
    ctor_defaults: HashMap<String, String>,
    param_access: Option<Template>,
    /// It extends something declared outside this file, whose members are unknown.
    open: bool,
    /// The members only a base class declares (not the module itself): a plain name assigned to one warns (N0118).
    inherited: HashSet<String>,
}

/// What a file of a project knows about the other files (`project::build`).
#[derive(Default)]
pub(crate) struct ProjectCtx {
    pub name: String,
    /// `app(version, description)` of the manifest, for the generated manifest's template (`app.version`).
    pub version: String,
    pub description: String,
    /// `app(title)`: the app's name as people read it (empty: the name).
    pub title: String,
    /// `dependencies(...)` of the manifest: name, version and, for a folder on disk, its absolute path.
    pub dependencies: Vec<(String, String, Option<String>)>,
    /// `testEnv(...)` of the manifest: name and value.
    pub test_env: Vec<(String, String)>,
    /// The sections of settings of the manifest (`[project.manifest.options]`): section → name, value and kind.
    pub options: BTreeMap<String, Vec<(String, String, String)>>,
    /// The values of the environment a client is built for (`Manifest::env`): name and value.
    pub env: Vec<(String, String)>,
    /// Source name → declaration of a file of the project.
    pub decls: HashMap<String, ExtDecl>,
    /// Names declared by the dialect's project files (`[project.files]`) → their path.
    pub generated: HashMap<String, String>,
    /// Folders of `[project.outputs]` (test, integration_test): what they declare is only seen inside them.
    pub isolated: Vec<String>,
    /// The plugins `config.nuc` enables (with the ones they require). `None`: the project has no manifest of
    /// plugins, so nothing is checked.
    pub plugins: Option<HashSet<String>>,
    /// Built with `--monitor`: each function and method gets the dialect's `monitor_body` (spec 015).
    pub monitor: bool,
    /// `[project] lazy_imports`: imports only function bodies use go into the block that uses them.
    pub lazy_imports: bool,
    /// Target name → Nuclear name of the names a dialect renamed (`get_user` → `getUser`): the monitor's labels.
    pub source_names: HashMap<String, String>,
    /// `[project] sources` and `[project.outputs]`: where each file goes (for relative imports).
    pub sources: String,
    pub outputs: Vec<(String, String)>,
    /// The files of the enabled plugins' Nuclear source (ADR-platform-0017), by path → the `[plugin] values` of their
    /// package, which the kind templates of their declarations read as `package.<key>`.
    pub package_values: HashMap<String, BTreeMap<String, String>>,
}

impl ProjectCtx {
    /// The output path of a source path, without extension: `components/x` → `src/components/x`.
    pub fn out_stem(&self, path: &str) -> String {
        for (from, to) in &self.outputs {
            if let Some(rest) = path.strip_prefix(&format!("{from}/")) {
                return format!("{to}/{rest}");
            }
        }
        if self.sources.is_empty() { path.to_string() } else { format!("{}/{path}", self.sources) }
    }

    /// The import path from the output file `from_out` (with extension or not) to the source path `to`:
    /// `./data/task`, `../src/components/tasks/task` (TypeScript's relative imports).
    pub fn relative(&self, from_out: &str, to: &str) -> String {
        relative_path(from_out, &self.out_stem(to))
    }

    /// Can the file `from` use what the file `path` declares? Not when `path` is in an isolated folder
    /// (a test) and `from` is not in the same one.
    pub fn visible(&self, path: &str, from: &str) -> bool {
        match self.isolated.iter().find(|f| path.starts_with(&format!("{f}/"))) {
            Some(f) => from.starts_with(&format!("{f}/")),
            None => true,
        }
    }
}

/// The precedence of what a template wrote for a member or a call: a postfix expression, unless it has a space
/// outside its brackets and texts (`xs.length === 0`, `len(xs) == 0`), which an operator around it must parenthesize
/// (`not xs.isEmpty` → `!(xs.length === 0)`).
fn written_prec(text: &str) -> u8 {
    let (mut depth, mut quote) = (0i32, None::<char>);
    let mut prev = '\0';
    // `new X(...)` is a member expression's left side as it is
    for c in text.strip_prefix("new ").unwrap_or(text).chars() {
        match quote {
            Some(q) => {
                if c == q && prev != '\\' {
                    quote = None;
                }
            }
            None => match c {
                '\'' | '"' | '`' => quote = Some(c),
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                ' ' | '\n' if depth == 0 => return P_TERNARY + 1,
                _ => {}
            },
        }
        prev = c;
    }
    P_POSTFIX
}

/// `src/a/b/x` → `src/a/c/y` gives `../c/y`; a path in the same folder or below starts with `./`.
pub(crate) fn relative_path(from_file: &str, to: &str) -> String {
    let from: Vec<&str> = from_file.split('/').collect();
    let from_dir = &from[..from.len().saturating_sub(1)];
    let to: Vec<&str> = to.split('/').collect();
    let common = from_dir.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let ups = from_dir.len() - common;
    let rest = to[common..].join("/");
    if ups == 0 { format!("./{rest}") } else { format!("{}{rest}", "../".repeat(ups)) }
}

#[derive(Debug, Clone)]
pub(crate) struct ExtDecl {
    pub out_name: String,
    /// Path of its file in the project, without extension (`components/users/data/user_repository`).
    pub path: String,
    pub info: DeclInfo,
}

/// A top-level declaration as the dialect's project files see it.
#[derive(Debug, Clone)]
pub(crate) struct DeclSummary {
    pub name: String,
    pub kind: Option<String>,
    pub decor: Value,
    /// Constructor parameters: name, type.
    pub params: Value,
    /// Fields: name, type, tinfo, optional, default.
    pub fields: Value,
    /// Methods: name, decor, deco_args, params_list, param_groups, ret_info.
    pub methods: Value,
    /// Type parameters of the declaration: name.
    pub generics: Value,
}

pub struct Emitter<'a> {
    d: &'a Dialect,
    project: Option<&'a ProjectCtx>,
    /// The plugins of a file built alone (`transpile_with_plugins`); a project's come from its `config.nuc`.
    plugins: HashSet<String>,
    /// `lazy_imports` of a file built alone (`transpile_alone`); a project's comes from its `nuclear.toml`.
    pub lazy_alone: bool,
    /// This file's path in the project, without extension.
    file_path: String,
    /// Names written in this file (project mode: the files to import).
    used_names: HashSet<String>,
    /// Names this file declares as a local or a parameter, and names it reads that no local holds: a name only
    /// ever local is not a declaration of another file.
    local_names: HashSet<String>,
    free_names: HashSet<String>,
    member_only: HashSet<String>,
    /// How many chains after a `?.` are being written around this one: each names its receiver's value (`_v3`).
    chains: usize,
    /// The arguments of a member of an exact number that take its type (`big.compareTo(5)`): their literals are exact.
    exact_args: Option<NumKind>,
    /// The values of the map literal being written, where a map of exact numbers goes (`<string, bigdouble>`).
    exact_values: Option<NumKind>,
    /// The exact fields of the class being constructed (`Price(amount = 1.5)`): a named argument's literal takes the
    /// field's type, as for a parameter.
    ctor_exact_fields: HashMap<String, Type>,
    /// The fields of the declaration a kind writes the callee next to (`CharactersStateBuilder` of `CharactersState`):
    /// a lambda given for a field's name takes the field's type as its parameter's (`full = (items) => ...`).
    callee_field_lambdas: HashMap<String, Type>,
    /// The parameters of the next call that take a `double`, when the callee is a constructor or a function of the
    /// type definitions: by name, and by place.
    callee_doubles: (HashSet<String>, Vec<bool>),
    /// The exact type of the field whose decorators are read (`@min(0.5) price: bigdouble`): a number literal given as
    /// a decorator's argument takes it.
    decor_exact: Option<NumKind>,
    /// The names declared inside each loop being written (its variables, its locals): a lambda made there that uses
    /// them gets them bound where the target binds a closure late (Python's `bound_param`).
    loop_names: Vec<HashSet<String>>,
    /// The lines that give a parameter its default list or map when it was not passed (`default_init`), for the
    /// function being written.
    default_inits: Vec<String>,
    /// The call being written goes to a kind that takes its named arguments as one object (`takes_props`).
    callee_takes_props: bool,
    /// The variables of the file the function being written assigns (Python's `global`).
    global_names: Vec<String>,
    /// Where the helpers written into a file built alone start in its source (`helpers.rs`).
    pub(crate) helpers_from: Option<usize>,
    /// The free names the file, its imports and the project do not define: one that is a helper of the language
    /// brings it (`helpers.rs`).
    pub(crate) undefined: BTreeSet<String>,
    /// The parameters of a lambda whose value is being typed (`static_type` of `xs.map((x) => ...)`), innermost last.
    hint_types: std::cell::RefCell<Vec<(String, Type)>>,
    /// The block lambdas being emitted, innermost last.
    closures: Vec<Closure>,
    /// Kind of the declarations without a kind word (`[project] kinds` of this file's folder).
    default_kind: Option<String>,
    /// Kinds declared in this file (their `file_header` is written once).
    kinds_used: BTreeSet<String>,
    /// Objects provided to the declaration being written (`@provider([...])`, a kind's `provide`):
    /// name → how it is read.
    provided: HashMap<String, Template>,
    /// The local a provided name's read needs (`context` in Flutter): N0228 where it is missing.
    provided_needs: HashMap<String, String>,
    /// Decorators already checked against `[decorators.args]` (by position), so each is reported once.
    checked_decorators: HashSet<usize>,
    /// The kind being written.
    cur_kind: Option<&'a Kind>,
    /// Name of the module being written, as emitted.
    owner: String,
    /// The code names Result, Ok or Err (project mode: import the runtime file).
    result_import: bool,
    /// Decorators of the module being written, for the templates of its members (`owner_decor`).
    owner_decor: Value,
    /// Names written by kinds next to their declaration (`[kinds.x] declares`).
    extra_decls: Vec<String>,
    /// Data of the last method written (`methods` of kinds and project files).
    last_method: Option<Value>,
    /// Type parameters of the declaration being written (`T` of `Page<T>`): `tinfo.generic`.
    type_params: Vec<String>,
    /// Every generic parameter named so far in the file (`T` of `pick<T>()`): never an unknown class (N0220).
    generic_names: HashSet<String>,
    pub(crate) summaries: Vec<DeclSummary>,
    pub diags: Vec<Diagnostic>,
    /// Line map of the last `file`: (output line, source offset), both from 1 and 0.
    pub marks: Vec<(u32, usize)>,
    decls: HashMap<String, DeclInfo>,
    /// Decorators already checked against the platform's (N0309), so each is reported once.
    checked_platform: HashSet<usize>,
    /// Classes of the type definitions known to read themselves from JSON (`reads_json`).
    json_classes: HashMap<String, bool>,
    /// source name → emitted name of declarations (kinds may rename: `controller Users` → `UsersController`)
    decl_names: HashMap<String, String>,
    imported: HashSet<String>,
    /// The names that are a whole module in this file: the alias of a `use` (`np` of `use numpy as np`) and the name
    /// a `use` without names gives its module. Their members are the module's own, never Nuclear's library.
    modules: HashSet<String>,
    /// A `use` brings a whole module or file: its names are unknown, so N0106 is not reported.
    open_imports: bool,
    /// Constructor parameters of the module being written that are members of its base.
    inherited_params: HashSet<String>,
    /// Inherited constructor parameters written as super parameters (`super.name`).
    super_params: HashSet<String>,
    /// How the object of the cascade being written is rendered (`ExprKind::CascadeSelf`).
    cascade_self: Vec<String>,
    frames: Vec<Frame>,
    module: Option<ModCtx>,
    kind_syntax: Option<&'a BTreeMap<String, Template>>,
    /// names referenced but not declared: candidates for auto-imports
    refs: BTreeSet<String>,
    /// How many times a local named like a `[names] written` name was written.
    local_writes: HashMap<String, usize>,
    missing_reported: HashSet<String>,
    comments: Vec<Comment>,
    next_comment: usize,
    /// Result, Ok and Err of the base language (false when this file declares its own).
    result_builtin: bool,
    /// The file uses Result: the dialect's `result_runtime` is written after the imports.
    uses_result: bool,
    /// A body of the file is measured by the monitor: it imports `NuclearMonitor`.
    uses_monitor: bool,
    /// The source text, to read a member's name as written (naming may have renamed it: `trim_start`).
    source: String,
    /// The next Member rendered is the callee of a call that is not a library call: no property rewrite.
    callee_member: bool,
    /// The type being written is a cast's (`x as T`): not checked against the known classes (N0220).
    in_cast: bool,
    /// The list being written is a `[options] slot_lists` argument's (`children`); `slot_item`: the item is its `if`.
    slot_list: bool,
    slot_item: bool,
    /// The expression being rendered is the target of an assignment (`m[k] = v` stays an index).
    assign_target: bool,
    /// Nullable fields of the module a null check narrowed here (`if id != null`): a target whose checker does
    /// not narrow a field (`[options] narrow_fields = false`) reads them with `non_null`.
    narrowed_fields: HashSet<String>,
    /// The locals a null check proved not null in the branch being written (`if user != null`): a `!` on one is
    /// needless (N0121).
    proven_locals: HashSet<String>,
    /// The conditions already said not to be a boolean (N0123): an expression may be written more than once.
    not_boolean: HashSet<(usize, usize)>,
    /// The `~` of the function being written, once it waited: the screen's context used after it is N0229.
    gap: Option<Span>,
    /// The operand of a `not` being written (`not xs.isEmpty`), and the one a library property wrote with its `not`
    /// form (`xs.isNotEmpty`), so the `not` itself is not written again.
    negate: Option<Span>,
    negated_at: Option<Span>,
    /// Helpers of `[library.*]` members the file uses (`base.member` → text), written once after the imports.
    helpers: BTreeMap<String, String>,
    /// Lazy imports (`[project] lazy_imports` and `[syntax] local_import`, ADR-lang-0012): each block of a function
    /// body is written between marker lines, so `place_lazy_imports` knows which block uses which imported name.
    lazy: Lazy,
    /// Types for the untyped parameters of the next lambda (the element type of a library receiver).
    lambda_hints: Vec<Type>,
    /// The declaration (a function with a body, a lambda) whose parameters `params` writes next.
    body_of_params: Option<Span>,
    /// What the next lambda must give, when the parameter it is given for says it (`f: (x: T) => double`).
    lambda_ret: Option<Type>,
    /// How deep the next literal holds `any` (`any_level`), and the level of the literal being written.
    any_literal: u8,
    any_here: u8,
    /// The same for the lambdas of a list given for a parameter that is a list of functions.
    item_hints: Vec<Type>,
    /// The next lambda writes the types of its hints.
    typed_hints: bool,
    /// The type parameters the call being written fixes, for the lambdas among its arguments.
    callee_bound: HashMap<String, Type>,
    /// Functions and lambdas being emitted (innermost last).
    fn_ctx: Vec<FnCtx>,
    /// Lines that run before the current statement: the Results it unwraps.
    pending: Vec<String>,
    /// > 0 inside a branch that may not run: a Result there cannot be unwrapped before the statement.
    hoist_blocked: u32,
    /// Local functions that lambdas with a block became (options.hoist_block_lambdas), for the statement.
    hoisted: Vec<String>,
    lambda_count: usize,
    /// The parameter names of the lambda being written, without types (`names` of `lambda`/`lambda_expr`).
    lambda_names: String,
    /// options.doc_inside: the doc comment of the declaration being written, for its template's `doc`.
    inner_doc: Option<String>,
    /// The summary of the last doc comment read (`doc_text` of the next method in `methods`).
    doc_summary: Option<String>,
    /// `@param name text` of the doc comment of the method being written: its parameter's `doc_literal`
    doc_params: Vec<(String, String)>,
    /// The words of the generated declarations, once written (imports only what the code writes).
    written_words: Option<HashSet<String>>,
    /// Name → the disabled plugin it belongs to (built on first use); names already reported.
    plugin_names: Option<HashMap<String, String>>,
    plugin_reported: HashSet<String>,
    /// Fields the next constructor sets (options.init_fields): (name, value).
    ctor_inits: Vec<(String, String)>,
    /// The next expression keeps its Result instead of unwrapping it.
    keep_next: bool,
    /// Name for the next temporary Result (`user = find()` → `userResult`).
    temp_hint: Option<String>,
    /// The next lambda is a callback of .ok()/.error() that returns a Result.
    next_lambda_result: bool,
    /// Emitted name of a Result variable → its value and error types, rendered (templates such as
    /// `result_value` may need them: `(r as Right<E, T>).value` where a dialect writes the cast).
    result_types: HashMap<String, (String, String)>,
    /// The same types as Nuclear writes them: the type of the name an arm binds (`Err(e)`: `e` is the Result's E).
    result_infos: HashMap<String, ResInfo>,
    /// Offset where each source line starts (`[call_site]` writes the line of a call).
    line_starts: Vec<usize>,
    /// Kind of the declaration being written (`[call_site]`).
    kind_name: String,
    /// Functions and methods being written, innermost last (`[call_site]`; lambdas keep their method).
    fn_names: Vec<String>,
}

/// Declared return type of a function or method, and whether it is async (`~name` or a `~call` inside).
fn sig_of(d: &Decl) -> Sig {
    let (awaits, body, last) = match &d.body {
        Body::Block(b) => (analysis::awaits_block(&b.stmts), !analysis::yields_block(&b.stmts), b.stmts.last()),
        Body::Expr(e) => (analysis::awaits_expr(e), true, None),
        _ => (false, false, None),
    };
    let tail = match (&d.body, last) {
        (_, _) if d.ret.as_ref().is_some_and(is_void) => None,
        (Body::Expr(e), _) | (_, Some(Stmt::Expr(e))) => tail_call(e),
        (_, Some(Stmt::Return { value: Some(e), .. })) => tail_call(e),
        (_, Some(Stmt::If(_) | Stmt::Match(_) | Stmt::Try(_))) => Some(TailCall::Unknown),
        _ => None,
    };
    let is_async = d.is_async || awaits;
    let is_static = d.words.iter().any(|w| w.name == "static");
    Sig { ret: d.ret.clone(), is_async, sync: body && !is_async && d.decorators.is_empty(), tail, is_static }
}

fn is_void(t: &Type) -> bool {
    matches!(&t.kind, TypeKind::Named { name, args } if name == "void" && args.is_empty())
}

/// `@nestjs/common` → `common`, `fs/promises` → `promises`, `material_ui` → `materialUi`.
fn default_name(path: &str) -> String {
    let last = path.rsplit(['/', ':']).next().unwrap_or(path);
    let mut out = String::new();
    let mut upper = false;
    for c in last.chars() {
        if c.is_alphanumeric() {
            if upper {
                out.extend(c.to_uppercase());
                upper = false;
            } else {
                out.push(c);
            }
        } else if !out.is_empty() {
            upper = true;
        }
    }
    out
}

/// The placeholder of a library template's argument `i` while the template is rendered (private-use characters).
fn arg_marker(i: usize) -> String {
    format!("\u{E010}{i}\u{E011}")
}

/// Puts each argument where the template rendered its marker, parenthesized when it is not atomic and the template
/// puts it next to an operator (`{{recv}} * {{arg0}}`, `{{arg0}} / 1000`).
fn fill_args(mut text: String, args: &[String], precs: &[u8]) -> String {
    for (i, (arg, prec)) in args.iter().zip(precs).enumerate() {
        let marker = arg_marker(i);
        if !text.contains(&marker) {
            continue;
        }
        let operand = if *prec < P_POSTFIX && !between_delimiters(&text, &marker) { format!("({arg})") } else { arg.clone() };
        text = text.replace(&marker, &operand);
    }
    text
}

/// Every occurrence of `marker` in `text` stands alone between delimiters (a call's argument, an index, an item, the
/// whole text): an operand of an operator, a receiver or a callee needs its parentheses.
fn between_delimiters(text: &str, marker: &str) -> bool {
    text.match_indices(marker).all(|(at, _)| {
        let before = text[..at].trim_end().chars().last();
        let after = text[at + marker.len()..].trim_start().chars().next();
        matches!(before, None | Some('(' | '[' | ',' | '{' | ':')) && matches!(after, None | Some(')' | ']' | ',' | '}' | ':'))
    })
}

/// Text with no spaces outside brackets and quotes behaves like a primary expression.
fn is_atomic(text: &str) -> bool {
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for c in text.chars() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                }
            }
            None => match c {
                '\'' | '"' | '`' => quote = Some(c),
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                c if c.is_whitespace() && depth == 0 => return false,
                _ => {}
            },
        }
    }
    true
}

/// Emitted name of a declaration.
fn out_name_for_summary(src: &str, names: &HashMap<String, String>) -> String {
    names.get(src).cloned().unwrap_or_else(|| src.to_string())
}

/// `word` appears in `text` as a whole identifier.
fn contains_word(text: &str, word: &str) -> bool {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(word).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + word.len()..].chars().next();
        !before.is_some_and(ident) && !after.is_some_and(ident)
    })
}

fn indent_lines(text: &str, indent: &str) -> String {
    text.split('\n')
        .map(|l| if l.is_empty() { String::new() } else { format!("{indent}{l}") })
        .collect::<Vec<_>>()
        .join("\n")
}

impl<'a> Emitter<'a> {
    pub fn new(d: &'a Dialect, comments: Vec<Comment>) -> Self {
        Emitter {
            d,
            project: None,
            plugins: HashSet::new(),
            lazy_alone: false,
            file_path: String::new(),
            used_names: HashSet::new(),
            local_names: HashSet::new(),
            free_names: HashSet::new(),
            member_only: HashSet::new(),
            chains: 0,
            exact_args: None,
            exact_values: None,
            ctor_exact_fields: HashMap::new(),
            callee_field_lambdas: HashMap::new(),
            callee_doubles: (HashSet::new(), Vec::new()),
            decor_exact: None,
            loop_names: Vec::new(),
            default_inits: Vec::new(),
            callee_takes_props: false,
            global_names: Vec::new(),
            helpers_from: None,
            undefined: BTreeSet::new(),
            hint_types: std::cell::RefCell::new(Vec::new()),
            closures: Vec::new(),
            default_kind: None,
            kinds_used: BTreeSet::new(),
            provided: HashMap::new(),
            provided_needs: HashMap::new(),
            checked_decorators: HashSet::new(),
            cur_kind: None,
            owner: String::new(),
            result_import: false,
            owner_decor: Value::Map(BTreeMap::new()),
            extra_decls: Vec::new(),
            last_method: None,
            type_params: Vec::new(),
            generic_names: HashSet::new(),
            summaries: Vec::new(),
            diags: Vec::new(),
            marks: Vec::new(),
            decls: HashMap::new(),
            json_classes: HashMap::new(),
            checked_platform: HashSet::new(),
            decl_names: HashMap::new(),
            imported: HashSet::new(),
            modules: HashSet::new(),
            open_imports: false,
            inherited_params: HashSet::new(),
            super_params: HashSet::new(),
            cascade_self: Vec::new(),
            frames: Vec::new(),
            module: None,
            kind_syntax: None,
            refs: BTreeSet::new(),
            local_writes: HashMap::new(),
            missing_reported: HashSet::new(),
            comments: comments.into_iter().filter(|c| c.own_line).collect(),
            next_comment: 0,
            result_builtin: true,
            uses_result: false,
            uses_monitor: false,
            source: String::new(),
            in_cast: false,
            callee_member: false,
            slot_list: false,
            slot_item: false,
            assign_target: false,
            narrowed_fields: HashSet::new(),
            not_boolean: HashSet::new(),
            proven_locals: HashSet::new(),
            gap: None,
            negate: None,
            negated_at: None,
            helpers: BTreeMap::new(),
            lazy: Lazy::default(),
            lambda_hints: Vec::new(),
            body_of_params: None,
            lambda_ret: None,
            any_literal: 0,
            any_here: 0,
            item_hints: Vec::new(),
            typed_hints: false,
            callee_bound: HashMap::new(),
            fn_ctx: Vec::new(),
            line_starts: vec![0],
            kind_name: String::new(),
            fn_names: Vec::new(),
            pending: Vec::new(),
            hoist_blocked: 0,
            hoisted: Vec::new(),
            lambda_count: 0,
            lambda_names: String::new(),
            inner_doc: None,
            doc_summary: None,
            doc_params: Vec::new(),
            written_words: None,
            plugin_names: None,
            plugin_reported: HashSet::new(),
            ctor_inits: Vec::new(),
            keep_next: false,
            temp_hint: None,
            next_lambda_result: false,
            result_types: HashMap::new(),
            result_infos: HashMap::new(),
        }
    }

    /// Project mode: the other files of the project, this file's path, the names it uses and the kind of
    /// its declarations without a kind word.
    pub(crate) fn in_project(
        mut self,
        project: &'a ProjectCtx,
        file_path: &str,
        used_names: HashSet<String>,
        default_kind: Option<String>,
    ) -> Self {
        self.project = Some(project);
        self.file_path = file_path.to_string();
        self.used_names = used_names;
        self.default_kind = default_kind;
        self
    }

    /// The source text: `[call_site]` writes the line of each call.
    pub(crate) fn with_plugins(mut self, plugins: &[String]) -> Self {
        self.plugins = plugins.iter().cloned().collect();
        self
    }

    pub(crate) fn with_source(mut self, src: &str) -> Self {
        self.line_starts = std::iter::once(0).chain(src.match_indices('\n').map(|(i, _)| i + 1)).collect();
        self.source = src.to_string();
        self
    }

    /// Only the first pass (`collect`): what other files of a project need to know about this one.
    pub(crate) fn declarations(&mut self, f: &File) -> Vec<(String, String, DeclInfo)> {
        self.collect(f);
        let mut out = Vec::new();
        for item in &f.items {
            if let Item::Decl(d) = item
                && let Some(o) = self.decl_names.get(&d.name.name)
                && let Some(info) = self.decls.get(o)
            {
                out.push((d.name.name.clone(), o.clone(), info.clone()));
            }
        }
        for extra in &self.extra_decls {
            if let Some(info) = self.decls.get(extra) {
                out.push((extra.clone(), extra.clone(), info.clone()));
            }
        }
        // the constants of the file: everything is exported, a value as a function
        for (name, a) in file_values(f) {
            if !self.decl_names.contains_key(&name) {
                let out_name = self.escape_value(&name);
                // its type travels with it: the declared one, else the one of its value
                let ty = a.ty.clone().or_else(|| self.static_type(&a.value));
                out.push((name, out_name, DeclInfo::value(ty)));
            }
        }
        out
    }

    /// Component of this file: the folder under `[architecture] scope` (`components/users/...` → `users`).
    fn component(&self) -> String {
        let Some(scope) = &self.d.architecture.scope else { return String::new() };
        let prefix = format!("{scope}/");
        self.file_path.strip_prefix(&prefix).and_then(|r| r.split('/').next()).unwrap_or_default().to_string()
    }

    pub(crate) fn uses_result(&self) -> bool {
        self.uses_result
    }

    pub(crate) fn uses_monitor(&self) -> bool {
        self.uses_monitor
    }

    /// `body` of a function or method, measured when the project is built with `--monitor`: the dialect's
    /// `monitor_body` around it, with its label and its place in the `.nuc` as constants. A generator, an empty body
    /// or a dialect without the templates is left as it is.
    fn monitored(&mut self, body: String, label: &str, span: Span, is_async: bool, generator: bool) -> String {
        let on = self.project.is_some_and(|p| p.monitor)
            && !generator
            && !body.trim().is_empty()
            && self.has("monitor_body")
            && self.has("monitor_runtime");
        if !on {
            return body;
        }
        self.uses_monitor = true;
        let line = self.line_starts.partition_point(|&s| s <= span.start);
        // the label is the Nuclear name, whatever the dialect renamed (`ChatService.get_user` → `ChatService.getUser`)
        let names = &self.project.map(|p| &p.source_names);
        let label: Vec<&str> =
            label.split('.').map(|w| names.and_then(|n| n.get(w)).map_or(w, String::as_str)).collect();
        let ctx = Ctx::new()
            .set("body", body)
            .set("label", label.join("."))
            .set("path", format!("{}.nuc", self.file_path))
            .set("line", line.to_string())
            .flag("async", is_async);
        self.tpl("monitor_body", ctx, span).trim_end().to_string()
    }

    fn error(&mut self, code: Code, span: Span, msg: impl Into<String>) {
        self.diags.push(Diagnostic::error(code, span, msg));
    }

    // ---------- templates ----------

    fn find_template(&self, key: &str) -> Option<&'a Template> {
        if let Some(t) = self.kind_syntax.and_then(|m| m.get(key)) {
            return Some(t);
        }
        self.d.syntax(key)
    }

    fn has(&self, key: &str) -> bool {
        self.find_template(key).is_some()
    }

    fn tpl(&mut self, key: &str, ctx: Ctx, span: Span) -> String {
        // `[syntax] key = { template, helper }`: the helper is written once per file that uses the template
        if let Some(h) = self.d.syntax_helpers.get(key) {
            self.helpers.entry(format!("syntax.{key}")).or_insert_with(|| h.render(&Value::Map(BTreeMap::new())));
        }
        match self.find_template(key) {
            Some(t) => t.render(&ctx.into_value()),
            None => {
                if self.missing_reported.insert(key.to_string()) {
                    let chain = self.d.chain.join(" → ");
                    self.error(
                        codes::MISSING_TEMPLATE,
                        span,
                        format!("dialect '{}' ({chain}) has no [syntax] template '{key}'", self.d.name),
                    );
                }
                String::new()
            }
        }
    }

    fn plain(&mut self, key: &str, span: Span) -> String {
        self.tpl(key, Ctx::new(), span)
    }

    fn type_tpl(&mut self, key: &str, ctx: Ctx, span: Span) -> Option<String> {
        match self.d.types.get(key) {
            Some(e) => Some(e.value.render(&ctx.into_value())),
            None => {
                if self.missing_reported.insert(format!("types.{key}")) {
                    self.error(
                        codes::MISSING_TEMPLATE,
                        span,
                        format!("dialect '{}' has no [types] template '{key}'", self.d.name),
                    );
                }
                None
            }
        }
    }

    fn operator(&self, key: &str) -> Option<&'a Template> {
        self.d.operators.get(key).map(|e| &e.value)
    }

    // ---------- comments ----------

    fn comments_before(&mut self, pos: usize) -> String {
        let mut lines = Vec::new();
        while self.next_comment < self.comments.len() && self.comments[self.next_comment].span.end <= pos {
            let c = self.comments[self.next_comment].clone();
            self.next_comment += 1;
            for line in c.text.split('\n') {
                let l = self.tpl("comment", Ctx::new().set("text", line), c.span);
                lines.push(l);
            }
        }
        lines.join("\n")
    }

    /// Comments above a declaration. The run of own-line comments that ends on the line right above it is
    /// its doc comment (base §2.3): with a `doc_comment` template it is written as a doc comment of the target.
    fn doc_before(&mut self, pos: usize) -> String {
        let (plain, code) = self.doc_parts(pos);
        attach(plain, code.unwrap_or_default())
    }

    /// Like doc_before, but with options.doc_inside the doc comment goes to the template (`doc`, Python's
    /// docstring) of the function, method or class that follows instead of above it.
    fn doc_into(&mut self, pos: usize) -> String {
        let (plain, code) = self.doc_parts(pos);
        if self.d.options.doc_inside {
            self.inner_doc = code.filter(|c| !c.is_empty());
            return plain;
        }
        attach(plain, code.unwrap_or_default())
    }

    /// (comments before the doc comment, the doc comment rendered with `doc_comment`).
    fn doc_parts(&mut self, pos: usize) -> (String, Option<String>) {
        self.doc_summary = None;
        self.doc_params.clear();
        let Some(tpl) = self.find_template("doc_comment") else { return (self.comments_before(pos), None) };
        let mut end = self.next_comment;
        while end < self.comments.len() && self.comments[end].span.end <= pos {
            end += 1;
        }
        let line = |p: usize| self.line_starts.partition_point(|&s| s <= p);
        let (mut first, mut want) = (end, line(pos));
        while first > self.next_comment {
            let c = &self.comments[first - 1];
            if !c.own_line || line(c.span.end) + 1 != want {
                break;
            }
            want = line(c.span.start);
            first -= 1;
        }
        if first == end {
            let gap = end > self.next_comment && line(self.comments[end - 1].span.end) + 1 < want;
            let mut plain = self.comments_before(pos);
            if gap {
                plain.push('\n'); // the blank line that says "not a doc comment" stays
            }
            return (plain, None);
        }
        let doc_line = line(self.comments[first].span.start);
        let gap = self.next_comment < first && line(self.comments[first - 1].span.end) + 1 < doc_line;
        let mut plain = self.comments_before(self.comments[first].span.start);
        if gap {
            plain.push('\n'); // keeps the blank line between a loose comment and the doc comment
        }
        let text: Vec<&str> = self.comments[first..end].iter().map(|c| c.text.as_str()).collect();
        let raw = text.join("\n");
        // a target that writes the comment inside a text (Python's docstring): its backslashes and its
        // closing quotes are the comment's own, and so is a quote that ends a line (`"""a "b""""` would close early)
        let doc = if self.d.options.doc_in_text {
            DocComment::parse(&quote_line_ends(&raw.replace('\\', "\\\\").replace("\"\"\"", "\\\"\\\"\\\"")))
        } else {
            DocComment::parse(&raw)
        };
        let deprecated = if self.d.options.doc_in_text { DocComment::parse(&raw).deprecated } else { doc.deprecated.clone() };
        // a target whose doc comments read `<...>` as markup (Dart): a type with angle brackets is written as code
        let mut doc = doc;
        if self.d.options.doc_code_angles {
            let texts = doc.summary.iter_mut().chain(doc.throws.iter_mut()).chain(doc.see.iter_mut()).chain(doc.returns.iter_mut());
            for t in texts.chain(doc.params.iter_mut().map(|p| &mut p.1)).chain(doc.other.iter_mut().map(|p| &mut p.1)) {
                *t = angles_as_code(t);
            }
        }
        self.doc_summary = Some(doc.summary.join(" ").trim().to_string()).filter(|s| !s.is_empty());
        self.doc_params = DocComment::parse(&raw).params.into_iter().map(|(n, t)| (n, t.replace('\n', " "))).collect();
        self.next_comment = end;
        let strs = |v: &[String]| Value::List(v.iter().map(|s| Value::str(s.as_str())).collect());
        let pairs = |v: &[(String, String)], a: &str, b: &str| {
            Value::List(v.iter().map(|(x, y)| Ctx::new().set(a, x.as_str()).set(b, y.as_str()).into_value()).collect())
        };
        let examples = doc
            .examples
            .iter()
            .map(|(caption, code)| {
                let lines: Vec<String> = code.lines().map(str::to_string).collect();
                Ctx::new().set("caption", caption.as_str()).value("lines", strs(&lines)).into_value()
            })
            .collect();
        let ctx = Ctx::new()
            .value("summary", strs(&doc.summary))
            .value("params", pairs(&doc.params, "name", "text"))
            .opt("returns", doc.returns.clone())
            .value("throws", strs(&doc.throws))
            .value("examples", Value::List(examples))
            .value("see", strs(&doc.see))
            .flag("deprecated", doc.deprecated.is_some())
            .opt("deprecated_text", doc.deprecated.clone())
            .opt("deprecated_literal", deprecated.map(|t| self.string(&[StrPiece::Text(t)])))
            .flag("one_line", doc.summary.len() == 1 && !doc.has_tags())
            .opt("since", doc.since.clone())
            .value("other", pairs(&doc.other, "tag", "text"))
            .flag("has_tags", doc.has_tags() && !doc.summary.is_empty());
        let code = tpl.render(&ctx.into_value()).trim_end().to_string();
        (plain, Some(code))
    }

    fn with_doc(&mut self, pos: usize, code: String) -> String {
        let c = self.doc_before(pos);
        attach(c, code)
    }

    // ---------- names ----------

    fn escape(&self, name: &str) -> String {
        if self.d.is_reserved(name) {
            if self.d.options.reserved_suffix { format!("{name}_") } else { format!("_{name}") }
        } else {
            name.to_string()
        }
    }

    fn lookup_local(&self, name: &str) -> Option<String> {
        self.frames.iter().rev().find_map(|f| f.vars.get(name).cloned())
    }

    /// A name of the program's own scope (a local, a lambda's parameter, a function or a constant of the file): also
    /// renamed when it would hide a function the dialect writes (`sorted = xs.sorted()` → `sorted_ = sorted(xs)`).
    fn escape_value(&self, name: &str) -> String {
        if self.d.is_shadowed(name) { format!("{name}_") } else { self.escape(name) }
    }

    /// A parameter of a function: renamed like a local (`list` → `list_` where it would hide a function the dialect
    /// writes), since in its body it is one; a named argument that passes it is renamed the same way (`args`).
    fn declare_param(&mut self, name: &str) -> String {
        let out = self.escape_value(name);
        self.declare_as(name, out)
    }

    /// A constructor's parameter: a field, so renamed only when it is a word of the target (it is the API).
    /// After `file`: whether the file reads `name` only as a local of its own or as a member (`b.machine`), never as
    /// the declaration of that name another file has.
    pub(crate) fn only_local(&self, name: &str) -> bool {
        let local = self.local_names.contains(name) || self.local_names.contains(&self.escape_value(name));
        (local && !self.free_names.contains(name)) || self.member_only.contains(name)
    }

    fn declare_ctor_param(&mut self, name: &str) -> String {
        let out = self.escape(name);
        self.declare_as(name, out)
    }

    fn declare_as(&mut self, name: &str, out: String) -> String {
        match self.lazy.open.first() {
            Some(&root) => _ = self.lazy.locals.entry(root).or_default().insert(out.clone()),
            None if self.lazy.on => self.lazy.params.push(out.clone()),
            None => {}
        }
        if let Some(f) = self.frames.last_mut() {
            f.vars.insert(name.to_string(), out.clone());
        }
        self.local_names.insert(out.clone());
        self.count_local_write(&out);
        out
    }

    /// `[syntax] renamed_params` rendered for the parameters `declare_param` renamed (`list` → `list_`), so the
    /// target can show them by their own names to whoever reads the signature (Python: a decorator); empty when none
    /// is renamed or the dialect has no such template.
    fn public_names(&mut self, key: &str, params: &[Param], span: Span) -> String {
        // only where the template that writes the function places it (a kind's own method template may not)
        let placed =
            self.find_template(key).is_some_and(|t| t.used_vars().into_iter().any(|v| v.name == "public_names"));
        if !placed || !self.has("renamed_params") {
            return String::new();
        }
        let renamed: Vec<Value> = params
            .iter()
            .filter(|p| self.d.is_shadowed(&p.name.name))
            .map(|p| Ctx::new().set("name", &p.name.name).set("local", self.escape_value(&p.name.name)).into_value())
            .collect();
        if renamed.is_empty() {
            return String::new();
        }
        self.tpl("renamed_params", Ctx::new().value("renamed", Value::List(renamed)), span)
    }

    fn declare_local(&mut self, name: &str) -> String {
        if let Some(names) = self.loop_names.last_mut() {
            names.insert(name.to_string());
        }
        let out = self.escape_value(name);
        // a function that has a local of an imported name never reads the import (Python: the name is local in all of it)
        if let Some(&root) = self.lazy.open.first() {
            self.lazy.locals.entry(root).or_default().insert(out.clone());
        }
        if let Some(f) = self.frames.last_mut() {
            f.vars.insert(name.to_string(), out.clone());
        }
        self.local_names.insert(out.clone());
        self.count_local_write(&out);
        out
    }

    /// A local named like a name the templates write (`log`, `max`): counted each time it is written, to know
    /// whether a template wrote the name too.
    fn count_local_write(&mut self, out: &str) {
        if self.d.written.contains(out) {
            *self.local_writes.entry(out.to_string()).or_default() += 1;
        }
    }

    fn is_member(&self, name: &str) -> bool {
        self.module.as_ref().is_some_and(|m| m.members.contains(name))
    }

    /// Access to a module member from inside the module.
    fn member_access(&mut self, name: &str, explicit: bool, span: Span) -> String {
        if let Some(m) = &self.module
            && m.ctor_params.contains(name)
            && let Some(t) = &m.param_access
        {
            return t.render(&Ctx::new().set("name", name).opt("default", m.ctor_defaults.get(name).cloned()).into_value());
        }
        if self.d.options.implicit_self && !explicit {
            return name.to_string();
        }
        self.tpl("self_member", Ctx::new().set("name", name), span)
    }

    fn known_symbol(&self, name: &str) -> bool {
        self.lookup_local(name).is_some()
            || self.is_member(name)
            || self.decl_names.contains_key(name)
            || self.decls.contains_key(name)
            || self.imported.contains(name)
            || self.d.globals.contains(name)
            || self.d.auto_imports.contains_key(name)
            || self.d.functions.contains_key(name)
            || self.project.is_some_and(|p| p.generated.contains_key(name))
            // a file built alone (a dialect's reference): the names its project files declare exist in every project
            || (self.project.is_none() && self.d.project.files.iter().any(|f| f.names.iter().any(|n| n == name)))
    }

    // ---------- file ----------

    pub fn file(&mut self, f: &File) -> String {
        self.collect(f);
        self.lazy.on = self.project.map_or(self.lazy_alone, |p| p.lazy_imports) && self.has("local_import");
        let mut top = Frame::default();
        let top_stmts: Vec<Stmt> =
            f.items.iter().filter_map(|i| if let Item::Stmt(s) = i { Some(s.clone()) } else { None }).collect();
        top.mutable = analysis::reassigned_after(&top_stmts);
        // a variable of the file a function assigns (`counter = counter + 1` in `bump()`) is mutable too
        let in_functions = analysis::assigned_in_functions(f);
        top.mutable.extend(file_names(&top_stmts).into_iter().filter(|n| in_functions.contains(n)));
        self.frames.push(top);

        let mut uses = Vec::new();
        // where a class reads its members without `this`, a member's name inside its class is the member: how many
        // classes wrote one named like a name of the definitions (the field `log` of a `Journal`)
        let mut own_words: HashMap<String, usize> = HashMap::new();
        let mut decl_out: Vec<(bool, String)> = Vec::new(); // (is_statement, code)
        let mut prelude: Vec<(bool, String)> = Vec::new();
        // top-level statements where the target runs them in main: (position in decl_out, code, span, the
        // variable it declares)
        let mut pending: Vec<(usize, String, Span, Option<String>)> = Vec::new();
        for item in &f.items {
            match item {
                Item::Use(u) => uses.push(u),
                Item::Decl(d) => {
                    // comments above a declaration are taken before its body can claim them
                    let pre = self.doc_into(d.span.start);
                    let code = self.top_decl(d);
                    if self.d.options.implicit_self
                        && let Some(info) = self.decls.get(&d.name.name)
                        && info.members.iter().any(|m| self.d.written.contains(m))
                    {
                        let free = free_code_words(&code);
                        for m in info.members.iter().filter(|m| self.d.written.contains(*m) && free.contains(*m)) {
                            *own_words.entry(m.clone()).or_default() += 1;
                        }
                    }
                    self.inner_doc = None;
                    // a helper written into the file (`helpers_from`) goes before the file's own code
                    if self.helpers_from.is_some_and(|from| d.span.start >= from) {
                        prelude.push((false, attach(pre, code)));
                    } else {
                        decl_out.push((false, attach(pre, mark(d.span.start, code))));
                    }
                }
                Item::Stmt(s) => {
                    let declared = match s {
                        Stmt::Assign(a) if a.op == AssignOp::Set => match &a.target.kind {
                            ExprKind::Name(n) if self.frames.last().is_some_and(|f| !f.vars.contains_key(n)) => {
                                Some(n.clone())
                            }
                            _ => None,
                        },
                        _ => None,
                    };
                    let pre = self.comments_before(s.span().start);
                    let code = self.with_pending(|e| e.stmt(s));
                    let code = attach(pre, mark(s.span().start, code));
                    if self.d.options.toplevel_main {
                        pending.push((decl_out.len(), code, s.span(), declared));
                    } else {
                        decl_out.push((true, code));
                    }
                }
            }
        }
        // a variable that a declaration of the file uses stays top-level (`g = 9.8` used by a function →
        // `final g = 9.8;`); every other statement runs in main, in order
        let used: HashSet<String> = decl_out.iter().flat_map(|(_, c)| code_words(c)).collect();
        let mut main_stmts: Vec<String> = Vec::new();
        let mut first_main_stmt = None;
        // in a project a constant of the file stays top-level too: another file may import it
        let values: HashSet<String> =
            if self.project.is_some() { file_values(f).into_iter().map(|(n, _)| n).collect() } else { HashSet::new() };
        for (at, code, span, declared) in pending.into_iter().rev() {
            if declared.is_some_and(|n| used.contains(&n) || values.contains(&n)) && !code.contains("await ") {
                decl_out.insert(at, (true, code));
            } else {
                first_main_stmt = Some(span);
                main_stmts.insert(0, code);
            }
        }
        if !main_stmts.is_empty() {
            let has_main = f.items.iter().any(|i| matches!(i, Item::Decl(d) if d.name.name == "main"));
            if has_main {
                self.error(
                    codes::STATEMENTS_AND_MAIN,
                    first_main_stmt.unwrap_or_default(),
                    "this statement would run in a second main(): move it into main()",
                );
            }
            decl_out.push((false, self.tpl("main", Ctx::new().set("body", main_stmts.join("\n")), Span::default())));
        }
        decl_out.splice(0..0, prelude);
        let trailing = self.comments_before(usize::MAX);
        // names the generated code contains: in a project, the files to import (aliases and templates
        // write names the source does not) and the Result runtime; in any file, the names of
        // `[names] written` that templates write (`Right`, `Left`)
        let mut written = HashSet::new();
        let mut free = HashSet::new();
        for (_, c) in &decl_out {
            written.extend(code_words(c));
            free.extend(free_code_words(c));
        }
        // the helpers of the library (`Callable`, `math`) need their imports too; their members (`xs.remove(x)`)
        // are members as well
        for h in self.helpers.values() {
            written.extend(code_words(h));
            free.extend(free_code_words(h));
        }
        // `platform.machine()`: only a member, never the `machine()` of another file (an extension's members are
        // still imported: they are what the templates write)
        self.member_only = written.difference(&free).cloned().collect();
        for w in &self.d.written {
            // a top-level name of the definitions (`pow` of dart:math) written only after a dot is a member of the
            // value (`big.pow(2)`), not that name; an extension's members (`context.goBack()`) are still imported
            let top_level = self.d.typedefs.get(w).is_some_and(|(_, d)| matches!(d.kind.as_str(), "function" | "variable" | "constant"));
            if top_level && self.member_only.contains(w) {
                continue;
            }
            // written only by the classes that have a member of that name: their member, nothing to import
            let texts = decl_out.iter().map(|(_, c)| c).chain(self.helpers.values());
            if top_level && own_words.get(w).is_some_and(|&own| own == texts.filter(|c| free_code_words(c).contains(w)).count()) {
                continue;
            }
            if written.contains(w) && !self.decl_names.contains_key(w) {
                // only the locals of that name wrote it: no template did, nothing to import
                if let Some(&locals) = self.local_writes.get(w) {
                    let texts = decl_out.iter().map(|(_, c)| c).chain(self.helpers.values());
                    let times: usize = texts.map(|c| code_word_list(c).iter().filter(|x| *x == w).count()).sum();
                    if times <= locals {
                        continue;
                    }
                }
                self.refs.insert(w.clone());
            }
        }
        if self.project.is_some() {
            self.result_import = self.uses_result && ["Result", "Ok", "Err"].iter().any(|w| written.contains(*w));
            self.used_names.extend(written.iter().cloned());
        }
        self.written_words = Some(written.clone());
        let imports = self.imports(&uses);
        let imports = if self.lazy.on { self.place_lazy_imports(imports, &mut decl_out) } else { imports };

        let mut out = String::new();
        if self.has("file_prelude") {
            out.push_str(self.plain("file_prelude", Span::default()).trim_end());
            let gap = if imports.is_empty() { self.d.options.toplevel_gap + 1 } else { 2 };
            out.push_str(&"\n".repeat(gap));
        }
        if !imports.is_empty() {
            out.push_str(&imports.join("\n"));
            out.push_str(&"\n".repeat(self.d.options.toplevel_gap + 1));
        }
        let file_stem = self.file_path.rsplit('/').next().unwrap_or_default().to_string();
        let project_name = self.project.map(|p| p.name.clone()).unwrap_or_default();
        for k in self.kinds_used.clone() {
            if let Some(h) = self.d.kinds.get(&k).and_then(|e| e.value.file_header.as_ref()) {
                let text = h.render(&Ctx::new().set("file", &file_stem).set("project", &project_name).into_value());
                if !text.trim().is_empty() {
                    out.push_str(text.trim_end());
                    out.push_str("\n\n");
                }
            }
        }
        // the dialect's own Result runtime; a target that uses a library (fpdart) has none
        if self.uses_result && self.project.is_none() && self.has("result_runtime") {
            let runtime = self.plain("result_runtime", Span::default());
            if !runtime.is_empty() {
                out.push_str(runtime.trim_end());
                out.push_str(&"\n".repeat(self.d.options.toplevel_gap + 1));
            }
        }
        // the helpers of the library members the file uses (`[library.*] helper`), once each
        // (two templates may share one helper: `eq_deep` and `not_eq_deep` write `_equals` once)
        let mut written_helpers = HashSet::new();
        for text in std::mem::take(&mut self.helpers).into_values() {
            if !text.trim().is_empty() && written_helpers.insert(text.trim().to_string()) {
                out.push_str(text.trim_end());
                out.push_str(&"\n".repeat(self.d.options.toplevel_gap + 1));
            }
        }
        let mut prev_stmt = None;
        for (is_stmt, code) in decl_out {
            if let Some(prev) = prev_stmt {
                let gap = "\n".repeat(self.d.options.toplevel_gap + 1);
                out.push_str(if prev && is_stmt { "\n" } else { &gap });
            }
            out.push_str(&code);
            prev_stmt = Some(is_stmt);
        }
        if !trailing.is_empty() {
            out.push_str("\n\n");
            out.push_str(&trailing);
        }
        let (code, marks) = unmark(&tidy(&out, self.d.options.toplevel_gap));
        self.marks = marks;
        code
    }

    /// First pass: every top-level name, so code can refer to declarations below it.
    fn collect(&mut self, f: &File) {
        // the type parameters of every declaration: a header's parameters name them before its body is written
        for item in &f.items {
            if let Item::Decl(d) = item {
                self.generic_names.extend(d.generics.iter().map(|g| g.name.clone()));
                if let Body::Members(members) = &d.body {
                    for m in members {
                        if let Member::Method(md) = m {
                            self.generic_names.extend(md.generics.iter().map(|g| g.name.clone()));
                        }
                    }
                }
            }
        }
        for item in &f.items {
            match item {
                Item::Use(u) => {
                    self.imported.extend(u.names.iter().map(|n| n.name.clone()));
                    if let Some(a) = &u.alias {
                        self.imported.insert(a.name.clone());
                        self.modules.insert(a.name.clone());
                    }
                    if u.names.is_empty() && u.alias.is_none() {
                        self.open_imports = true;
                        if let UsePath::Module(p) = &u.path {
                            self.imported.insert(default_name(p));
                            self.modules.insert(default_name(p));
                        }
                    }
                }
                Item::Decl(d) => {
                    let kind = self.classify(d);
                    let out_name = match &kind {
                        DeclKind::Kind(k) => match self.d.kinds.get(k).and_then(|e| e.value.rename.as_ref()) {
                            Some(r) => r.render(&Ctx::new().set("name", &d.name.name).into_value()),
                            None => d.name.name.clone(),
                        },
                        DeclKind::Function => self.escape_value(&d.name.name),
                        _ => d.name.name.clone(),
                    };
                    let mut methods = HashMap::new();
                    let mut method_sigs = HashMap::new();
                    let mut aliases = HashMap::new();
                    let mut field_types = HashMap::new();
                    let mut field_decor = HashMap::new();
                    let mut params = d.params.as_ref().map(|p| p.list.clone()).unwrap_or_default();
                    let mut member_names = HashSet::new();
                    if let Body::Members(members) = &d.body {
                        for m in members {
                            match m {
                                Member::Method(md) => {
                                    methods.insert(
                                        md.name.name.clone(),
                                        md.params.as_ref().map(|p| p.list.clone()).unwrap_or_default(),
                                    );
                                    let mut sig = sig_of(md);
                                    if let DeclKind::Kind(k) = &kind
                                        && let Some(e) = self.d.kinds.get(k)
                                    {
                                        sig.is_async |= e.value.async_methods;
                                        sig.sync &= !e.value.async_methods && !e.value.awaitable_methods;
                                    }
                                    if md.decorators.iter().any(|x| self.d.void_decorators.contains(&x.name)) {
                                        sig.ret = None;
                                    }
                                    // a getter is read as an attribute of its return type
                                    if md.words.iter().any(|w| w.name == "get")
                                        && let Some(t) = &sig.ret
                                    {
                                        field_types.insert(md.name.name.clone(), t.clone());
                                    }
                                    method_sigs.insert(md.name.name.clone(), sig);
                                    // a `get`/`set` pair shares its name
                                    let accessor = md.words.iter().any(|w| w.name == "get" || w.name == "set");
                                    if !member_names.insert(md.name.name.clone()) && !accessor {
                                        self.error(
                                            codes::DUPLICATE_DECL,
                                            md.name.span,
                                            format!("'{}' is declared twice in '{}'; each member is declared once", md.name.name, d.name.name),
                                        );
                                    }
                                    if let DeclKind::Kind(k) = &kind
                                        && let Some(kd) = self.d.kinds.get(k)
                                    {
                                        let ctx = Ctx::new().set("name", &md.name.name).into_value();
                                        member_names.extend(kd.value.method_members.iter().map(|t| t.render(&ctx)));
                                    }
                                    // `list() = ListTasks.exec`: resolved when its type is needed
                                    if md.ret.is_none()
                                        && md.params.as_ref().is_none_or(|p| p.list.is_empty())
                                        && let Body::Expr(Expr { kind: ExprKind::Member { object, name, optional: false }, .. }) = &md.body
                                        && let ExprKind::Name(m) = &object.kind
                                        && is_pascal(m)
                                    {
                                        aliases.insert(md.name.name.clone(), (m.clone(), name.name.clone()));
                                    }
                                }
                                Member::Field(f) => {
                                    if !member_names.insert(f.name.name.clone()) {
                                        self.error(
                                            codes::DUPLICATE_DECL,
                                            f.name.span,
                                            format!("'{}' is declared twice in '{}'; each member is declared once", f.name.name, d.name.name),
                                        );
                                    }
                                    if let Some(t) = &f.ty {
                                        // `nick?: string` holds a string or nothing
                                        let t = if f.optional && !matches!(t.kind, TypeKind::Nullable(_)) {
                                            Type { span: t.span, kind: TypeKind::Nullable(Box::new(t.clone())) }
                                        } else {
                                            t.clone()
                                        };
                                        field_types.insert(f.name.name.clone(), t);
                                    }
                                    for x in &f.decorators {
                                        field_decor.entry(x.name.clone()).or_insert_with(|| f.name.name.clone());
                                    }
                                }
                                Member::Ctor(c) => params = c.params.list.clone(),
                                Member::EnumItem(i) => {
                                    member_names.insert(i.name.name.clone());
                                }
                            }
                        }
                    }
                    // a dependency named like a method: Python's field hides the method, TypeScript and Dart refuse both
                    for p in &params {
                        if methods.contains_key(&p.name.name) {
                            self.error(
                                codes::DUPLICATE_DECL,
                                p.name.span,
                                format!(
                                    "'{0}' is a parameter of '{1}' and one of its methods; each member is declared once: rename the dependency ('{0}Source') or the method",
                                    p.name.name, d.name.name
                                ),
                            );
                        }
                    }
                    member_names.extend(params.iter().map(|p| p.name.name.clone()));
                    for p in &params {
                        if let Some(t) = &p.ty {
                            field_types.entry(p.name.name.clone()).or_insert_with(|| t.clone());
                        }
                    }
                    let mut bases: Vec<String> =
                        d.bases
                            .iter()
                            .chain(d.clauses.iter().flat_map(|c| c.types.iter()))
                            .filter_map(|t| {
                                if let TypeKind::Named { name, .. } = &t.kind { Some(name.clone()) } else { None }
                            })
                            .collect();
                    // the classes a kind's template extends (`Repository` of a repository) are bases too
                    if let DeclKind::Kind(k) = &kind
                        && let Some(kd) = self.d.kinds.get(k)
                    {
                        bases.extend(kd.value.inherits.iter().cloned());
                    }
                    if let DeclKind::Kind(k) = &kind
                        && self.d.kinds.get(k).is_some_and(|e| e.value.named_params)
                    {
                        for p in &mut params {
                            p.named = true;
                        }
                    }
                    if self.decls.contains_key(&out_name) {
                        self.error(
                            codes::DUPLICATE_DECL,
                            d.name.span,
                            format!("'{out_name}' is declared twice in this file"),
                        );
                    }
                    // classes the kind's template writes next to it (`CounterStateBuilder`)
                    if let DeclKind::Kind(k) = &kind
                        && let Some(kd) = self.d.kinds.get(k)
                    {
                        for t in &kd.value.declares {
                            let extra = t.render(&Ctx::new().set("name", &out_name).into_value());
                            self.decl_names.insert(extra.clone(), extra.clone());
                            self.extra_decls.push(extra.clone());
                            self.decls.insert(
                                extra,
                                DeclInfo {
                                    kind: DeclKind::Class,
                                    params: Vec::new(),
                                    methods: HashMap::new(),
                                    members: HashSet::new(),
                                    bases: Vec::new(),
                                    generics: Vec::new(),
                                    sig: Sig::default(),
                                    method_sigs: HashMap::new(),
                                    field_types: HashMap::new(),
                                    field_decor: HashMap::new(),
                                    decor: Value::Map(BTreeMap::new()),
                                    aliases: HashMap::new(),
                                    valued: false,
                                },
                            );
                        }
                    }
                    self.decl_names.insert(d.name.name.clone(), out_name.clone());
                    let sig = sig_of(d);
                    let (decl_decor, _) = self.decor(&d.decorators);
                    self.decls.insert(
                        out_name,
                        DeclInfo {
                            kind,
                            params,
                            methods,
                            members: member_names,
                            bases,
                            generics: d.generics.iter().map(|g| g.name.clone()).collect(),
                            sig,
                            method_sigs,
                            field_types,
                            field_decor,
                            decor: decl_decor,
                            aliases,
                            valued: matches!(&d.body, Body::Members(ms)
                                if ms.iter().any(|m| matches!(m, Member::EnumItem(e) if !e.args.is_empty()))),
                        },
                    );
                }
                Item::Stmt(_) => {}
            }
        }
        self.result_builtin = !["Result", "Ok", "Err"].iter().any(|n| self.decl_names.contains_key(*n));
        // declarations of the other files of the project
        if let Some(p) = self.project {
            for (name, ext) in &p.decls {
                if !self.decl_names.contains_key(name) {
                    self.decl_names.insert(name.clone(), ext.out_name.clone());
                    self.decls.entry(ext.out_name.clone()).or_insert_with(|| ext.info.clone());
                }
            }
        }
    }

    /// Kind, interface, enum, class or function, from the header words and the shape of the body.
    fn classify(&self, d: &Decl) -> DeclKind {
        if let Some(w) = d.words.iter().rev().find(|w| self.d.kinds.contains_key(&w.name)) {
            return DeclKind::Kind(w.name.clone());
        }
        let shape = self.classify_shape(d);
        match (&shape, &self.default_kind) {
            (DeclKind::Class | DeclKind::Interface, Some(k)) if d.words.is_empty() && self.d.kinds.contains_key(k) => {
                DeclKind::Kind(k.clone())
            }
            _ => shape,
        }
    }

    /// What the declaration is by its shape alone (no kind word).
    fn classify_shape(&self, d: &Decl) -> DeclKind {
        if !d.name.is_pascal() {
            return DeclKind::Function;
        }
        let Body::Members(members) = &d.body else {
            return DeclKind::Class;
        };
        if !members.is_empty() && members.iter().all(|m| matches!(m, Member::EnumItem(_))) {
            return DeclKind::Enum;
        }
        let signatures_only = d.params.is_none()
            && !members.is_empty()
            && members.iter().all(|m| match m {
                Member::Field(f) => f.default.is_none(),
                Member::Method(md) => matches!(md.body, Body::None),
                _ => false,
            });
        let abstract_word = d.words.iter().any(|w| w.name == "abstract");
        if signatures_only && !abstract_word { DeclKind::Interface } else { DeclKind::Class }
    }

    /// An interface of this file, or an external `interface class` of the type definitions.
    fn is_interface(&self, name: &str) -> bool {
        self.decls.get(name).map_or_else(
            || self.d.defs.get(name).is_some_and(|c| c.kind.as_deref() == Some("interface")),
            |i| i.kind == DeclKind::Interface,
        )
    }

    // ---------- imports ----------

    fn imports(&mut self, uses: &[&Use]) -> Vec<String> {
        // module → names, in first-seen order
        let mut named: Vec<(String, BTreeSet<String>)> = Vec::new();
        let add_named = |named: &mut Vec<(String, BTreeSet<String>)>, module: &str, names: &[String]| match named
            .iter_mut()
            .find(|(m, _)| m == module)
        {
            Some((_, set)) => set.extend(names.iter().cloned()),
            None => named.push((module.to_string(), names.iter().cloned().collect())),
        };
        let mut lines: Vec<String> = Vec::new();
        let mut seen_modules: HashSet<String> = HashSet::new();
        self.lazy.lines.clear();
        for u in uses {
            for c in &u.clauses {
                if !self.d.use_clauses.contains(&c.word.name) {
                    let hint = closest(&c.word.name, self.d.use_clauses.iter().map(String::as_str))
                        .map(|s| format!("; did you mean '{s}'?"))
                        .unwrap_or_default();
                    self.error(
                        codes::UNKNOWN_USE_CLAUSE,
                        c.word.span,
                        format!("'{}' is not a use clause of dialect '{}'{hint}", c.word.name, self.d.name),
                    );
                }
            }
            let clauses = Value::Map(
                u.clauses
                    .iter()
                    .map(|c| {
                        let v = if c.names.is_empty() {
                            Value::Bool(true)
                        } else {
                            Value::str(c.names.iter().map(|n| n.name.clone()).collect::<Vec<_>>().join(", "))
                        };
                        (c.word.name.clone(), v)
                    })
                    .collect(),
            );
            let module = match &u.path {
                UsePath::File(p) => {
                    let path = self.tpl("file_path", Ctx::new().set("path", self.sep(p)), u.span);
                    lines.push(self.tpl("import_file", Ctx::new().set("path", path).value("clauses", clauses), u.span));
                    continue;
                }
                UsePath::Module(p) => match self.d.imports.get(p).map(|e| e.value.clone()) {
                    Some(ImportShortcut::Line(l)) => {
                        lines.push(l.trim_end().to_string());
                        continue;
                    }
                    Some(ImportShortcut::Module(m)) => m,
                    None => self.tpl("module_path", Ctx::new().set("path", self.sep(p)), u.span),
                },
            };
            seen_modules.insert(module.clone());
            let names: Vec<String> = u.names.iter().map(|n| n.name.clone()).collect();
            if let Some(alias) = &u.alias {
                let key = if self.has("import_alias") { "import_alias" } else { "import_default" };
                let ctx = Ctx::new()
                    .set("module", &module)
                    .set("alias", &alias.name)
                    .set("default_name", &alias.name)
                    .value("clauses", clauses);
                let line = self.tpl(key, ctx, u.span);
                self.lazy.lines.push((line.clone(), None, vec![alias.name.clone()]));
                lines.push(line);
            } else if !names.is_empty() && u.clauses.is_empty() && self.has("import_names") {
                add_named(&mut named, &module, &names);
            } else {
                let plain = names.is_empty() && u.clauses.is_empty();
                let ctx = Ctx::new()
                    .set("module", &module)
                    .set("default_name", default_name(&module))
                    .set("names", names.join(", "))
                    .value("clauses", clauses);
                let line = self.tpl("import_default", ctx, u.span);
                if plain {
                    self.lazy.lines.push((line.clone(), None, vec![default_name(&module)]));
                }
                lines.push(line);
            }
        }
        // auto-imports: names used but not declared anywhere
        let mut auto: BTreeMap<String, Vec<String>> = BTreeMap::new();
        // imports for the type checker only (`[kinds.x] type_imports`), written after the others
        let mut type_lines: Vec<String> = Vec::new();
        let mut type_block: Option<String> = None;
        for r in &self.refs {
            if self.decl_names.contains_key(r) || self.decls.contains_key(r) || self.imported.contains(r) {
                continue;
            }
            // a name the generated code never writes (a type rendered only to compare) needs no import
            if self.written_words.as_ref().is_some_and(|w| !w.contains(r)) {
                continue;
            }
            if let Some(e) = self.d.auto_imports.get(r) {
                auto.entry(e.value.clone()).or_default().push(r.clone());
            }
        }
        // other files of the project, and the project's Result runtime
        if let Some(p) = self.project {
            let mut paths: BTreeSet<String> = BTreeSet::new();
            let mut type_paths: BTreeSet<String> = BTreeSet::new();
            let mut names_by_path: BTreeMap<String, Vec<String>> = BTreeMap::new();
            let declared_here: HashSet<&str> = self
                .summaries
                .iter()
                .map(|s| s.name.as_str())
                .chain(self.extra_decls.iter().map(String::as_str))
                .collect();
            for n in &self.used_names {
                if declared_here.contains(n.as_str()) {
                    continue;
                }
                // `machine = readMachine()`: a local of this file, not the `machine()` of another
                if self.local_names.contains(n) && !self.free_names.contains(n) {
                    continue;
                }
                // a declaration named like a name of the target (`range`) is written escaped (`range_`): the plain
                // word in the code is the target's own, and the escaped one is the declaration's
                if p.decls.contains_key(n) && self.escape_value(n) != *n {
                    continue;
                }
                let plain = [n.strip_suffix('_'), n.strip_prefix('_')]
                    .into_iter()
                    .flatten()
                    .find(|c| !p.decls.contains_key(n) && p.decls.contains_key(*c) && self.escape_value(c) == *n);
                let source = plain.unwrap_or(n.as_str());
                let path = match p.decls.get(source) {
                    Some(_) if self.member_only.contains(n) => None,
                    Some(ext) if ext.path != self.file_path && p.visible(&ext.path, &self.file_path) => {
                        Some(ext.path.clone())
                    }
                    Some(_) => None,
                    None => p.generated.get(n).cloned(),
                };
                // a declaration of a kind with `type_imports` used by one of the same kind: a type-only import
                let type_only = p.decls.get(source).is_some_and(|ext| match &ext.info.kind {
                    DeclKind::Kind(k) => {
                        self.kinds_used.contains(k)
                            && self.d.kinds.get(k).is_some_and(|e| e.value.type_imports)
                            && self.has("type_imports")
                    }
                    _ => false,
                });
                if let Some(path) = path {
                    if type_only {
                        type_paths.insert(path.clone());
                    }
                    paths.insert(path.clone());
                    names_by_path.entry(path).or_default().push(n.clone());
                }
            }
            if self.result_import && self.result_builtin && self.has("result_runtime") {
                paths.insert(RESULT_PATH.to_string());
                names_by_path
                    .entry(RESULT_PATH.to_string())
                    .or_default()
                    .extend(["Result", "Ok", "Err"].map(String::from));
            }
            if self.uses_monitor {
                paths.insert(MONITOR_PATH.to_string());
                names_by_path.entry(MONITOR_PATH.to_string()).or_default().push("NuclearMonitor".into());
            }
            for path in paths {
                let module = self.project_module(p, &path);
                let mut names = names_by_path.remove(&path).unwrap_or_default();
                names.sort();
                if type_paths.contains(&path) {
                    let ctx = Ctx::new()
                        .set("module", &module)
                        .set("names", names.join(", "))
                        .value("clauses", Value::Map(BTreeMap::new()));
                    type_lines.push(self.tpl("import_names", ctx, Span::default()));
                } else {
                    auto.entry(module).or_default().extend(names);
                }
            }
            if !type_lines.is_empty() {
                let indent = self.d.indent.clone();
                let lines = type_lines.iter().map(|l| format!("{indent}{l}")).collect::<Vec<_>>().join("\n");
                let block = self.tpl("type_imports", Ctx::new().set("imports", lines), Span::default());
                // the names the block itself writes (`TYPE_CHECKING`) are imported like any other
                let own = block.lines().next().unwrap_or_default().to_string();
                for w in code_words(&own) {
                    if let Some(e) = self.d.auto_imports.get(&w) {
                        auto.entry(e.value.clone()).or_default().push(w.clone());
                    }
                }
                type_block = Some(block);
            }
        }
        // a module that another needed module re-exports is not imported (material.dart includes widgets.dart)
        let needed: Vec<String> = auto.keys().chain(seen_modules.iter()).cloned().collect();
        let mut dropped: BTreeSet<String> = BTreeSet::new();
        for m in auto.keys() {
            let covered = needed
                .iter()
                .any(|n| n != m && !dropped.contains(n) && self.d.reexports.get(n).is_some_and(|r| r.contains(m)));
            if covered {
                dropped.insert(m.clone());
            }
        }
        auto.retain(|m, _| !dropped.contains(m));
        let use_names = self.has("import_names");
        let mut auto_lines = Vec::new();
        let used: Vec<(String, String)> = auto.iter().flat_map(|(m, ns)| ns.iter().map(move |n| (m.clone(), n.clone()))).collect();
        for (module, names) in auto {
            // a name that is its module as a whole: the module itself (`"math" = ["math"]`: Python's `import math`)
            // or its default export (`import dayjs from 'dayjs'`). Every other name is imported by name, also one
            // called like its module (`from tqdm import tqdm`)
            // (also the prefix `[imports]` gives the module: `math` of `dart:math`, written `math.max`)
            let (whole, plain): (Vec<String>, Vec<String>) = names.into_iter().partition(|n| {
                self.d.default_imports.get(n).is_some_and(|m| *m == module)
                    || matches!(self.d.imports.get(n).map(|e| &e.value), Some(ImportShortcut::Module(m)) if *m == module)
            });
            if use_names && !plain.is_empty() {
                add_named(&mut named, &module, &plain);
            }
            if (!use_names || !whole.is_empty()) && seen_modules.insert(module.clone()) {
                // a name the project declares that the library also exports (`Task` of fpdart) is hidden
                // (and one the file takes from another library: a stateful view's `State`, that fpdart exports too)
                let taken = used.iter().filter(|(m, _)| *m != module).map(|(_, n)| n.clone());
                let hide = self.hidden_from(&module, taken);
                let mut clauses = BTreeMap::new();
                if !hide.is_empty() {
                    clauses.insert("hide".to_string(), Value::str(hide.join(", ")));
                }
                // where names are not listed, the names of the module and the module as a whole are two imports
                let both = !use_names && !plain.is_empty() && !whole.is_empty();
                for as_whole in [false, true] {
                    if as_whole == whole.is_empty() && !both {
                        continue;
                    }
                    // (a name read through the module never meets one of the project: nothing to hide)
                    let clauses = if as_whole { BTreeMap::new() } else { clauses.clone() };
                    let ctx = Ctx::new()
                        .set("module", &module)
                        .set("default_name", whole.first().cloned().unwrap_or_else(|| default_name(&module)))
                        .flag("whole", as_whole)
                        .value("clauses", Value::Map(clauses.clone()));
                    let line = self.tpl("import_default", ctx, Span::default());
                    if clauses.is_empty() {
                        self.lazy.lines.push((line.clone(), None, vec![whole.first().cloned().unwrap_or_else(|| default_name(&module))]));
                    }
                    auto_lines.push(line);
                }
            }
        }
        let mut out = Vec::new();
        for (module, names) in named {
            let list: Vec<String> = names.into_iter().collect();
            let line = self.import_names_line(&module, &list);
            self.lazy.lines.push((line.clone(), Some(module), list));
            out.push(line);
        }
        out.extend(lines);
        out.extend(auto_lines);
        out.extend(type_block);
        out
    }

    /// `from m import a, b` (the `import_names` template).
    fn import_names_line(&mut self, module: &str, names: &[String]) -> String {
        let ctx = Ctx::new().set("module", module).set("names", names.join(", ")).value("clauses", Value::Map(BTreeMap::new()));
        self.tpl("import_names", ctx, Span::default())
    }

    /// Lazy imports (ADR-lang-0012): a name of an import line that only function bodies use is imported at the start
    /// of the narrowest block of each function that holds all its uses (`local_import`), not at the top of the file.
    /// The uses are the words of the written code, as for the imports at the top. Returns the top's lines left, and
    /// takes the marker lines out of the declarations.
    fn place_lazy_imports(&mut self, imports: Vec<String>, decls: &mut [(bool, String)]) -> Vec<String> {
        // the text of each block and of what is outside every function body
        let mut texts: Vec<String> = vec![String::new(); self.lazy.blocks.len()];
        let mut outside = String::new();
        for h in self.helpers.values() {
            outside.push_str(h);
            outside.push('\n');
        }
        for (_, code) in decls.iter() {
            let mut open: Vec<usize> = Vec::new();
            for line in code.lines() {
                match lazy_marker(line) {
                    Some((id, false)) => open.push(id),
                    Some((_, true)) => {
                        open.pop();
                    }
                    None => {
                        let into = match open.last() {
                            Some(&id) => &mut texts[id],
                            None => &mut outside,
                        };
                        into.push_str(line);
                        into.push('\n');
                    }
                }
            }
        }
        let outside = free_code_words(&outside);
        let words: Vec<HashSet<String>> = texts.iter().map(|t| free_code_words(t)).collect();
        let parent = self.lazy.blocks.clone();
        let chain = |mut b: usize| {
            let mut c = vec![b];
            while let Some(p) = parent[b] {
                c.push(p);
                b = p;
            }
            c
        };
        // block → (line, names it imports there); the names that leave the top
        let mut placed: BTreeMap<usize, Vec<(usize, Vec<String>)>> = BTreeMap::new();
        let mut moved: HashSet<(usize, String)> = HashSet::new();
        for (li, (_, _, names)) in self.lazy.lines.iter().enumerate() {
            for n in names {
                let users: Vec<usize> = (0..words.len()).filter(|&b| words[b].contains(n)).collect();
                if outside.contains(n) || users.is_empty() {
                    continue;
                }
                // per function (the root of its blocks): the deepest block that holds every use
                let mut by_root: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
                for &b in &users {
                    let c = chain(b);
                    by_root.entry(*c.last().unwrap_or(&b)).or_default().push(b);
                }
                // a function with a local or a parameter of that name: the import stays at the top, as it was
                if by_root.keys().any(|r| self.lazy.locals.get(r).is_some_and(|l| l.contains(n))) {
                    continue;
                }
                for blocks in by_root.values() {
                    let mut common = chain(blocks[0]);
                    for &b in &blocks[1..] {
                        let c = chain(b);
                        common.retain(|x| c.contains(x));
                    }
                    // never inside a loop: its first block outside every loop that holds the uses
                    let at = common.iter().rposition(|b| self.lazy.loops.contains(b)).map_or(common[0], |i| common[i + 1]);
                    let entry = placed.entry(at).or_default();
                    match entry.iter_mut().find(|(l, _)| *l == li) {
                        Some((_, ns)) => ns.push(n.clone()),
                        None => entry.push((li, vec![n.clone()])),
                    }
                }
                moved.insert((li, n.clone()));
            }
        }
        // the import lines of each block
        let mut at_block: HashMap<usize, Vec<String>> = HashMap::new();
        for (b, lines) in placed {
            let mut out = Vec::new();
            for (li, names) in lines {
                let (line, module, _) = self.lazy.lines[li].clone();
                let text = match module {
                    Some(m) => self.import_names_line(&m, &names),
                    None => line,
                };
                out.push(self.tpl("local_import", Ctx::new().set("import", text), Span::default()));
            }
            at_block.insert(b, out);
        }
        for (_, code) in decls.iter_mut() {
            let mut out = String::with_capacity(code.len());
            for line in code.lines() {
                match lazy_marker(line) {
                    Some((id, false)) => {
                        let indent: String = line.chars().take_while(|c| c.is_whitespace()).collect();
                        for l in at_block.get(&id).into_iter().flatten() {
                            for part in l.lines() {
                                out.push_str(&indent);
                                out.push_str(part);
                                out.push('\n');
                            }
                        }
                    }
                    Some((_, true)) => {}
                    None => {
                        out.push_str(line);
                        out.push('\n');
                    }
                }
            }
            if !code.ends_with('\n') {
                out.pop();
            }
            *code = out;
        }
        // the top keeps each line's names that did not move
        let lazy_lines = std::mem::take(&mut self.lazy.lines);
        let mut top = Vec::new();
        for line in imports {
            let Some((li, (_, module, names))) = lazy_lines.iter().enumerate().find(|(_, (l, _, _))| *l == line) else {
                top.push(line);
                continue;
            };
            let kept: Vec<String> = names.iter().filter(|n| !moved.contains(&(li, (*n).clone()))).cloned().collect();
            if kept.len() == names.len() {
                top.push(line);
            } else if !kept.is_empty() {
                top.push(match module {
                    Some(m) => self.import_names_line(m, &kept),
                    None => line,
                });
            }
        }
        top
    }

    /// N0116: a member of a value typed with a closed declaration of the project must exist. Closed: every member is
    /// known — its own, those of its project bases, and those of the runtime classes it or its kind inherits when the
    /// type definitions list them (`repository` → `Repository`, `Query`); nothing the kind's template declares. A model
    /// generated from a contract that the backend changed fails here, with the field's name.
    fn check_project_member(&mut self, object: &Expr, name: &Ident) {
        let Some(t) = self.static_type(object) else { return };
        let TypeKind::Named { name: tn, .. } = &strip_nullable(t).kind else { return };
        let Some(info) = self.decl_info(tn) else { return };
        if !matches!(info.kind, DeclKind::Class | DeclKind::Kind(_)) || info.members.contains(&name.name) {
            return;
        }
        let Some(all) = self.closed_members(tn) else { return };
        if all.contains(&name.name) {
            return;
        }
        // a dialect that renames to snake_case shows the runtime's members as the `.nuc` writes them
        let shown = |m: &str| if self.d.options.snake_case_names { crate::naming::camel(m) } else { m.to_string() };
        let mut members: Vec<String> = all.iter().map(|m| shown(m)).collect();
        members.sort();
        members.dedup();
        let wanted = shown(&name.name);
        let hint = closest(&wanted, members.iter().map(|m| m.as_str())).map(|c| format!("did you mean '{c}'? ")).unwrap_or_default();
        let msg = format!("'{tn}' has no member '{wanted}'; {hint}its members: {}", members.join(", "));
        self.error(codes::UNKNOWN_MEMBER, name.span, msg);
    }

    /// `Module.member` written on the module itself: a method of the project's module that is not `static` has no
    /// object there (N0227; a provided or injected one is the object the kind gives), and a class of the type
    /// definitions has no static member, value or named constructor of that name (N0116).
    fn check_module_member(&mut self, object: &Expr, name: &Ident, called: bool) {
        let ExprKind::Name(n) = &object.kind else { return };
        if !is_pascal(n) || self.lookup_local(n).is_some() || self.is_member(n) || self.provided.contains_key(n) {
            return;
        }
        if let Some(info) = self.decl_info(n) {
            // `f() = Repo.find` (an alias) names the method without calling it: the alias rules apply
            if !called {
                return;
            }
            let Some(sig) = info.method_sigs.get(&name.name) else { return };
            if sig.is_static || info.aliases.contains_key(&name.name) || !matches!(info.kind, DeclKind::Class | DeclKind::Kind(_)) {
                return;
            }
            let kind = match &info.kind {
                DeclKind::Kind(k) => k.clone(),
                _ => String::new(),
            };
            if !kind.is_empty() && self.d.kinds.get(&kind).is_some_and(|e| e.value.alias_via.is_some()) {
                return;
            }
            let shown = self.src_name(name);
            let msg = if kind == "statemanager" {
                format!(
                    "'{n}.{shown}()' has no '{n}' here: a statemanager is given only to the @screen that lists it in `providers` (and to the tests); call it from that screen's methods, or give this widget a callback (`onSave: (form: X) => void`) that the screen fills"
                )
            } else {
                format!("'{shown}' is not a static method of '{n}': call it on a value (`{}.{shown}()`), or declare it `static {shown}(...)`", crate::naming::camel(n))
            };
            self.error(codes::INSTANCE_ON_MODULE, name.span, msg);
            return;
        }
        if self.project.is_none() || self.open_imports || self.module.as_ref().is_some_and(|m| m.open) {
            return;
        }
        let wanted = self.src_name(name);
        let snake = crate::naming::snake(&wanted);
        let Some((_, d)) = self.d.typedefs.get(n) else { return };
        if d.kind != "class" || d.members.is_empty() {
            return;
        }
        if d.constructors.iter().any(|c| c.name == wanted || c.name == snake) {
            return;
        }
        let members: Vec<String> = self.d.typedefs.members(n).into_iter().map(|(_, m)| m.name.clone()).collect();
        if members.iter().any(|m| *m == wanted || *m == snake) {
            return;
        }
        let hint = closest(&wanted, members.iter().map(String::as_str)).map(|c| format!("; did you mean '{c}'?")).unwrap_or_default();
        self.error(codes::UNKNOWN_MEMBER, name.span, format!("'{n}' has no member '{wanted}' in the type definitions{hint} (`nuclear defs show {n}`)"));
    }

    /// Every member of `name` and its bases, when all of them are known (project declarations, or classes of the type
    /// definitions with their supers); `None` as soon as one is not, or a kind's template declares members.
    fn closed_members(&self, name: &str) -> Option<HashSet<String>> {
        let mut out = HashSet::new();
        let mut pending = vec![name.to_string()];
        let mut seen = HashSet::new();
        while let Some(n) = pending.pop() {
            if !seen.insert(n.clone()) {
                continue;
            }
            if let Some(info) = self.decl_info(&n) {
                if let DeclKind::Kind(k) = &info.kind
                    && self.d.kinds.get(k).is_some_and(|e| !e.value.declares.is_empty())
                {
                    return None;
                }
                out.extend(info.members.iter().cloned());
                pending.extend(info.bases.iter().cloned());
            } else {
                let c = self.d.defs.get(&n)?;
                out.extend(c.members.iter().cloned());
                pending.extend(c.supers.iter().cloned());
            }
        }
        Some(out)
    }

    /// The names the project declares that `module` exports too: a dialect with a `hide` clause keeps the project's.
    /// `taken`: the names the file takes from other modules.
    fn hidden_from(&self, module: &str, taken: impl Iterator<Item = String>) -> Vec<String> {
        let has_hide = self
            .find_template("import_default")
            .is_some_and(|t| t.used_vars().into_iter().any(|v| v.name == "clauses"));
        if !has_hide {
            return Vec::new();
        }
        let mut names: BTreeSet<String> = self.decls.keys().cloned().collect();
        if let Some(p) = self.project {
            names.extend(p.decls.keys().cloned());
        }
        let exported = self.d.exports.get(module);
        names.extend(taken.filter(|n| exported.is_some_and(|e| e.contains(n))));
        names
            .into_iter()
            .filter(|n| {
                exported.is_some_and(|e| e.contains(n))
                    || self.d.def_libraries.get(n).is_some_and(|libs| libs.iter().any(|l| l == module))
            })
            .collect()
    }

    // ---------- declarations ----------

    fn export(&mut self) -> String {
        if self.has("export") { self.plain("export", Span::default()) } else { String::new() }
    }

    /// `<T, U: Comparable>`: each generic rendered with `generic_param` (name and bound).
    fn generics(&mut self, g: &[Ident], bounds: &[Option<Type>], span: Span) -> String {
        if g.is_empty() {
            return String::new();
        }
        self.generic_names.extend(g.iter().map(|n| n.name.clone()));
        let mut names = Vec::new();
        for (i, name) in g.iter().enumerate() {
            let bound = bounds.get(i).cloned().flatten().map(|t| self.ty(&t));
            names.push(self.tpl("generic_param", Ctx::new().set("name", &name.name).opt("bound", bound), span));
        }
        self.tpl("generics", Ctx::new().set("names", names.join(", ")), span)
    }

    fn decorators(&mut self, list: &[Decorator], inline: bool) -> String {
        let mut out = String::new();
        for d in list {
            if self.d.consumed_decorators.contains(&d.name) {
                continue;
            }
            let root = d.name.split('.').next().unwrap_or(&d.name).to_string();
            if self.lookup_local(&root).is_none()
                && !self.decl_names.contains_key(&root)
                && !self.imported.contains(&root)
            {
                self.check_plugin_name(&root, d.span);
                self.refs.insert(root);
            }
            let args = match &d.args {
                Some(a) => self.args(a, None, d.span, d.name.len() + 1),
                None => String::new(),
            };
            let has_args = d.args.is_some();
            let pascal = d.name.starts_with(|c: char| c.is_ascii_uppercase());
            let text = self.tpl(
                "decorator",
                Ctx::new().set("name", &d.name).set("args", args).flag("has_args", has_args).flag("pascal", pascal),
                d.span,
            );
            out.push_str(&text);
            out.push(if inline { ' ' } else { '\n' });
        }
        out
    }

    /// Decorators as data for templates: `decor` maps each name to its arguments (`arg` = first positional,
    /// `args` = all, `items` = elements of a list argument, plus each named argument) and `deco_args`
    /// merges the named arguments of all of them.
    fn decor(&mut self, list: &[Decorator]) -> (Value, Value) {
        if list.is_empty() {
            return (Value::Map(BTreeMap::new()), Value::Map(BTreeMap::new()));
        }
        // names in decorator arguments are written as they are, not as provided objects
        let provided = std::mem::take(&mut self.provided);
        let out = self.decor_inner(list);
        self.provided = provided;
        out
    }

    /// The value of a decorator argument for templates: its code, and for a list (`items`) or an object
    /// (each field) also its parts, so `{{decor.screen.loggedIn.forward}}` and
    /// `{{#decor.screen.providers.items}}` work; `{{decor.screen.providers}}` is still the code.
    fn decor_value(&mut self, e: &Expr) -> (String, Value) {
        let text = self.expr(e).0;
        let parts = match &e.kind {
            ExprKind::List(items) => {
                let items: Vec<Value> = items.iter().map(|i| Value::str(self.expr(i).0)).collect();
                BTreeMap::from([("items".to_string(), Value::List(items))])
            }
            ExprKind::Object(entries) => {
                let mut m = BTreeMap::new();
                for entry in entries {
                    if let ObjEntry::Pair { key, value } = entry {
                        let key = match key {
                            ObjKey::Ident(i) => i.name.clone(),
                            ObjKey::Str(s) => s.clone(),
                        };
                        m.insert(key, self.decor_value(value).1);
                    }
                }
                m
            }
            _ => return (text.clone(), Value::str(text)),
        };
        let mut parts = parts;
        parts.insert(".".into(), Value::str(&text));
        (text, Value::Map(parts))
    }

    /// `[decorators.args]`: every named argument (and field of an object argument) must be listed, and
    /// the required ones (`!`) must be there (N0217).
    /// N0308: the rules of a field's decorators (`[decorators.fields]`, the relations of the backend platform).
    fn check_field_rules(&mut self, f: &Field, fields: &HashSet<String>) {
        for dec in &f.decorators {
            let Some(rule) = self.d.decorator_fields.get(&dec.name).cloned() else { continue };
            let at = format!("@{} {}", dec.name, f.name.name);
            let mut errs = Vec::new();
            let mut ty = f.ty.clone();
            if let Some(Type { kind: TypeKind::Nullable(x), .. }) = &ty {
                ty = Some((**x).clone());
            }
            let is_list = matches!(&ty, Some(Type { kind: TypeKind::List(_), .. }));
            if let Some(Type { kind: TypeKind::List(x), .. }) = &ty {
                ty = Some((**x).clone());
            }
            let item = match &ty {
                Some(Type { kind: TypeKind::Named { name, .. }, .. }) => name.clone(),
                _ => String::new(),
            };
            let info = self.decl_info(&item).cloned();
            if rule.optional && !f.optional {
                errs.push(format!("{at}: the field is optional (it is there only when loaded): `{}?: ...`", f.name.name));
            }
            if !rule.types.is_empty() && (is_list || !rule.types.contains(&item)) {
                errs.push(format!("{at}: the field's type is one of {} (`{item}` is not)", rule.types.join(", ")));
            }
            for a in dec.args.iter().flatten() {
                let Some(n) = &a.name else { continue };
                if let Some(types) = rule.args_for.get(&n.name)
                    && (is_list || !types.contains(&item))
                {
                    errs.push(format!("{at}: `{}` is for a field of type {} (`{item}` is not)", n.name, types.join(", ")));
                }
            }
            match rule.list {
                Some(true) if !is_list => errs.push(format!("{at}: the field is a list: `{}?: {item}[]`", f.name.name)),
                Some(false) if is_list => errs.push(format!("{at}: the field is one value, not a list")),
                _ => {}
            }
            if let Some(t) = &rule.target {
                let ok = info.as_ref().is_some_and(|i| matches!(&i.decor, Value::Map(m) if m.contains_key(t)));
                if !ok {
                    errs.push(format!("{at}: the field's type is a declaration with @{t} (`{item}` is not)"));
                }
            }
            if let Some(sib) = &rule.sibling {
                let want = sib.replace("{name}", &f.name.name);
                if !fields.iter().any(|x| same_name(x, &want)) {
                    errs.push(format!("{at}: add the field `{want}` (its column: `{want}: int`, or `{want}?: int`)"));
                }
            }
            // the value of the argument that names a field of the related declaration (`inverse = "tasks"`)
            let inverse = rule.inverse.as_ref().and_then(|arg| {
                let a = dec.args.as_ref()?.iter().find(|a| a.name.as_ref().is_some_and(|n| same_name(&n.name, arg)))?;
                match &a.value.kind {
                    ExprKind::Str(p) => match p.as_slice() {
                        [StrPiece::Text(t)] => Some((arg.clone(), t.clone())),
                        _ => None,
                    },
                    _ => None,
                }
            });
            if let (Some((arg, v)), Some(i)) = (&inverse, &info)
                && !i.field_types.keys().any(|k| same_name(k, v))
            {
                errs.push(format!("{at}: {arg} = \"{v}\" names no field of {item}"));
            }
            if let Some(w) = &rule.with {
                let here = f.decorators.iter().any(|d| &d.name == w);
                let there = inverse
                    .as_ref()
                    .zip(info.as_ref())
                    .is_some_and(|((_, v), i)| i.field_decor.get(w).is_some_and(|x| same_name(x, v)));
                if !here && !there {
                    let other = inverse.as_ref().map_or(format!("the field of {item}"), |(_, v)| format!("`{item}.{v}`"));
                    errs.push(format!("{at}: one side of the relation has @{w}: this field or {other}"));
                }
            }
            for e in errs {
                self.error(codes::FIELD_RULE, dec.span, e);
            }
        }
    }

    /// N0217: a decorator of `[decorators] annotations` takes only literal texts, one at least.
    fn check_annotation_args(&mut self, d: &Decorator) {
        if !self.d.annotation_decorators.contains(&d.name) || !self.checked_decorators.insert(d.span.start) {
            return;
        }
        let args = d.args.as_deref().unwrap_or_default();
        let literal = |a: &Arg| {
            a.name.is_none()
                && matches!(&a.value.kind, ExprKind::Str(p) if !p.is_empty() && p.iter().all(|x| matches!(x, StrPiece::Text(_))))
        };
        let wrong = args.iter().find(|a| !literal(a));
        if args.is_empty() || wrong.is_some() {
            let msg = format!("@{0} takes a literal text, known when the app is compiled: @{0}(\"...\")", d.name);
            self.error(codes::DECORATOR_ARGS, wrong.map_or(d.span, |a| a.value.span), msg);
        }
    }

    /// N0218: a decorator of `[decorators] annotations` above something whose template writes no decorator.
    fn check_annotations_written(&mut self, list: &[Decorator], template: Option<&Template>, what: &str) {
        if template.is_some_and(|t| t.used_vars().iter().any(|v| v.name == "decorators")) {
            return;
        }
        for d in list.iter().filter(|d| self.d.annotation_decorators.contains(&d.name)) {
            let msg = format!("@{} would be lost: the dialect writes no decorator above {what}", d.name);
            self.error(codes::KIND_IGNORES, d.span, msg);
        }
    }

    fn check_decorator_args(&mut self, d: &Decorator) {
        self.check_annotation_args(d);
        let Some(allowed) = self.d.decorator_args.get(&d.name).cloned() else { return };
        if !self.checked_decorators.insert(d.span.start) {
            return;
        }
        let names: Vec<&str> = allowed.iter().map(|a| a.trim_end_matches('!')).collect();
        let args = d.args.clone().unwrap_or_default();
        let given: Vec<&str> = args.iter().filter_map(|a| a.name.as_ref().map(|n| n.name.as_str())).collect();
        let has = |list: &[&str], n: &str| list.iter().any(|x| same_name(x, n));
        for a in &args {
            let Some(n) = &a.name else {
                let msg = format!("@{} takes only named arguments ({})", d.name, names.join(", "));
                self.error(codes::DECORATOR_ARGS, a.value.span, msg);
                continue;
            };
            if !has(&names, &n.name) {
                let top: Vec<&str> = names.iter().filter(|x| !x.contains('.')).copied().collect();
                let msg = format!("@{} has no argument '{}' (it has {})", d.name, n.name, top.join(", "));
                self.error(codes::DECORATOR_ARGS, n.span, msg);
                continue;
            }
            let declared = names.iter().find(|x| same_name(x, &n.name)).copied().unwrap_or(n.name.as_str());
            let prefix = format!("{declared}.");
            let fields: Vec<&str> = names.iter().filter_map(|x| x.strip_prefix(prefix.as_str())).collect();
            if fields.is_empty() {
                continue;
            }
            let ExprKind::Object(entries) = &a.value.kind else {
                let msg = format!("{} of @{} is an object: {{ {}: ... }}", n.name, d.name, fields.join(": ..., "));
                self.error(codes::DECORATOR_ARGS, a.value.span, msg);
                continue;
            };
            let mut present = Vec::new();
            for e in entries {
                if let ObjEntry::Pair { key: ObjKey::Ident(k), .. } = e {
                    present.push(k.name.clone());
                    if !has(&fields, &k.name) {
                        let msg = format!(
                            "{} of @{} has no field '{}' (it has {})",
                            n.name,
                            d.name,
                            k.name,
                            fields.join(", ")
                        );
                        self.error(codes::DECORATOR_ARGS, k.span, msg);
                    }
                }
            }
            for req in allowed.iter().filter_map(|x| x.strip_prefix(prefix.as_str())?.strip_suffix('!')) {
                if !present.iter().any(|p| same_name(p, req)) {
                    let msg = format!("{} of @{} needs the field '{req}'", n.name, d.name);
                    self.error(codes::DECORATOR_ARGS, a.value.span, msg);
                }
            }
        }
        for req in allowed.iter().filter_map(|x| x.strip_suffix('!')).filter(|x| !x.contains('.')) {
            if !has(&given, req) {
                self.error(codes::DECORATOR_ARGS, d.span, format!("@{} needs the argument '{req}'", d.name));
            }
        }
    }

    /// N0314: a decorator the platform ties to some kinds (`[decorators.kinds]`) is written only in a declaration of
    /// one of them: on it, its header's parameters, its fields, methods, constructor and their parameters.
    fn check_decorator_kinds(&mut self, d: &Decl, kind: &str) {
        fn params(p: &Option<Params>) -> impl Iterator<Item = &Decorator> {
            p.iter().flat_map(|p| p.list.iter()).flat_map(|p| p.decorators.iter())
        }
        if self.d.decorator_kinds.is_empty() {
            return;
        }
        let mut all: Vec<&Decorator> = d.decorators.iter().collect();
        all.extend(params(&d.params));
        if let Body::Members(ms) = &d.body {
            for m in ms {
                match m {
                    Member::Field(f) => all.extend(f.decorators.iter()),
                    Member::Method(md) => {
                        all.extend(md.decorators.iter());
                        all.extend(params(&md.params));
                    }
                    Member::Ctor(c) => all.extend(c.params.list.iter().flat_map(|p| p.decorators.iter())),
                    Member::EnumItem(_) => {}
                }
            }
        }
        for dec in all {
            let Some(kinds) = self.d.decorator_kinds.get(&dec.name) else { continue };
            if kinds.iter().any(|k| k == kind) {
                continue;
            }
            let place = if kind.is_empty() { "here".to_string() } else { format!("in a {kind}") };
            let msg = format!("@{} means nothing {place}: it is written only in a {} declaration", dec.name, kinds.join(" or "));
            self.error(codes::DECORATOR_KIND, dec.span, msg);
        }
    }

    /// N0315: each `{name}` of the route of a decorator of `[decorators] routes` is a parameter of the method, as written
    /// or in another case (`{task_id}` is `taskId`): the runtime links them, the user never repeats the target's naming.
    fn check_route_params(&mut self, md: &Decl) {
        let params: Vec<String> =
            md.params.as_ref().map(|p| p.list.iter().map(|p| p.name.name.clone()).collect()).unwrap_or_default();
        for d in &md.decorators {
            if !self.d.route_decorators.contains(&d.name) {
                continue;
            }
            for name in route_params(std::slice::from_ref(d)) {
                if !params.iter().any(|p| same_name(p, &name)) {
                    let have = if params.is_empty() { "none".to_string() } else { params.join(", ") };
                    let msg = format!(
                        "{{{name}}} of @{} names no parameter of {}(): its parameters are {have}",
                        d.name, md.name.name
                    );
                    self.error(codes::ROUTE_PARAM, d.span, msg);
                }
            }
        }
    }

    /// N0218: a decorator of a parameter that the dialect consumes (`@min(1) count: int`) is read by a template: the
    /// parameter's (`decor`), or one of the kind's that reads the parameters as data (`params_list`, `param_groups`:
    /// its method's, its signature's, the kind's own); where none reads it, it would be lost.
    fn check_param_decorators(&mut self, md: &Decl) {
        let reads = |t: &Template, names: &[&str]| t.used_vars().iter().any(|v| names.contains(&v.name.as_str()));
        let data = ["params_list", "param_groups"];
        if self.find_template("param").is_some_and(|t| reads(t, &["decor"]))
            || self.kind_syntax.is_some_and(|m| m.values().any(|t| reads(t, &data)))
            || self.cur_kind.is_some_and(|k| reads(&k.template, &data))
        {
            return;
        }
        for p in md.params.as_ref().map(|p| p.list.as_slice()).unwrap_or_default() {
            for d in &p.decorators {
                if self.d.consumed_decorators.contains(&d.name) {
                    let msg = format!(
                        "@{} of the parameter '{}' of {}() would be lost: here the dialect writes no decorator of a parameter",
                        d.name, p.name.name, md.name.name
                    );
                    self.error(codes::KIND_IGNORES, d.span, msg);
                }
            }
        }
    }

    /// N0309: in a platform's dialect, a decorator in lower case is one the platform declares.
    fn check_platform_decorator(&mut self, d: &Decorator) {
        let known = &self.d.platform_decorators;
        if known.is_empty()
            || known.contains(&d.name)
            || self.d.consumed_decorators.contains(&d.name)
            || d.name == "override"
            || !d.name.starts_with(|c: char| c.is_ascii_lowercase())
            || !self.checked_platform.insert(d.span.start)
        {
            return;
        }
        let platform = self.d.platform.clone().unwrap_or_default();
        let msg = match self.d.replaced_decorators.get(&d.name) {
            Some(by) => format!("@{} is no longer a decorator of the {platform} platform: write {by}", d.name),
            None => {
                let hint = closest(&d.name, known.iter().map(String::as_str))
                    .map(|c| format!("did you mean @{c}? "))
                    .unwrap_or_default();
                format!("@{} is not a decorator of the {platform} platform; {hint}(nuclear help {platform})", d.name)
            }
        };
        self.error(codes::PLATFORM_DECORATOR, d.span, msg);
    }

    fn decor_inner(&mut self, list: &[Decorator]) -> (Value, Value) {
        let mut decor = BTreeMap::new();
        let mut merged = BTreeMap::new();
        for d in list {
            self.check_decorator_args(d);
            self.check_platform_decorator(d);
            let mut m = BTreeMap::new();
            let mut path = None;
            if let Some(args) = &d.args {
                let mut all = Vec::new();
                for a in args {
                    match &a.name {
                        Some(n) => {
                            let (text, value) = self.decor_value(&a.value);
                            // as the target writes a named argument (Dart `a: 1`, Python `a=1`)
                            let arg = if self.d.options.named_args_native {
                                self.tpl("named_arg", Ctx::new().set("name", &n.name).set("value", &text), a.span)
                            } else {
                                format!("{}: {text}", n.name)
                            };
                            all.push(arg);
                            m.insert(n.name.clone(), value.clone());
                            merged.insert(n.name.clone(), value);
                        }
                        None => {
                            let text = match (self.decor_exact, number_literal(&a.value)) {
                                (Some(big), Some(n)) => self.big_literal(&a.value, n, big).0,
                                _ => self.expr(&a.value).0,
                            };
                            if !m.contains_key("arg") {
                                m.insert("arg".into(), Value::str(&text));
                                if let ExprKind::List(items) = &a.value.kind {
                                    let items: Vec<Value> = items.iter().map(|i| Value::str(self.expr(i).0)).collect();
                                    m.insert("items".into(), Value::List(items));
                                }
                                // `path`: a route (`"tasks/{id}"`) with its parameters as the target writes them
                                if let ExprKind::Str(pieces) = &a.value.kind
                                    && let Some(p) = route_path(pieces, &self.d.options.route_param)
                                {
                                    path = Some(p);
                                }
                            }
                            all.push(text);
                        }
                    }
                }
                m.insert("args".into(), Value::str(all.join(", ")));
                if let Some(p) = path.take() {
                    m.entry("path".into()).or_insert(Value::str(p));
                }
            }
            decor.insert(d.name.clone(), Value::Map(m));
        }
        (Value::Map(decor), Value::Map(merged))
    }

    /// What templates need to know about a type to generate code for it: `type` (rendered), `list`,
    /// `item` (element type of a list, or the type), `model` (the item is a class of the program),
    /// `enum` (an enum of the program), `primitive`, `void`, `is.<name>` (source name of the item: `is.boolean`),
    /// `fields_decor.<decorator>` (a model's first field with that decorator: `fields_decor.primary`), and for
    /// `Result<E, T>`: `result`, `err`, with the rest describing T.
    fn type_info(&mut self, t: Option<&Type>) -> Value {
        let mut m = BTreeMap::new();
        let Some(t) = t else {
            m.insert("void".into(), Value::Bool(true));
            return Value::Map(m);
        };
        let mut t = t.clone();
        if let Some(r) = self.result_type(&t) {
            m.insert("result".into(), Value::Bool(true));
            m.insert("full".into(), Value::str(self.ty(&t)));
            if let Some(e) = &r.err {
                m.insert("err".into(), Value::str(self.ty(e)));
                if let TypeKind::Named { name, .. } = &e.kind {
                    m.insert("err_is".into(), Value::Map(BTreeMap::from([(name.clone(), Value::Bool(true))])));
                }
            }
            match r.ok {
                Some(ok) => t = ok,
                None => return Value::Map(m),
            }
        }
        if is_void(&t) {
            m.insert("void".into(), Value::Bool(true));
        }
        m.insert("type".into(), Value::str(self.ty(&t)));
        let mut inner = t.clone();
        if let TypeKind::Nullable(x) = &inner.kind {
            m.insert("nullable".into(), Value::Bool(true));
            inner = (**x).clone();
        }
        if let TypeKind::List(x) = &inner.kind {
            m.insert("list".into(), Value::Bool(true));
            inner = (**x).clone();
        }
        // `<K, V>`: a map of the language (`x is <string, any>`)
        if matches!(inner.kind, TypeKind::Map(..)) {
            m.insert("map".into(), Value::Bool(true));
        }
        m.insert("item".into(), Value::str(self.ty(&inner)));
        if let TypeKind::Named { name, args } = &inner.kind {
            m.insert("name".into(), Value::str(name));
            if self.type_params.contains(name) {
                m.insert("generic".into(), Value::Bool(true));
            }
            if !args.is_empty() {
                let args = args.iter().map(|a| self.type_info(Some(a))).collect();
                m.insert("args".into(), Value::List(args));
            }
            let primitive = PRIMITIVES.contains(&name.as_str());
            m.insert("primitive".into(), Value::Bool(primitive));
            // a declaration of the project, or a class of the runtime that reads itself from JSON (`Page`)
            let target = (!self.decl_names.contains_key(name.as_str()))
                .then(|| self.d.types.get(name.as_str()).map(|e| e.value.render(&Value::Map(BTreeMap::new()))))
                .flatten();
            let reads_json = !primitive && self.reads_json(target.as_deref().unwrap_or(name));
            let declared = self.decl_info(name).is_some_and(|i| matches!(i.kind, DeclKind::Class | DeclKind::Kind(_)));
            let model = !primitive && (reads_json || declared);
            // a class of the runtime, not of the project (no sample JSON of it in the generated tests)
            m.insert("runtime".into(), Value::Bool(model && !declared));
            m.insert("model".into(), Value::Bool(model));
            if model && let Some(info) = self.decl_info(name) {
                let fields_decor = info.field_decor.iter().map(|(k, v)| (k.clone(), Value::str(v))).collect();
                m.insert("fields_decor".into(), Value::Map(fields_decor));
                m.insert("decor".into(), info.decor.clone());
            }
            let is_enum = !primitive && self.decl_info(name).is_some_and(|i| matches!(i.kind, DeclKind::Enum));
            m.insert("enum".into(), Value::Bool(is_enum));
            m.insert("is".into(), Value::Map(BTreeMap::from([(name.clone(), Value::Bool(true))])));
        }
        Value::Map(m)
    }

    /// A class of the type definitions with a `fromJson` constructor or member (the runtime's `PageOf`), once per name.
    fn reads_json(&mut self, class: &str) -> bool {
        if !self.d.defs.contains_key(class) {
            return false;
        }
        if let Some(known) = self.json_classes.get(class) {
            return *known;
        }
        let found = self.d.typedefs.declarations().any(|(_, d)| {
            d.name == class
                && (d.constructors.iter().any(|c| c.name == "fromJson") || d.members.iter().any(|m| m.name == "fromJson"))
        });
        self.json_classes.insert(class.to_string(), found);
        found
    }

    /// N0218: a kind whose template never writes the declaration's generics or interfaces would drop them.
    fn check_kind_writes(&mut self, d: &Decl, kind_name: &str, k: &Kind, has_interfaces: bool) {
        self.check_annotations_written(&d.decorators, Some(&k.template), &format!("the kind '{kind_name}'"));
        let used: HashSet<String> = k.template.used_vars().into_iter().map(|v| v.name).collect();
        if let Some(g) = d.generics.first()
            && !used.contains("generics")
            && !used.contains("generic_list")
        {
            let msg = format!("the kind '{kind_name}' does not write generics: <{}> would be lost", g.name);
            self.error(codes::KIND_IGNORES, g.span, msg);
        }
        if has_interfaces && !used.contains("implements") && !used.contains("clauses") && !used.contains("clause") {
            let msg = format!("the kind '{kind_name}' does not write interfaces: '> ...' would be lost");
            self.error(codes::KIND_IGNORES, d.name.span, msg);
        }
        if let Some(b) = d.bases.iter().find(|b| !self.base_is_interface(b))
            && !used.contains("extends")
        {
            let msg = format!("the kind '{kind_name}' does not write a base: ': {}' would be lost", self.ty(b));
            self.error(codes::KIND_IGNORES, b.span, msg);
        }
    }

    /// Parameters as data for templates: name, local, type, tinfo, optional, named, decor, decorated. `name` is the
    /// parameter's public name (a named argument, a key of a request); `local` is the variable the body reads, renamed
    /// where it would hide a function the dialect writes (`list` → `list_`; a constructor's never is: a field).
    fn params_data(&mut self, params: &[Param], ctor: bool) -> Value {
        let mut out = Vec::new();
        for p in params {
            let local = if ctor { self.escape(&p.name.name) } else { self.escape_value(&p.name.name) };
            let ty = p.ty.as_ref().map(|t| self.ty(t)).unwrap_or_default();
            let tinfo = self.type_info(p.ty.as_ref());
            let (decor, _) = self.decor(&p.decorators);
            let default = p.default.as_ref().map(|e| self.expr_as(e, p.ty.as_ref())).unwrap_or_default();
            out.push(
                Ctx::new()
                    .set("name", &p.name.name)
                    .set("local", local)
                    .set("type", ty)
                    .set("default", default)
                    .value("tinfo", tinfo)
                    .flag("optional", p.optional)
                    .flag("named", p.named)
                    .flag("decorated", !p.decorators.is_empty())
                    .value("decor", decor)
                    .into_value(),
            );
        }
        Value::List(out)
    }

    /// Parameters grouped for templates: `plain` (no decorator) and one group per decorator
    /// (`path`, `query`); each group is `{ list: [...] }`, present only when it has parameters.
    fn param_groups(&self, params_list: &Value) -> Value {
        let mut groups: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        if let Value::List(items) = params_list {
            for p in items {
                let Value::Map(m) = p else { continue };
                match m.get("decor") {
                    Some(Value::Map(d)) if !d.is_empty() => {
                        for k in d.keys() {
                            groups.entry(k.clone()).or_default().push(p.clone());
                        }
                    }
                    _ => groups.entry("plain".into()).or_default().push(p.clone()),
                }
            }
        }
        Value::Map(
            groups
                .into_iter()
                .map(|(k, v)| (k, Value::Map(BTreeMap::from([("list".to_string(), Value::List(v))]))))
                .collect(),
        )
    }

    /// Modifier words (`static`, `abstract`) → their prefixes. Reports unknown words.
    fn modifiers(&mut self, words: &[Ident], allow_kind: bool) -> String {
        let mut out = String::new();
        for w in words {
            if let Some(m) = self.d.modifiers.get(&w.name) {
                out.push_str(&m.value.prefix);
            } else if allow_kind && self.d.kinds.contains_key(&w.name) {
                // the kind itself
            } else {
                self.unknown_header_word(w);
            }
        }
        out
    }

    fn unknown_header_word(&mut self, w: &Ident) {
        let candidates: Vec<&str> = self.d.kinds.keys().chain(self.d.modifiers.keys()).map(String::as_str).collect();
        let hint =
            closest(&w.name, candidates.iter().copied()).map(|s| format!("; did you mean '{s}'?")).unwrap_or_default();
        let avail =
            if candidates.is_empty() { String::new() } else { format!(" (available: {})", candidates.join(", ")) };
        let msg = if hint.is_empty() {
            format!("'{}' is not a kind or modifier of dialect '{}'{avail}", w.name, self.d.name)
        } else {
            format!("'{}' is not a kind or modifier of dialect '{}'{hint}", w.name, self.d.name)
        };
        self.error(codes::UNKNOWN_HEADER_WORD, w.span, msg);
    }

    fn top_decl(&mut self, d: &Decl) -> String {
        let kind = self.classify(d);
        let kind_word = if let DeclKind::Kind(k) = &kind { k.clone() } else { String::new() };
        self.check_decorator_kinds(d, &kind_word);
        // what the dialect's project files see of it
        let (decor, _) = self.decor(&d.decorators);
        let ctor_params: Vec<Param> = match &d.body {
            Body::Members(ms) => {
                ms.iter().find_map(|m| if let Member::Ctor(c) = m { Some(c.params.list.clone()) } else { None })
            }
            _ => None,
        }
        .or_else(|| d.params.as_ref().map(|p| p.list.clone()))
        .unwrap_or_default();
        let params =
            if matches!(kind, DeclKind::Function) { Value::List(Vec::new()) } else { self.params_data(&ctor_params, true) };
        let kind_name = if let DeclKind::Kind(k) = &kind { Some(k.clone()) } else { None };
        if let Some(k) = &kind_name {
            self.kinds_used.insert(k.clone());
        }
        let name = self.decl_names.get(&d.name.name).cloned().unwrap_or_else(|| d.name.name.clone());
        self.summaries.push(DeclSummary {
            name,
            kind: kind_name,
            decor,
            params,
            fields: Value::List(Vec::new()),
            methods: Value::List(Vec::new()),
            generics: generic_list(&d.generics),
        });
        // N0122, once per declaration: its own parameters (a kind whose parameters are props, passed by name, has no
        // order: a React or Flutter widget), then each method's
        if !matches!(&kind, DeclKind::Kind(k) if self.d.kinds.get(k).is_some_and(|e| e.value.named_params)) {
            self.param_order(&ctor_params);
        }
        if let Body::Members(ms) = &d.body {
            for m in ms {
                if let Member::Method(md) = m
                    && let Some(p) = &md.params
                {
                    self.param_order(&p.list);
                }
            }
        }
        match kind {
            DeclKind::Function => self.function(d),
            DeclKind::Enum => self.enum_decl(d),
            DeclKind::Interface => self.interface(d),
            DeclKind::Class => self.class(d, None),
            DeclKind::Kind(k) => {
                let kind = self.d.kinds.get(&k).map(|e| &e.value);
                match kind {
                    Some(kind) => self.class(d, Some((k.clone(), kind))),
                    None => String::new(),
                }
            }
            // a value is a statement of its file, never a declaration of it
            DeclKind::Value => String::new(),
        }
    }

    fn function(&mut self, d: &Decl) -> String {
        self.gap = None;
        let doc = self.inner_doc.take();
        self.doc_summary = None;
        self.doc_params.clear();
        self.modifiers(&d.words, false);
        let decorators = self.decorators(&d.decorators, false);
        let generics = self.generics(&d.generics, &d.generic_bounds, d.span);
        let export = self.export();
        let name = self.decl_names.get(&d.name.name).cloned().unwrap_or_else(|| d.name.name.clone());
        let (decor, deco_args) = self.decor(&d.decorators);
        let params_list = self.params_data(&d.params.as_ref().map(|p| p.list.clone()).unwrap_or_default(), false);
        let ret_info = self.type_info(d.ret.as_ref());
        let (params, ret, is_async, generator, body) = self.callable(d);
        let body = self.monitored(body, &d.name.name, d.span, is_async, generator);
        let public_names = self.public_names("function", d.params.as_ref().map(|p| p.list.as_slice()).unwrap_or_default(), d.span);
        self.tpl(
            "function",
            Ctx::new()
                .set("public_names", public_names)
                .value("decor", decor)
                .value("deco_args", deco_args)
                .value("params_list", params_list)
                .value("ret_info", ret_info)
                .set("name", name)
                .set("generics", generics)
                .set("params", params)
                .opt("ret", ret)
                .flag("async", is_async)
                .flag("generator", generator)
                .set("body", body)
                .set("export", export)
                .opt("doc", doc)
                .set("decorators", decorators),
            d.span,
        )
    }

    /// Parameters, return type, async and generator flags and body of a function or method.
    fn callable(&mut self, d: &Decl) -> (String, Option<String>, bool, bool, String) {
        let (stmts, expr): (Vec<Stmt>, Option<&Expr>) = match &d.body {
            Body::Block(b) => (b.stmts.clone(), None),
            Body::Expr(e) => (Vec::new(), Some(e)),
            _ => (Vec::new(), None),
        };
        let params: Vec<Param> = d.params.as_ref().map(|p| p.list.clone()).unwrap_or_default();
        let is_async = d.is_async || analysis::awaits_block(&stmts) || expr.is_some_and(analysis::awaits_expr);
        let void_word = d.words.iter().any(|w| self.d.modifiers.get(&w.name).is_some_and(|m| m.value.void));
        // a body with `yield` is a generator: its return type is the type of each value
        let generator = analysis::yields_block(&stmts);
        let returns = !void_word && !generator && d.ret.as_ref().is_none_or(|t| !is_void(t));
        let ctx = if generator || void_word { FnCtx::default() } else { self.fn_ctx_for(d.ret.as_ref(), false) };
        self.fn_ctx.push(ctx);
        self.fn_names.push(d.name.name.clone());
        self.frames.push(Frame::default());
        let saved_globals = std::mem::take(&mut self.global_names);
        let saved_inits = std::mem::take(&mut self.default_inits);
        // (a kind's method keeps its names: its framework may read them)
        let plain = d.decorators.is_empty()
            && !self.module.as_ref().is_some_and(|m| matches!(self.decl_info(&m.name).map(|i| &i.kind), Some(DeclKind::Kind(_))));
        self.body_of_params = plain.then_some(d.span);
        let rendered_params = self.params(&params, false, d.span);
        self.doc_params.clear(); // the method's own: never a lambda's of its body
        let inits = std::mem::replace(&mut self.default_inits, saved_inits);
        let ret = if generator {
            d.ret.as_ref().and_then(|t| {
                let inner = self.ty(t);
                let key = if is_async { "async_generator" } else { "generator" };
                self.type_tpl(key, Ctx::new().set("type", inner), d.span)
            })
        } else {
            self.ret_type(d.ret.as_ref(), is_async, d.span)
        };
        let body = match expr {
            Some(e) => self.with_pending(|s| {
                let v = s.tail_expr(e, &Tail::Return);
                s.tpl("return", Ctx::new().set("value", v), e.span)
            }),
            None => {
                // a function's body is the outermost block a lazy import can go to
                let marking = std::mem::replace(&mut self.lazy.marking, true);
                let body = self.body(&stmts, returns);
                self.lazy.marking = marking;
                body
            }
        };
        let body = if inits.is_empty() { body } else { format!("{}\n{body}", inits.join("\n")) };
        let globals = std::mem::replace(&mut self.global_names, saved_globals);
        let body = if globals.is_empty() || !self.has("global_decl") {
            body
        } else {
            let line = self.tpl("global_decl", Ctx::new().set("names", globals.join(", ")), d.span);
            format!("{line}\n{body}")
        };
        self.frames.pop();
        self.fn_names.pop();
        self.fn_ctx.pop();
        (rendered_params, ret, is_async, generator, body)
    }

    fn ret_type(&mut self, ret: Option<&Type>, is_async: bool, span: Span) -> Option<String> {
        match (ret, is_async) {
            (Some(t), false) => Some(self.ty(t)),
            (Some(t), true) => {
                let inner = self.ty(t);
                self.type_tpl("async", Ctx::new().set("type", inner), span)
            }
            (None, _) => None,
        }
    }

    /// Parameters of a callee declared in this file: `fn`, `Module`, `Module.method`, `method`.
    /// Whether a callee is a kind whose named parameters are one object (`named_params`: React's props).
    fn takes_props(&self, callee: &Expr) -> bool {
        let ExprKind::Name(n) = &callee.kind else { return false };
        let out = self.decl_names.get(n).cloned().unwrap_or_else(|| n.clone());
        self.decls.get(&out).is_some_and(|i| match &i.kind {
            DeclKind::Kind(k) => self.d.kinds.get(k).is_some_and(|e| e.value.named_params),
            _ => false,
        })
    }

    fn callee_params(&self, callee: &Expr) -> Option<Vec<Param>> {
        match &callee.kind {
            ExprKind::Name(n) => {
                // a variable that holds a function (`withTax = taxer(1.21)`): the parameters of its type
                if self.lookup_local(n).is_some() {
                    return match self.static_type(callee)?.kind {
                        TypeKind::Func { params, .. } => Some(params),
                        _ => None,
                    };
                }
                let out = self.decl_names.get(n).cloned().unwrap_or_else(|| n.clone());
                self.decls.get(&out).map(|i| i.params.clone())
            }
            ExprKind::Member { object, name, .. } => {
                // `Module.method(...)` or `Module(...).method(...)`
                let module = match &object.kind {
                    ExprKind::Name(m) => Some(m),
                    ExprKind::Call { callee, .. } => match &callee.kind {
                        ExprKind::Name(m) => Some(m),
                        _ => None,
                    },
                    _ => None,
                }?;
                let out = self.decl_names.get(module).cloned().unwrap_or_else(|| module.clone());
                if let Some(ps) = self.decls.get(&out).and_then(|i| i.methods.get(&name.name).cloned()) {
                    return Some(ps);
                }
                // `repo.all(...)` where `repo` is a field or variable typed with a declaration of the project
                let t = self.static_type(object)?;
                let TypeKind::Named { name: tn, .. } = &strip_nullable(t).kind else { return None };
                self.decl_info(tn).and_then(|i| i.methods.get(&name.name).cloned())
            }
            _ => None,
        }
    }

    /// N0122: a required parameter after one with a value (Python and Dart refuse it, and a call could not leave
    /// the optional one out). Named parameters have no order.
    fn param_order(&mut self, params: &[Param]) {
        let mut with_value: Option<&Param> = None;
        for p in params.iter().filter(|p| !p.named) {
            if p.optional || p.default.is_some() {
                with_value.get_or_insert(p);
            } else if let Some(o) = with_value {
                let (q, o) = (&p.name.name, &o.name.name);
                let msg = format!("'{q}' is required and comes after '{o}', which has a value: move '{q}' before '{o}' (the parameters with a value go last), and a call that passes '{o}' by its place passes it by name");
                self.error(codes::REQUIRED_AFTER_OPTIONAL, p.name.span, msg);
                return;
            }
        }
    }

    fn params(&mut self, params: &[Param], ctor: bool, span: Span) -> String {
        let base_key = if ctor { "ctor_param" } else { "param" };
        let group_optional = self.has("params_optional_group");
        let group_named = self.has("params_named_group");
        let mut positional = Vec::new();
        let mut optional = Vec::new();
        let mut named = Vec::new();
        // a parameter its function never reads, where the target marks one (`[options] unused_param_prefix`): the
        // name is written once in the whole declaration (never: a parameter the compiler adds, which its body reads)
        let body = self.body_of_params.take().filter(|_| !self.d.options.unused_param_prefix.is_empty());
        for p in params {
            let unused = !ctor
                && !p.named
                && p.name.name != "_"
                && body.is_some_and(|b| self.source.get(b.start..b.end).is_some_and(|src| count_word(src, &p.name.name) == 1));
            let name = match (ctor, unused) {
                (true, _) => p.name.name.clone(),
                (false, true) => {
                    let out = format!("{}{}", self.d.options.unused_param_prefix, p.name.name);
                    self.declare_as(&p.name.name, out)
                }
                (false, false) => self.declare_param(&p.name.name),
            };
            if !ctor
                && let Some(t) = &p.ty
                && let Some(f) = self.frames.last_mut()
            {
                f.types.insert(p.name.name.clone(), t.clone());
                if p.optional {
                    f.optional.insert(p.name.name.clone());
                }
            }
            let mut ty = p.ty.as_ref().map(|t| self.ty(t));
            if p.optional
                && self.d.options.optional_params_nullable
                && let Some(t) = &ty
            {
                ty = self.type_tpl("nullable", Ctx::new().set("type", t.clone()), p.span);
            }
            // `xs: int[] = []`: a new list at every call. Where a default is made once (Python) or must be a
            // constant (Dart), the parameter may be null and the function gives it the value (`default_init`)
            let mut optional_param = p.optional;
            if !ctor
                && self.has("default_init")
                && let Some(e) = &p.default
                && matches!(e.kind, ExprKind::List(_) | ExprKind::Object(_))
            {
                let value = self.expr(e).0;
                let line = self.tpl("default_init", Ctx::new().set("name", &name).set("value", value), p.span);
                self.default_inits.push(line);
                optional_param = true;
                if !p.optional
                    && let Some(t) = &ty
                {
                    ty = self.type_tpl("nullable", Ctx::new().set("type", t.clone()), p.span);
                }
            }
            let default = p.default.as_ref().filter(|e| !self.omitted_default(e) && !(optional_param && !p.optional)).map(|e| {
                let text = self.expr_as(e, p.ty.as_ref());
                if self.d.options.const_collection_defaults && matches!(e.kind, ExprKind::List(_) | ExprKind::Object(_))
                {
                    format!("const {text}")
                } else {
                    text
                }
            });
            let decorators = self.decorators(&p.decorators, true);
            // the decorators a template reads (`@min(1) count: int`): `decor.min.arg`, as a field's
            let (decor, _) = self.decor(&p.decorators);
            // its `@param` text of the method's doc comment, as a literal of the target (a schema's description)
            let doc_text = self.doc_params.iter().find(|(n, _)| *n == p.name.name).map(|(_, t)| t.trim().to_string());
            let doc_literal = doc_text.filter(|t| !t.is_empty()).map(|t| self.string(&[StrPiece::Text(t)]));
            let required = p.named && !p.optional && p.default.is_none();
            let key = if ctor && self.super_params.contains(&p.name.name) {
                "super_param"
            } else if ctor && self.inherited_params.contains(&p.name.name) {
                "param"
            } else {
                base_key
            };
            let text = self.tpl(
                key,
                Ctx::new()
                    .set("name", name)
                    .opt("type", ty)
                    .opt("default", default.clone())
                    .flag("optional", optional_param)
                    .flag("named", p.named)
                    .flag("required", required)
                    .flag("decorated", !p.decorators.is_empty() || doc_literal.is_some())
                    .value("decor", decor)
                    .opt("doc_literal", doc_literal)
                    .set("decorators", decorators),
                p.span,
            );
            if p.named && group_named {
                named.push(text);
            } else if (optional_param || p.default.is_some()) && group_optional {
                optional.push(text);
            } else if !optional.is_empty() && group_optional {
                // a required parameter after optional ones: no grouping possible, keep the order
                positional.append(&mut optional);
                positional.push(text);
            } else {
                positional.push(text);
            }
        }
        let mut parts = positional;
        if !optional.is_empty() {
            let inner = optional.join(", ");
            parts.push(self.tpl("params_optional_group", Ctx::new().set("params", inner), span));
        }
        if !named.is_empty() {
            let inner = named.join(", ");
            parts.push(self.tpl("params_named_group", Ctx::new().set("params", inner), span));
        }
        let grouped = parts.last().is_some_and(|p| p.ends_with([']', '}'])) && (group_optional || group_named);
        let joined = self.join_items(&parts, 16);
        // one parameter per line: no comma follows a closing group (`[int? b],` is not Dart)
        match joined.strip_suffix(",\n") {
            Some(without) if grouped => format!("{without}\n"),
            _ => joined,
        }
    }

    fn enum_decl(&mut self, d: &Decl) -> String {
        let Body::Members(members) = &d.body else {
            return String::new();
        };
        self.check_annotations_written(&d.decorators, self.find_template("enum"), "an enum");
        let mut items = Vec::new();
        let mut value_type = None;
        // in a string enum, an item without a value takes its own name: `user` → user('user')
        let string_values = members.iter().any(
            |m| matches!(m, Member::EnumItem(e) if matches!(e.args.first().map(|a| &a.kind), Some(ExprKind::Str(_)))),
        );
        for m in members {
            let Member::EnumItem(e) = m else { continue };
            let own_name = Expr { span: e.span, kind: ExprKind::Str(vec![StrPiece::Text(e.name.name.clone())]) };
            let arg = e.args.first().or(if string_values { Some(&own_name) } else { None });
            let value = arg.map(|a| {
                if value_type.is_none() {
                    value_type = Some(match &a.kind {
                        ExprKind::Str(_) => "string",
                        ExprKind::Number(n) if n.kind == NumberKind::Float => "double",
                        ExprKind::Number(_) => "int",
                        ExprKind::Bool(_) => "boolean",
                        _ => "dynamic",
                    });
                }
                self.expr(a).0
            });
            let item = self.tpl("enum_item", Ctx::new().set("name", &e.name.name).opt("value", value), e.span);
            items.push(self.with_doc(e.span.start, item));
        }
        let value_type = value_type.map(|t| {
            let t = Type { span: d.span, kind: TypeKind::Named { name: t.into(), args: Vec::new() } };
            self.ty(&t)
        });
        let export = self.export();
        self.tpl(
            "enum",
            Ctx::new()
                .set("name", &d.name.name)
                .set("items", items.join(",\n"))
                .value("items_list", Value::List(items.iter().map(|i| Value::str(i.clone())).collect()))
                .set("export", export)
                .flag("values", value_type.is_some())
                .opt("value_type", value_type),
            d.span,
        )
    }

    fn interface(&mut self, d: &Decl) -> String {
        self.modifiers(&d.words, false);
        let Body::Members(members) = &d.body else {
            return String::new();
        };
        let mut lines = Vec::new();
        for m in members {
            let text = match m {
                Member::Field(f) => {
                    let ty = f.ty.as_ref().map(|t| self.ty(t)).unwrap_or_default();
                    self.tpl(
                        "interface_field",
                        Ctx::new().set("name", &f.name.name).set("type", ty).flag("optional", f.optional),
                        f.span,
                    )
                }
                Member::Method(md) => {
                    self.frames.push(Frame::default());
                    let params = md.params.as_ref().map(|p| self.params(&p.list, false, md.span)).unwrap_or_default();
                    self.frames.pop();
                    let ret = self.ret_type(md.ret.as_ref(), md.is_async, md.span);
                    let generics = self.generics(&md.generics, &md.generic_bounds, md.span);
                    self.tpl(
                        "interface_method",
                        Ctx::new()
                            .set("name", &md.name.name)
                            .set("generics", generics)
                            .set("params", params)
                            .opt("ret", ret)
                            .flag("async", md.is_async),
                        md.span,
                    )
                }
                _ => continue,
            };
            lines.push(self.with_doc(m.span().start, mark(m.span().start, text)));
        }
        let mut extends: Vec<String> = Vec::new();
        for t in d.bases.iter().chain(d.implements.iter()) {
            extends.push(self.ty(t));
        }
        let generics = self.generics(&d.generics, &d.generic_bounds, d.span);
        let decorators = self.decorators(&d.decorators, false);
        let export = self.export();
        self.tpl(
            "interface",
            Ctx::new()
                .set("name", &d.name.name)
                .set("generics", generics)
                .set("extends", extends.join(", "))
                .set("members", lines.join("\n"))
                .set("decorators", decorators)
                .set("export", export),
            d.span,
        )
    }

    /// A module with code: a class, or a dialect kind (`stateless`, `controller`...).
    fn class(&mut self, d: &Decl, kind: Option<(String, &'a Kind)>) -> String {
        let class_doc = self.inner_doc.take();
        let modifiers = self.modifiers(&d.words, kind.is_some());
        let is_abstract = d.words.iter().any(|w| w.name == "abstract");
        let members: Vec<Member> = match &d.body {
            Body::Members(m) => m.clone(),
            _ => Vec::new(),
        };
        if members.iter().any(|m| matches!(m, Member::EnumItem(_))) {
            for m in &members {
                if let Member::EnumItem(e) = m {
                    self.error(
                        codes::ENUM_SYNTAX,
                        e.span,
                        format!(
                            "'{}' looks like an enum item, but '{}' also has fields or methods",
                            e.name.name, d.name.name
                        ),
                    );
                }
            }
        }
        let prev_kind_syntax = self.kind_syntax;
        let prev_kind = self.cur_kind;
        let prev_type_params =
            std::mem::replace(&mut self.type_params, d.generics.iter().map(|g| g.name.clone()).collect());
        let prev_owner = std::mem::replace(&mut self.owner, d.name.name.clone());
        let prev_provided = std::mem::take(&mut self.provided);
        let prev_needs = std::mem::take(&mut self.provided_needs);
        // the kind is known before the declaration's own decorators are read (N0314)
        let prev_kind_name =
            std::mem::replace(&mut self.kind_name, kind.as_ref().map(|(n, _)| n.clone()).unwrap_or_default());
        let (owner_decor, _) = self.decor(&d.decorators);
        let prev_owner_decor = std::mem::replace(&mut self.owner_decor, owner_decor);
        self.cur_kind = kind.as_ref().map(|(_, k)| *k);
        // the kind reads the program's declarations of some kinds with a template (tests: inject<X>())
        if let Some((_, k)) = &kind
            && let Some((tpl, kinds)) = &k.provide
        {
            let names: Vec<String> = self
                .decl_names
                .iter()
                .filter(|(_, out)| {
                    matches!(self.decls.get(*out).map(|i| &i.kind), Some(DeclKind::Kind(dk)) if kinds.contains(dk))
                })
                .map(|(src, _)| src.clone())
                .collect();
            for n in names {
                self.provided.insert(n, tpl.clone());
            }
        }
        if let Some((kname, k)) = &kind
            && let Some(w) = &k.works_on
        {
            self.check_works_on(d, kname, w);
        }
        // decorators that provide objects to the declaration: @provider([CounterManager])
        for dec in &d.decorators {
            // `provider` = every argument of @provider; `screen.providers` = the argument providers of @screen
            for (key, tpl) in &self.d.provide.clone() {
                let (name, arg) = key.split_once('.').map_or((key.as_str(), None), |(n, a)| (n, Some(a)));
                if name != dec.name {
                    continue;
                }
                for a in dec.args.iter().flatten() {
                    if arg.is_some_and(|arg| a.name.as_ref().is_none_or(|n| n.name != arg)) {
                        continue;
                    }
                    let items = match &a.value.kind {
                        ExprKind::List(items) => items.clone(),
                        _ => vec![a.value.clone()],
                    };
                    for i in items {
                        if let ExprKind::Name(n) = &i.kind {
                            self.provided.insert(n.clone(), tpl.clone());
                            if let Some(needs) = self.d.provide_needs.get(key) {
                                self.provided_needs.insert(n.clone(), needs.clone());
                            }
                        }
                    }
                }
            }
        }
        if let Some((kname, k)) = &kind {
            for m in &members {
                let Member::Method(md) = m else { continue };
                if k.sealed.contains(&md.name.name) {
                    self.error(
                        codes::KIND_SEALED_MEMBER,
                        md.name.span,
                        format!(
                            "'{}' is the runtime's own member of every {kname} (it would be replaced): give the method another name",
                            md.name.name
                        ),
                    );
                }
                if !k.methods.is_empty() && !k.methods.contains(&md.name.name) {
                    self.error(
                        codes::KIND_METHOD_NOT_ALLOWED,
                        md.name.span,
                        format!(
                            "'{kname} {}' can only have the method(s) {}; move '{}' to another declaration",
                            d.name.name,
                            k.methods.join(", "),
                            md.name.name
                        ),
                    );
                }
                if k.needs_body && matches!(md.body, Body::None) {
                    self.error(
                        codes::KIND_METHOD_BODY,
                        md.name.span,
                        format!(
                            "'{}' of '{kname} {}' has no body: write it as an alias of a use case (`{}() = UseCase.exec`) or give it one",
                            md.name.name, d.name.name, md.name.name
                        ),
                    );
                }
                if let Some(dec) = &k.state_value
                    && !matches!(md.body, Body::None)
                {
                    self.check_state_value(md, dec);
                }
                if !k.returns.is_empty() {
                    let ok = matches!(&md.ret, Some(Type { kind: TypeKind::Named { name, .. }, .. }) if k.returns.contains(name));
                    let want = k.returns.join(" or ");
                    if !ok {
                        self.error(
                            codes::KIND_RETURN_TYPE,
                            md.name.span,
                            format!(
                                "every method of '{kname} {}' returns {want}<...>: '{}' does not",
                                d.name.name, md.name.name
                            ),
                        );
                    }
                }
            }
        }
        if let Some((_, k)) = &kind {
            self.kind_syntax = Some(&k.syntax);
            for req in &k.requires {
                let present = members.iter().any(|m| matches!(m, Member::Method(md) if &md.name.name == req));
                if !present {
                    let (name, _) = kind.as_ref().unwrap();
                    self.error(
                        codes::KIND_REQUIRES_MEMBER,
                        d.name.span,
                        format!("'{name} {}' needs a '{req}' method", d.name.name),
                    );
                }
            }
        }
        // constructor: a `(params)` member, or the header's parameters
        let ctor_member = members.iter().find_map(|m| if let Member::Ctor(c) = m { Some(c.clone()) } else { None });
        let ctor_params: Vec<Param> = match (&ctor_member, &d.params) {
            (Some(c), _) => c.params.list.clone(),
            (None, Some(p)) => p.list.clone(),
            _ => Vec::new(),
        };
        let field_names: HashSet<String> = members
            .iter()
            .filter_map(|m| if let Member::Field(f) = m { Some(f.name.name.clone()) } else { None })
            .collect();
        let mut member_names: HashSet<String> = field_names.clone();
        member_names.extend(
            members.iter().filter_map(|m| if let Member::Method(md) = m { Some(md.name.name.clone()) } else { None }),
        );
        member_names.extend(ctor_params.iter().map(|p| p.name.name.clone()));
        if let Some((_, k)) = &kind {
            member_names.extend(k.members.iter().cloned());
        }
        // members inherited from bases declared in this file or in the dialect's type definitions; a base
        // known by neither makes the module open (its members are unknown)
        let pending: Vec<String> = d
            .bases
            .iter()
            .chain(d.clauses.iter().flat_map(|c| c.types.iter()))
            .filter_map(|t| if let TypeKind::Named { name, .. } = &t.kind { Some(name.clone()) } else { None })
            .collect();
        let (inherited, all_known) = self.inherited_members_known(pending);
        let inherited_only: HashSet<String> = inherited.difference(&member_names).cloned().collect();
        member_names.extend(inherited);
        let open = !all_known;
        // the classes a kind extends (`inherits`) and the class every class extends (`implicit_base`)
        let mut implicit: Vec<String> = kind.as_ref().map(|(_, k)| k.inherits.clone()).unwrap_or_default();
        if !self.d.options.implicit_base.is_empty() {
            implicit.push(self.d.options.implicit_base.clone());
        }
        // the classes whose methods an override may have to call (`must_call_super`)
        let mut super_bases = implicit.clone();
        let implicit_members = self.inherited_members(implicit);
        member_names.extend(implicit_members.iter().cloned());
        // the constructor's parameters are locals of the code written for it (`self.note = note`), and the module's
        // members are its own (`def call(self)`): never the function of another file named the same
        for name in ctor_params.iter().map(|p| &p.name.name).chain(member_names.iter()) {
            let out = self.escape(name);
            self.local_names.insert(out);
        }
        let mut ctor_defaults = HashMap::new();
        for p in &ctor_params {
            if let Some(e) = p.default.as_ref().filter(|e| !self.omitted_default(e)) {
                let written = self.expr_as(e, p.ty.as_ref());
                ctor_defaults.insert(p.name.name.clone(), written);
            }
        }
        let prev_module = self.module.replace(ModCtx {
            name: d.name.name.clone(),
            members: member_names,
            ctor_params: ctor_params.iter().map(|p| p.name.name.clone()).collect(),
            ctor_defaults,
            param_access: kind.as_ref().and_then(|(_, k)| k.param_access.clone()),
            open,
            inherited: inherited_only,
        });
        let mut overrides: Vec<String> = kind.as_ref().map(|(_, k)| k.overrides.clone()).unwrap_or_default();
        overrides.extend(implicit_members);
        // members of bases declared in this file: extended classes (override) and interfaces
        let named = |t: &Type| {
            if let TypeKind::Named { name, .. } = &t.kind { Some(name.clone()) } else { None }
        };
        let (iface_bases, class_bases): (Vec<&Type>, Vec<&Type>) =
            d.bases.iter().partition(|b| self.base_is_interface(b));
        let extends_class = !class_bases.is_empty();
        super_bases.extend(class_bases.iter().filter_map(|t| named(t)));
        // a mixin (`with M`) is closer than the classes: it is looked at last-in, first-out
        super_bases.extend(d.clauses.iter().flat_map(|c| c.types.iter()).filter_map(named));
        let base_members = self.inherited_members(class_bases.into_iter().filter_map(named).collect());
        overrides.extend(base_members.iter().cloned());
        // a constructor parameter named like a member of the base is that member: a plain parameter
        // (passed with super(...)), not a new field
        self.inherited_params =
            ctor_params.iter().map(|p| p.name.name.clone()).filter(|n| base_members.contains(n)).collect();
        let interface_members =
            self.inherited_members(iface_bases.into_iter().chain(d.implements.iter()).filter_map(named).collect());

        // fields declared for constructor parameters (targets that need them)
        let ctor_param_names: HashSet<String> = ctor_params.iter().map(|p| p.name.name.clone()).collect();
        let mut parts: Vec<(bool, String)> = Vec::new(); // (is_field, code)
        if self.d.options.declare_ctor_fields && kind.is_none() {
            for p in &ctor_params {
                if field_names.contains(&p.name.name) || self.inherited_params.contains(&p.name.name) {
                    continue;
                }
                // the template makes an optional one nullable (`optional`): `id?: int` → `int? id`, `id: int | None`
                let ty = p.ty.as_ref().map(|t| self.ty(t));
                let text = self.tpl(
                    "field",
                    Ctx::new()
                        .set("name", &p.name.name)
                        .opt("type", ty)
                        .set("default", "")
                        .flag("optional", p.optional)
                        .set("modifiers", "")
                        .set("decorators", "")
                        .flag("uninitialized", false),
                    p.span,
                );
                parts.push((true, text));
            }
        }

        let out_name = match &kind {
            Some((_, k)) => match &k.rename {
                Some(r) => r.render(&Ctx::new().set("name", &d.name.name).into_value()),
                None => d.name.name.clone(),
            },
            None => d.name.name.clone(),
        };
        let mut ctor_pos: Option<usize> = None;
        let mut ctor_text: Option<String> = None;
        let mut fields_list = Vec::new();
        let mut statics: Vec<String> = Vec::new();
        // the fields of an exact type (`bigint`, `bigdouble`, nullable or not): a template names them together
        let mut exact_fields = Vec::new();
        let mut fields_required = false;
        let mut field_inits: Vec<(String, String)> = Vec::new();
        let mut deferred_ctor = None;
        let mut methods_list = Vec::new();
        let mut method_parts = Vec::new();
        for m in &members {
            match m {
                Member::Field(f) => {
                    if ctor_param_names.contains(&f.name.name) && !self.d.options.declare_ctor_fields {
                        continue; // the constructor parameter declares it
                    }
                    let mods = self.modifiers(&f.words, false);
                    // a static field is the class's, whatever the kind: never set by a constructor, read from JSON or
                    // compared, and written as the language writes it, not as the kind writes its own fields
                    let is_static = f.words.iter().any(|w| w.name == "static");
                    let kind_syntax = self.kind_syntax;
                    if is_static {
                        self.kind_syntax = None;
                    }
                    self.decor_exact = f.ty.as_ref().map(|t| strip_nullable(t.clone())).as_ref().and_then(num_kind_of).filter(|k| k.is_big());
                    let decorators = self.decorators(&f.decorators, false);
                    let decor_exact = self.decor_exact.take();
                    let ty = f.ty.as_ref().map(|t| self.ty(t));
                    let type_nullable = if f.ty.as_ref().is_some_and(|t| matches!(t.kind, TypeKind::Nullable(_))) {
                        ty.clone()
                    } else {
                        ty.clone().and_then(|t| self.type_tpl("nullable", Ctx::new().set("type", t), f.span))
                    };
                    if let (Some(t), Some(v)) = (&f.ty, &f.default) {
                        self.check_value_type(t, v);
                    }
                    let default =
                        f.default.as_ref().filter(|e| !self.omitted_default(e)).map(|e| self.expr_as(e, f.ty.as_ref()));
                    // a subclass without its own constructor keeps its defaults in the class: a generated
                    // constructor would hide the inherited one
                    // a kind with its own field template writes its fields itself
                    let in_init = self.d.options.init_fields
                        && !is_static
                        && self.kind_syntax.is_none_or(|m| !m.contains_key("field"))
                        // `nick?: string` starts as null: an attribute never set does not exist in Python
                        && (f.default.is_some() || f.optional)
                        && (!extends_class || !ctor_params.is_empty() || ctor_member.is_some());
                    if in_init {
                        let value = default.clone().unwrap_or_else(|| self.plain("null", f.span));
                        field_inits.push((f.name.name.clone(), value));
                    }
                    let uninitialized = f.default.is_none() && !f.optional && !ctor_param_names.contains(&f.name.name);
                    let tinfo = self.type_info(f.ty.as_ref());
                    self.decor_exact = decor_exact;
                    let (decor, _) = self.decor(&f.decorators);
                    self.decor_exact = None;
                    self.check_field_rules(f, &field_names);
                    // `@Name` without parentheses and PascalCase names a class (Dart: a JSON converter)
                    let class_decorator = f
                        .decorators
                        .iter()
                        .find(|d| d.args.is_none() && d.name.starts_with(|c: char| c.is_ascii_uppercase()))
                        .map(|d| d.name.clone());
                    // the converter gives its own sample value (`sample() T`) for generated tests
                    let converter_sample = class_decorator
                        .as_ref()
                        .is_some_and(|c| self.decl_info(c).is_some_and(|i| i.methods.contains_key("sample")));
                    if !f.optional && default.is_none() && !is_static {
                        fields_required = true;
                    }
                    let is_exact = decor_exact.is_some();
                    let field_ctx =
                        Ctx::new()
                            .value("tinfo", tinfo)
                            .value("decor", decor.clone())
                            .set("decorators", decorators.clone())
                            .opt("class_decorator", class_decorator)
                            .flag("converter_sample", converter_sample)
                            .set("name", &f.name.name)
                            .opt("type", ty.clone())
                            .opt("type_nullable", type_nullable)
                            // `note: string? = null` where the target writes no null default: still not required
                            .flag("null_default", default.is_none() && f.default.as_ref().is_some_and(|e| matches!(e.kind, ExprKind::Null)))
                            .opt("default", default.clone())
                            .flag("optional", f.optional)
                            .into_value();
                    if is_exact && !is_static {
                        exact_fields.push(field_ctx.clone());
                    }
                    if !is_static {
                        fields_list.push(field_ctx);
                    }
                    let field_tinfo = self.type_info(f.ty.as_ref());
                    let text = self.tpl(
                        "field",
                        Ctx::new()
                            .set("name", &f.name.name)
                            .opt("type", ty)
                            .opt("default", default)
                            .flag("optional", f.optional)
                            .set("modifiers", mods)
                            .set("decorators", decorators)
                            .value("decor", decor)
                            .flag("override", overrides.contains(&f.name.name))
                            .flag("uninitialized", uninitialized)
                            .value("tinfo", field_tinfo)
                            .flag("decorated", !f.decorators.is_empty())
                            .flag("in_init", in_init)
                            .flag("static", is_static)
                            .set("owner", &out_name)
                            .value("owner_decor", self.owner_decor.clone()),
                        f.span,
                    );
                    self.kind_syntax = kind_syntax;
                    let text = self.with_doc(f.span.start, mark(f.span.start, text));
                    if is_static {
                        statics.push(text.clone());
                    }
                    parts.push((true, text));
                }
                Member::Ctor(c) => {
                    if ctor_pos.is_none() && self.d.options.init_fields {
                        // after every field: the constructor sets the ones with a default
                        ctor_pos = Some(parts.len());
                        deferred_ctor = Some(c.clone());
                    } else if ctor_pos.is_none() {
                        ctor_pos = Some(parts.len());
                        // rendered here, in source order, so its comments stay with it
                        let pre = self.doc_before(c.span.start);
                        let text = self.constructor(&out_name, &ctor_params, c.body.as_ref(), extends_class, c.span);
                        ctor_text = Some(attach(pre, text));
                    }
                }
                Member::Method(md) => {
                    let pre = self.doc_into(md.span.start);
                    let with_super = if overrides.contains(&md.name.name) {
                        self.must_call_super(&super_bases, &md.name.name).and_then(|at| with_super_call(md, at))
                    } else {
                        None
                    };
                    let md = with_super.as_ref().unwrap_or(md);
                    let text = self.method(
                        md,
                        overrides.contains(&md.name.name),
                        interface_members.contains(&md.name.name),
                        is_abstract,
                    );
                    let data =
                        self.last_method.take().unwrap_or_else(|| Ctx::new().set("name", &md.name.name).into_value());
                    methods_list.push(data);
                    let text = attach(pre, text);
                    method_parts.push(text.clone());
                    parts.push((false, text));
                }
                Member::EnumItem(_) => {}
            }
        }
        if let Some(sum) = self.summaries.last_mut()
            && sum.name == out_name_for_summary(&d.name.name, &self.decl_names)
        {
            sum.fields = Value::List(fields_list.clone());
            sum.methods = Value::List(methods_list.clone());
        }
        if let Some(c) = deferred_ctor {
            let pre = self.doc_before(c.span.start);
            self.ctor_inits = field_inits.clone();
            let text = self.constructor(&out_name, &ctor_params, c.body.as_ref(), extends_class, c.span);
            ctor_text = Some(attach(pre, text));
        }
        let has_ctor = !ctor_params.is_empty()
            || ctor_member.as_ref().is_some_and(|c| c.body.is_some())
            || !field_inits.is_empty();
        if !has_ctor {
            ctor_text = None;
        } else if ctor_text.is_none() {
            // parameters written in the header: `User(name: string)`
            self.ctor_inits = field_inits;
            ctor_text = Some(self.constructor(&out_name, &ctor_params, None, extends_class, d.span));
        }
        let join = |parts: &[(bool, String)]| {
            let mut text = String::new();
            let mut prev_field = None;
            for (is_field, code) in parts {
                if let Some(pf) = prev_field {
                    text.push_str(if pf && *is_field { "\n" } else { "\n\n" });
                }
                text.push_str(code);
                prev_field = Some(*is_field);
            }
            text
        };
        let members_text_no_ctor = join(&parts);
        let mut with_ctor = parts.clone();
        if let Some(c) = ctor_text.as_ref().filter(|c| !c.trim().is_empty()) {
            // where it was written, or after the fields (a kind whose constructor template is empty has none)
            let pos = ctor_pos.unwrap_or_else(|| with_ctor.iter().position(|(f, _)| !f).unwrap_or(with_ctor.len()));
            with_ctor.insert(pos, (false, c.clone()));
        }
        let members_text = join(&with_ctor);
        let methods_code = method_parts.join("\n\n");

        // header
        let (extends, implements) = self.bases(d);
        let (clauses_text, clause_map) = self.clauses(d, kind.is_some());
        let generics = self.generics(&d.generics, &d.generic_bounds, d.span);
        let decorators = self.decorators(&d.decorators, false);
        let export = self.export();

        let result = match &kind {
            None => self.tpl(
                "class",
                Ctx::new()
                    .set("name", &out_name)
                    .set("generics", generics)
                    .set("extends", extends)
                    .set("implements", implements)
                    .set("clauses", clauses_text)
                    .value("clause", clause_map)
                    .set("modifiers", modifiers)
                    .set("decorators", decorators)
                    .set("export", export)
                    .set("members", members_text)
                    .opt("doc", class_doc.clone())
                    .flag("abstract", is_abstract),
                d.span,
            ),
            Some((kind_name, k)) => {
                if let Some(plugin) = self.disabled_plugin_of_kind(kind_name) {
                    let span = d.words.iter().find(|w| &w.name == kind_name).map_or(d.name.span, |w| w.span);
                    let msg = format!("the kind '{kind_name}' is not available: {}", self.plugin_hint(&plugin));
                    self.error(codes::PLUGIN_DISABLED, span, msg);
                }
                self.check_kind_writes(d, kind_name, k, !implements.is_empty());
                // constructor parameters for templates that write the constructor themselves
                let mut params_list = Vec::new();
                for p in &ctor_params {
                    let tinfo = self.type_info(p.ty.as_ref());
                    let (pdecor, _) = self.decor(&p.decorators);
                    let ty = p.ty.as_ref().map(|t| self.ty(t));
                    let default =
                        p.default.as_ref().filter(|e| !self.omitted_default(e)).map(|e| self.expr_as(e, p.ty.as_ref()));
                    let required = !p.optional && p.default.is_none();
                    params_list.push(
                        Ctx::new()
                            .set("name", &p.name.name)
                            .opt("type", ty)
                            .opt("default", default)
                            .flag("optional", p.optional)
                            .flag("named", p.named)
                            .flag("required", required)
                            .value("tinfo", tinfo)
                            .value("decor", pdecor)
                            .into_value(),
                    );
                }
                // a template that writes the fields itself writes the static ones with the methods
                let reads = |name: &str| k.template.used_vars().into_iter().any(|v| v.name == name);
                let methods_code = if statics.is_empty() || !reads("methods_code") || reads("members") || reads("body") {
                    methods_code
                } else {
                    let rest = if methods_code.is_empty() { String::new() } else { format!("\n\n{methods_code}") };
                    format!("{}{rest}", statics.join("\n"))
                };
                let params_text = self.params(&ctor_params, true, d.span);
                let (decor, deco_args) = self.decor(&d.decorators);
                let file_stem = self.file_path.rsplit('/').next().unwrap_or_default().to_string();
                let component = self.component();
                let ctx = Ctx::new()
                    .value("decor", decor)
                    .value("deco_args", deco_args)
                    .set("file", file_stem)
                    .set("project", self.project.map(|p| p.name.clone()).unwrap_or_default())
                    .set("kind", kind.as_ref().map(|(n, _)| n.clone()).unwrap_or_default())
                    .set("component", component)
                    .value("plugins", self.plugin_flags())
                    .value("package", self.package_values())
                    .set("name", &out_name)
                    .set("source_name", &d.name.name)
                    .set("class_name", &out_name)
                    .set("members", members_text_no_ctor)
                    .set("body", members_text)
                    .set("methods_code", methods_code)
                    // a field without `?` and without a default must be given to build the declaration
                    .flag("fields_required", fields_required)
                    .value("fields", Value::List(fields_list))
                    .value("exact_fields", Value::List(exact_fields))
                    .value("methods", Value::List(methods_list))
                    .set("params", params_text)
                    .value("params_list", Value::List(params_list))
                    // some constructor parameter has neither `?` nor a default: the declaration cannot be built without it
                    .flag("params_required", ctor_params.iter().any(|p| !p.optional && p.default.is_none()))
                    .opt("ctor", ctor_text)
                    .set("extends", extends)
                    .set("implements", implements)
                    .set("clauses", clauses_text)
                    .value("clause", clause_map)
                    .set("decorators", decorators)
                    .set("export", export)
                    .set("modifiers", modifiers)
                    .set("generics", generics)
                    .value("generic_list", generic_list(&d.generics))
                    .value("field_decor", field_decor(&members))
                    .opt("doc", class_doc.clone());
                let code = k.template.render(&ctx.into_value());
                // the kind's imports, for the names its template wrote
                for imp in &k.imports {
                    if contains_word(&code, imp) {
                        self.refs.insert(imp.clone());
                    }
                }
                code
            }
        };
        self.module = prev_module;
        self.inherited_params.clear();
        self.kind_syntax = prev_kind_syntax;
        self.cur_kind = prev_kind;
        self.kind_name = prev_kind_name;
        self.type_params = prev_type_params;
        self.owner = prev_owner;
        self.provided = prev_provided;
        self.provided_needs = prev_needs;
        self.owner_decor = prev_owner_decor;
        result
    }

    /// Members of the given declarations of this file and of everything they extend or implement.
    fn inherited_members(&self, pending: Vec<String>) -> HashSet<String> {
        self.inherited_members_known(pending).0
    }

    /// Members of the given classes and of everything they extend or implement, looked up in this file
    /// and in the dialect's type definitions (`[dialect] defs`). The flag says whether every class was
    /// found.
    fn inherited_members_known(&self, mut pending: Vec<String>) -> (HashSet<String>, bool) {
        let (mut out, mut seen, mut known) = (HashSet::new(), HashSet::new(), true);
        while let Some(b) = pending.pop() {
            if !seen.insert(b.clone()) {
                continue;
            }
            if let Some(info) = self.decl_names.get(&b).and_then(|o| self.decls.get(o)) {
                out.extend(info.members.iter().cloned());
                pending.extend(info.bases.iter().cloned());
            } else if let Some(def) = self.d.defs.get(&b) {
                out.extend(def.members.iter().cloned());
                pending.extend(def.supers.iter().cloned());
            } else {
                known = false;
            }
        }
        (out, known)
    }

    /// Where an override of `name` calls the overridden method, when a class of `bases` (or one they extend) says
    /// its overrides must (`must_call_super` of the type definitions).
    fn must_call_super(&self, bases: &[String], name: &str) -> Option<SuperCall> {
        let (mut pending, mut seen) = (bases.to_vec(), HashSet::new());
        while let Some(b) = pending.pop() {
            if !seen.insert(b.clone()) {
                continue;
            }
            if let Some(info) = self.decl_names.get(&b).and_then(|o| self.decls.get(o)) {
                pending.extend(info.bases.iter().cloned());
            } else if let Some(def) = self.d.defs.get(&b) {
                if let Some(at) = def.must_call_super.get(name) {
                    // the dialect's teardown list wins; the definitions' own position is the fallback
                    let last = self.d.options.super_call_last.iter().any(|n| n == name);
                    return Some(if last { SuperCall::Last } else { *at });
                }
                pending.extend(def.supers.iter().cloned());
            }
        }
        None
    }

    fn base_is_interface(&self, t: &Type) -> bool {
        matches!(&t.kind, TypeKind::Named { name, .. } if self.is_interface(name))
    }

    /// `: A, B` and `> I`: bases that are interfaces (of this file or of the type definitions) go to `implements`.
    fn bases(&mut self, d: &Decl) -> (String, String) {
        let mut extends = Vec::new();
        let mut implements = Vec::new();
        for b in &d.bases {
            let text = self.ty(b);
            if self.base_is_interface(b) {
                implements.push(text);
            } else {
                extends.push((text, b.span));
            }
        }
        for i in &d.implements {
            implements.push(self.ty(i));
        }
        let max = self.d.options.max_bases;
        if max > 0 && extends.len() > max {
            let span = extends[max].1;
            self.error(
                codes::SINGLE_BASE,
                span,
                format!(
                    "dialect '{}' can extend only {max} base; move the others to '>' if they are interfaces",
                    self.d.name
                ),
            );
        }
        (extends.into_iter().map(|(t, _)| t).collect::<Vec<_>>().join(", "), implements.join(", "))
    }

    /// `on String`, `with Flyer` → rendered text (for classes) and a map (for kind templates).
    fn clauses(&mut self, d: &Decl, in_kind: bool) -> (String, Value) {
        let mut text = String::new();
        let mut map = BTreeMap::new();
        for c in &d.clauses {
            let types: Vec<String> = c.types.iter().map(|t| self.ty(t)).collect();
            let joined = types.join(", ");
            map.insert(c.word.name.clone(), Value::str(joined.clone()));
            match self.d.clauses.get(&c.word.name) {
                Some(def) => {
                    text.push_str(&def.value.template.render(&Ctx::new().set("types", joined).into_value()));
                }
                None if in_kind => {} // the kind template reads it from `clause`
                None => {
                    let hint = closest(&c.word.name, self.d.clauses.keys().map(String::as_str))
                        .map(|s| format!("; did you mean '{s}'?"))
                        .unwrap_or_default();
                    self.error(
                        codes::UNKNOWN_CLAUSE,
                        c.word.span,
                        format!("'{}' is not a clause of dialect '{}'{hint}", c.word.name, self.d.name),
                    );
                }
            }
        }
        (text, Value::Map(map))
    }

    /// When the class extends another and the body does not start with `super(...)`, a target that
    /// needs it (TS) gets the dialect's optional `super_call` template as the first line.
    fn constructor(
        &mut self,
        class_name: &str,
        params: &[Param],
        body: Option<&Block>,
        extends_class: bool,
        span: Span,
    ) -> String {
        let calls_super = body.and_then(|b| b.stmts.first()).is_some_and(|s| {
            matches!(s, Stmt::Expr(Expr { kind: ExprKind::Call { callee, .. }, .. }) if matches!(callee.kind, ExprKind::Super))
        });
        // `super(name)` that passes the inherited parameters as they are, in order: with the dialect's
        // `super_param` template they become super parameters (Dart: `Dog(super.name, this.breed)`)
        let super_args: Option<Vec<String>> = body.and_then(|b| b.stmts.first()).and_then(|s| match s {
            Stmt::Expr(Expr { kind: ExprKind::Call { callee, args, .. }, .. })
                if matches!(callee.kind, ExprKind::Super) =>
            {
                args.iter()
                    .map(|a| match (&a.value.kind, &a.name, a.spread) {
                        (ExprKind::Name(n), None, false) => Some(n.clone()),
                        _ => None,
                    })
                    .collect()
            }
            _ => None,
        });
        let inherited_in_order: Vec<String> =
            params.iter().map(|p| p.name.name.clone()).filter(|n| self.inherited_params.contains(n)).collect();
        let use_super_params = self.has("super_param")
            && !inherited_in_order.is_empty()
            && super_args.as_ref() == Some(&inherited_in_order);
        self.super_params = if use_super_params { inherited_in_order.into_iter().collect() } else { HashSet::new() };
        self.fn_ctx.push(FnCtx::default());
        self.frames.push(Frame::default());
        let rendered = self.params(params, true, span);
        self.super_params.clear();
        // constructor parameters are fields: in the body they are members, not locals
        // a leading `super(...)` goes to the initializer list in targets that require it (Dart)
        let mut initializer = None;
        let mut super_stmt = None;
        let mut stmts: &[Stmt] = body.map_or(&[], |b| b.stmts.as_slice());
        if calls_super && let Some(Stmt::Expr(e)) = stmts.first() {
            // inside super(...) the parameters are the arguments themselves (`this` is not ready yet)
            self.frames.push(Frame::default());
            for p in params {
                self.declare_ctor_param(&p.name.name);
            }
            if use_super_params {
                // the arguments are already the super parameters
            } else if self.d.options.super_in_initializer {
                initializer = Some(self.expr(e).0);
            } else {
                super_stmt = Some(self.stmt(&stmts[0]));
            }
            self.frames.pop();
            stmts = &stmts[1..];
        }
        let mut body_text = if stmts.is_empty() { String::new() } else { self.body(stmts, false) };
        let mut inits: Vec<(String, String)> = Vec::new();
        if self.d.options.init_fields {
            let own = params.iter().filter(|p| !self.inherited_params.contains(&p.name.name));
            inits.extend(own.map(|p| (p.name.name.clone(), self.escape(&p.name.name))));
        }
        inits.append(&mut self.ctor_inits);
        if !inits.is_empty() && self.has("field_init") {
            let lines: Vec<String> = inits
                .into_iter()
                .map(|(n, v)| self.tpl("field_init", Ctx::new().set("name", self.escape(&n)).set("value", v), span))
                .collect();
            let i = lines.join("\n");
            body_text = if body_text.is_empty() { i } else { format!("{i}\n{body_text}") };
        }
        if let Some(call) = super_stmt {
            body_text = if body_text.is_empty() { call } else { format!("{call}\n{body_text}") };
        }
        if extends_class && !calls_super && self.has("super_call") {
            let call = self.tpl("super_call", Ctx::new(), span);
            body_text = if body_text.is_empty() { call } else { format!("{call}\n{body_text}") };
        }
        self.frames.pop();
        self.fn_ctx.pop();
        self.tpl(
            "constructor",
            Ctx::new()
                .set("class_name", class_name)
                .set("params", rendered)
                .set("body", body_text)
                .value("owner_decor", self.owner_decor.clone())
                .opt("initializer", initializer),
            span,
        )
    }

    /// `is_override`: replaces a member of an extended class (or a kind's `overrides`);
    /// `implements`: implements a member of an interface (Dart marks both with @override, TS only the first).
    fn method(&mut self, md: &Decl, is_override: bool, implements: bool, owner_abstract: bool) -> String {
        self.gap = None;
        let doc = self.inner_doc.take();
        // `doc_text` / `doc_literal` in `methods`: the description of the method (a tool's description)
        let doc_text = self.doc_summary.take();
        let doc_literal = doc_text.as_ref().map(|t| self.string(&[StrPiece::Text(t.clone())]));
        let method_awaits = md.is_async
            || self.cur_kind.is_some_and(|k| k.async_methods)
            || match &md.body {
                Body::Block(b) => analysis::awaits_block(&b.stmts),
                Body::Expr(e) => analysis::awaits_expr(e),
                _ => false,
            };
        // a kind whose methods return nothing (tests): as if they were written with `void`
        let void_md;
        let md = if self.cur_kind.is_some_and(|k| k.void_methods) && md.ret.is_none() {
            let mut m = md.clone();
            m.ret = Some(Type { span: md.span, kind: TypeKind::Named { name: "void".into(), args: Vec::new() } });
            void_md = m;
            &void_md
        } else {
            md
        };
        let modifiers = self.modifiers(&md.words, false);
        // a decorator's arguments see the method's parameters (`@on("chat.${workspace}")`): its template writes
        // them where the parameters are
        self.frames.push(Frame::default());
        for p in md.params.as_ref().map(|p| p.list.as_slice()).unwrap_or_default() {
            self.declare_param(&p.name.name);
        }
        let (decor, deco_args) = self.decor(&md.decorators);
        self.frames.pop();
        let mut params_list = self.params_data(&md.params.as_ref().map(|p| p.list.clone()).unwrap_or_default(), false);
        // `route`: the parameter is named in the route of a decorator (`@get(":id")`, `@get("/{id}")`)
        let in_route = route_params(&md.decorators);
        self.check_route_params(md);
        self.check_param_decorators(md);
        let written_by = if matches!(md.body, Body::None) { "method_signature" } else { "method" };
        self.check_annotations_written(&md.decorators, self.find_template(written_by), &format!("{}()", md.name.name));
        if let Value::List(items) = &mut params_list {
            for item in items {
                if let Value::Map(m) = item {
                    let named = m.get("name").map(|n| in_route.contains(&n.text())).unwrap_or(false);
                    m.insert("route".into(), Value::Bool(named));
                }
            }
        }
        let ret_info = self.type_info(md.ret.as_ref());
        let kind_async = self.cur_kind.is_some_and(|k| k.async_methods);
        let owner = self.owner.clone();
        let owner_decor = self.owner_decor.clone();
        let method_params = md.params.as_ref().map(|p| p.list.clone()).unwrap_or_default();
        let call_args = method_params
            .iter()
            .map(|p| if p.named { format!("{0}: {0}", p.name.name) } else { p.name.name.clone() })
            .collect::<Vec<_>>()
            .join(", ");
        let param_groups = self.param_groups(&params_list);
        self.last_method = Some(
            Ctx::new()
                .set("owner", &owner)
                .value("owner_decor", owner_decor.clone())
                .set("name", &md.name.name)
                .value("is", Value::Map(BTreeMap::from([(md.name.name.clone(), Value::Bool(true))])))
                .value("decor", decor.clone())
                .value("deco_args", deco_args.clone())
                .value("params_list", params_list.clone())
                .value("param_groups", param_groups.clone())
                .value("ret_info", ret_info.clone())
                .opt("doc_text", doc_text)
                .opt("doc_literal", doc_literal)
                .flag("async", method_awaits)
                .into_value(),
        );
        // `mods.get`, `mods.static`...: lets a template place a modifier itself (Dart: `Color get color`)
        let mods = Value::Map(md.words.iter().map(|w| (w.name.clone(), Value::Bool(true))).collect());
        let decorators = self.decorators(&md.decorators, false);
        let generics = self.generics(&md.generics, &md.generic_bounds, md.span);
        if matches!(md.body, Body::None) {
            self.frames.push(Frame::default());
            let params = md.params.as_ref().map(|p| self.params(&p.list, false, md.span)).unwrap_or_default();
            self.doc_params.clear();
            self.frames.pop();
            let ret = self.ret_type(md.ret.as_ref(), md.is_async || kind_async, md.span);
            let text = self.tpl(
                "method_signature",
                Ctx::new()
                    .set("owner", &owner)
                    .value("owner_decor", owner_decor)
                    .set("call_args", call_args)
                    .value("param_groups", param_groups)
                    .value("decor", decor)
                    .value("deco_args", deco_args)
                    .value("params_list", params_list)
                    .value("ret_info", ret_info)
                    .flag("async", md.is_async || kind_async)
                    .set("name", &md.name.name)
                    .value("runtime", self.runtime_names())
                    .set("generics", generics)
                    .set("params", params)
                    .opt("ret", ret)
                    .set("modifiers", modifiers)
                    .value("mods", mods)
                    .flag("abstract", owner_abstract)
                    .set("decorators", decorators)
                    .flag("override", is_override)
                    .opt("doc", doc)
                    .flag("override_interface", implements),
                md.span,
            );
            return text.trim_end().to_string();
        }
        let (params, mut ret, mut is_async, generator, body) = self.callable(md);
        // a kind whose methods are async (`async_methods`): also the ones that await nothing
        if kind_async && !is_async && !generator {
            is_async = true;
            ret = self.ret_type(md.ret.as_ref(), true, md.span);
        }
        let label = if owner.is_empty() { md.name.name.clone() } else { format!("{owner}.{}", md.name.name) };
        let body = self.monitored(body, &label, md.span, is_async, generator);
        let public_names = self.public_names("method", &method_params, md.span);
        let text = self.tpl(
            "method",
            Ctx::new()
                .set("public_names", public_names)
                .set("owner", &owner)
                .value("owner_decor", owner_decor)
                .value("plugins", self.plugin_flags())
                .value("site", self.site(md.span))
                .value("runtime", self.runtime_names())
                .value("is", Value::Map(BTreeMap::from([(md.name.name.clone(), Value::Bool(true))])))
                .set("call_args", call_args)
                .value("param_groups", param_groups)
                .value("decor", decor)
                .value("deco_args", deco_args)
                .value("params_list", params_list)
                .value("ret_info", ret_info)
                .set("name", &md.name.name)
                .set("generics", generics)
                .set("params", params)
                .opt("ret", ret)
                .flag("async", is_async)
                .flag("generator", generator)
                .set("body", body)
                .set("decorators", decorators)
                .set("modifiers", modifiers)
                .value("mods", mods)
                .flag("override", is_override)
                .opt("doc", doc)
                .flag("override_interface", implements),
            md.span,
        );
        text.trim_end().to_string()
    }

    // ---------- Result<E, T> (nuclearlang/docs/07-reference/nuclear-base.md §3.2) ----------

    /// `Result<E, T>` of the base language (error first) → what is known about E and T.
    fn result_type(&self, t: &Type) -> Option<ResInfo> {
        match &t.kind {
            TypeKind::Named { name, args } if self.result_builtin && name == "Result" && args.len() == 2 => {
                Some(ResInfo { ok: Some(args[1].clone()), err: Some(args[0].clone()) })
            }
            _ => None,
        }
    }

    /// N0230: the declaration a kind works on (`[kinds.<k>] works_on`: a repository's entity) is one of the project.
    /// Only in a project: a single file cannot see the declarations of the files beside it.
    fn check_works_on(&mut self, d: &Decl, kname: &str, w: &nuclear_dialect::model::WorksOn) {
        if self.project.is_none() {
            return;
        }
        let dec = d.decorators.iter().find(|x| x.name == w.decorator);
        let args = || dec.and_then(|x| x.args.as_ref()).into_iter().flatten();
        if !w.unless.is_empty() && args().any(|a| a.name.as_ref().is_some_and(|n| n.name == w.unless)) {
            return;
        }
        let named = args().find(|a| a.name.is_none()).map(|a| (self.src_text_any(a.value.span), a.value.span));
        let (subject, span) =
            named.unwrap_or_else(|| (d.name.name.strip_suffix(w.suffix.as_str()).unwrap_or(&d.name.name).to_string(), d.name.span));
        let is_one = self.decl_info(&subject).is_some_and(|i| matches!(&i.kind, DeclKind::Kind(k) if w.kinds.contains(k)));
        if is_one {
            return;
        }
        let what = w.kinds.join(" or ");
        let known: Vec<&str> = self
            .decl_names
            .iter()
            .filter(|(_, out)| self.decls.get(*out).is_some_and(|i| matches!(&i.kind, DeclKind::Kind(k) if w.kinds.contains(k))))
            .map(|(src, _)| src.as_str())
            .collect();
        let hint = closest(&subject, known.iter().copied()).map(|c| format!(" (did you mean '{c}'?)")).unwrap_or_default();
        self.error(
            codes::KIND_WORKS_ON,
            span,
            format!(
                "'{kname} {}' works on '{subject}', which is no {what} of this project{hint}: name it <{}>{} or write @{}(<{}>)",
                d.name.name,
                pascal_word(&what),
                w.suffix,
                w.decorator,
                pascal_word(&what)
            ),
        );
    }

    fn decl_info(&self, name: &str) -> Option<&DeclInfo> {
        let out = self.decl_names.get(name).cloned().unwrap_or_else(|| name.to_string());
        self.decls.get(&out)
    }

    /// The return type of a top-level function of the type definitions (`api.json` `returns`, in Nuclear notation),
    /// looked up by its Nuclear name and, for a snake_case dialect, by the name the target gives it.
    fn def_function_ret(&self, name: &str) -> Option<Type> {
        let (_, d) = self.d.typedefs.get(name).or_else(|| {
            self.d.options.snake_case_names.then(|| self.d.typedefs.get(&crate::naming::snake(name))).flatten()
        })?;
        if d.kind != "function" {
            return None;
        }
        nuclear_syntax::parse_type(d.returns.as_deref()?)
    }

    /// Signature of a method of a module of this file, looked up in the module and its bases.
    fn method_sig(&self, module: &str, method: &str) -> Option<Sig> {
        let mut pending = vec![module.to_string()];
        let mut seen = HashSet::new();
        while let Some(m) = pending.pop() {
            if !seen.insert(m.clone()) {
                continue;
            }
            let Some(info) = self.decl_info(&m) else {
                // a class of the type definitions: its methods that return a Result (index.json `results`)
                if let Some(c) = self.d.defs.get(&m) {
                    if let Some(ret) = c.results.get(method) {
                        return Some(Sig { ret: nuclear_syntax::parse_type(ret), ..Sig::default() });
                    }
                    pending.extend(c.supers.iter().cloned());
                }
                continue;
            };
            if let Some(s) = self.sig_of_method(info, method) {
                return Some(s);
            }
            pending.extend(info.bases.iter().cloned());
        }
        None
    }

    /// `sub` is `sup` or extends it (classes of the project or of the type definitions): NotFound is an AppError.
    fn is_subtype(&self, sub: &str, sup: &str) -> bool {
        let mut pending = vec![sub.to_string()];
        let mut seen = HashSet::new();
        while let Some(t) = pending.pop() {
            if t == sup {
                return true;
            }
            if !seen.insert(t.clone()) {
                continue;
            }
            if let Some(info) = self.decl_info(&t) {
                pending.extend(info.bases.iter().cloned());
            } else if let Some(c) = self.d.defs.get(&t) {
                pending.extend(c.supers.iter().cloned());
            }
        }
        false
    }

    /// Known type of a variable or of a member of the module being written.
    fn var_type(&self, n: &str) -> Option<Type> {
        if let Some((_, t)) = self.hint_types.borrow().iter().rev().find(|(name, _)| name == n) {
            return Some(t.clone());
        }
        if self.lookup_local(n).is_some() {
            return self.frames.iter().rev().find_map(|f| f.types.get(n).cloned());
        }
        // a constant of another file of the project
        if let Some(i) = self.decl_info(n).filter(|i| i.kind == DeclKind::Value) {
            return i.sig.ret.clone();
        }
        let m = self.module.as_ref().filter(|m| m.members.contains(n))?;
        self.field_type(&m.name, n)
    }

    /// The type of a field or constructor parameter of a module of the project, or of the bases it extends
    /// (`history` of `Member: Chat` is Chat's).
    fn field_type(&self, module: &str, n: &str) -> Option<Type> {
        let mut pending = vec![module.to_string()];
        let mut seen = HashSet::new();
        while let Some(m) = pending.pop() {
            if !seen.insert(m.clone()) {
                continue;
            }
            let Some(info) = self.decl_info(&m) else { continue };
            if let Some(t) = info.field_types.get(n) {
                return Some(t.clone());
            }
            pending.extend(info.bases.iter().cloned());
        }
        None
    }

    /// The module (of this file) an expression is an instance of, when it is known.
    fn module_of(&self, e: &Expr) -> Option<String> {
        let named = |t: Type| if let TypeKind::Named { name, .. } = t.kind { Some(name) } else { None };
        let m = match &e.kind {
            ExprKind::Name(n) if self.lookup_local(n).is_none() && !self.is_member(n) && is_pascal(n) => n.clone(),
            ExprKind::Name(n) | ExprKind::SelfField(n) => named(self.var_type(n)?)?,
            ExprKind::This => self.module.as_ref()?.name.clone(),
            ExprKind::Call { callee, .. } => match &callee.kind {
                ExprKind::Name(n) if is_pascal(n) && self.lookup_local(n).is_none() => n.clone(),
                _ => return None,
            },
            _ => return None,
        };
        self.decl_info(&m).map(|_| m)
    }

    /// A Result from a signature: an async call is a Result only when it is awaited.
    fn sig_result(&self, sig: Option<Sig>, awaited: bool) -> Option<ResInfo> {
        let sig = sig?;
        if sig.is_async && !awaited {
            return None;
        }
        self.result_type(sig.ret.as_ref()?)
    }

    /// A call (or `~call`) that returns a Result: a function or method of this file declared with
    /// `Result<E, T>`, a `.ok()`/`.error()` chain on one, and (with `literals`) `Ok(...)`/`Err(...)`.
    fn result_info(&self, e: &Expr, literals: bool) -> Option<ResInfo> {
        if !self.result_builtin {
            return None;
        }
        let (call, awaited) = match &e.kind {
            ExprKind::Unary { op: UnaryOp::Await, expr } => (&**expr, true),
            ExprKind::Call { .. } => (e, false),
            _ => return None,
        };
        let ExprKind::Call { callee, args, .. } = &call.kind else {
            return None;
        };
        match &callee.kind {
            ExprKind::Name(n) if (n == "Ok" || n == "Err") && self.lookup_local(n).is_none() => {
                literals.then(ResInfo::default)
            }
            ExprKind::Name(n) if self.lookup_local(n).is_none() => {
                if self.is_member(n) {
                    let m = self.module.as_ref()?.name.clone();
                    return self.sig_result(self.method_sig(&m, n), awaited);
                }
                let info = self.decl_info(n).filter(|i| i.kind == DeclKind::Function)?;
                self.sig_result(Some(info.sig.clone()), awaited)
            }
            ExprKind::Member { object, name, .. } => {
                if let Some(chain) = self.result_chain(object, &name.name, args) {
                    return if awaited { None } else { Some(chain) };
                }
                let m = self.module_of(object).or_else(|| self.chained_class(object))?;
                self.sig_result(self.method_sig(&m, &name.name), awaited)
            }
            _ => None,
        }
    }

    /// The class of the type definitions a chain of calls gives (`tasks.where(...).limit(1)` → `Query`), by its
    /// `ClassDef.chains`.
    fn chained_class(&self, e: &Expr) -> Option<String> {
        let ExprKind::Call { callee, .. } = &e.kind else { return None };
        let ExprKind::Member { object, name, .. } = &callee.kind else { return None };
        let mut pending = vec![self.module_of(object).or_else(|| self.chained_class(object))?];
        let mut seen = HashSet::new();
        while let Some(m) = pending.pop() {
            if !seen.insert(m.clone()) {
                continue;
            }
            if let Some(info) = self.decl_info(&m) {
                // a method the project writes under that name is its own
                if self.sig_of_method(info, &name.name).is_some() {
                    return None;
                }
                pending.extend(info.bases.iter().cloned());
            } else if let Some(c) = self.d.defs.get(&m) {
                if let Some(next) = c.chains.get(&name.name) {
                    return Some(next.clone());
                }
                pending.extend(c.supers.iter().cloned());
            }
        }
        None
    }

    /// `result.ok(cb)` / `result.error(cb)` on a value known to be a Result.
    fn is_result_callback(&self, object: &Expr, method: &str, args: &[Arg]) -> bool {
        (method == "ok" || method == "error")
            && args.len() == 1
            && !args[0].spread
            && args[0].name.is_none()
            && self.result_value(object).is_some()
    }

    /// `result.ok(cb)` / `result.error(cb)`: what is known of the Result it gives.
    fn result_chain(&self, object: &Expr, method: &str, args: &[Arg]) -> Option<ResInfo> {
        if (method != "ok" && method != "error") || args.len() != 1 || args[0].spread || args[0].name.is_some() {
            return None;
        }
        let inner = self.result_value(object)?;
        let transforms = self.callback_returns_result(&args[0].value) == Some(true);
        let value = !transforms && self.callback_gives_value(&args[0].value);
        match (method, transforms, value) {
            ("ok", true, _) => Some(ResInfo { ok: None, err: inner.err }),
            ("error", true, _) => Some(ResInfo { ok: inner.ok, err: None }),
            // .ok(v => value): the value changes; .error(e => value): recovered, no longer a Result
            ("ok", false, true) => Some(ResInfo { ok: None, err: inner.err }),
            ("error", false, true) => None,
            _ => Some(inner),
        }
    }

    /// A call of an async function that returns a Result, written without `~`: its value is a promise.
    /// Reports it (N0111) and returns true.
    fn result_needs_await(&mut self, e: &Expr, method: Option<&str>) -> bool {
        if !matches!(e.kind, ExprKind::Call { .. }) || self.result_info(e, false).is_some() {
            return false;
        }
        let awaited = Expr { span: e.span, kind: ExprKind::Unary { op: UnaryOp::Await, expr: Box::new(e.clone()) } };
        if self.result_info(&awaited, false).is_none() {
            return false;
        }
        let source = Self::result_source(e);
        let msg = match method {
            // `~f().error(...)` awaits the whole chain: the call is awaited first
            Some(m) => format!("'{source}' is async: await the call before .{m}(...): (~{source}(...)).{m}(...)"),
            None => format!("'{source}' is async: write ~ before the call to get its Result (~{source}(...))"),
        };
        self.error(codes::RESULT_PATTERN, e.span, msg);
        true
    }

    /// Any value known to be a Result: a call as in `result_info`, `Ok`/`Err`, or a variable typed Result.
    fn result_value(&self, e: &Expr) -> Option<ResInfo> {
        match &e.kind {
            ExprKind::Name(n) | ExprKind::SelfField(n) => self.result_type(&self.var_type(n)?),
            _ => self.result_info(e, true),
        }
    }

    /// Does a callback of .ok()/.error() return a Result? Some(true) in every branch, Some(false) in
    /// none, None when only some branches do (error N0111).
    fn callback_returns_result(&self, cb: &Expr) -> Option<bool> {
        match &cb.kind {
            ExprKind::Lambda(l) => match &l.body {
                LambdaBody::Expr(x) => self.value_is_result(x),
                LambdaBody::Block(b) => self.block_is_result(b),
            },
            ExprKind::Name(n) if self.lookup_local(n).is_none() => Some(self.decl_info(n).is_some_and(|i| {
                i.kind == DeclKind::Function && self.sig_result(Some(i.sig.clone()), false).is_some()
            })),
            _ => Some(false),
        }
    }

    /// Does a callback of .ok()/.error() that does not return a Result give a value (it transforms the
    /// value or recovers from the error) instead of nothing (it only observes)? A construction, a
    /// literal, a variable, an operation or a call to a function of the program with a return type give
    /// a value; a call to a function of the program that returns void, or to a function outside the
    /// program (print, a logger), gives nothing.
    fn callback_gives_value(&self, cb: &Expr) -> bool {
        match &cb.kind {
            ExprKind::Lambda(l) => match &l.body {
                LambdaBody::Expr(x) => self.expr_gives_value(x),
                LambdaBody::Block(b) => match b.stmts.last() {
                    Some(Stmt::Expr(x)) | Some(Stmt::Return { value: Some(x), .. }) => self.expr_gives_value(x),
                    _ => false,
                },
            },
            ExprKind::Name(n) => self.function_gives_value(n),
            _ => false,
        }
    }

    fn function_gives_value(&self, n: &str) -> bool {
        self.lookup_local(n).is_none()
            && self
                .decl_info(n)
                .is_some_and(|i| i.kind == DeclKind::Function && i.sig.ret.as_ref().is_some_and(|t| !is_void(t)))
    }

    fn expr_gives_value(&self, x: &Expr) -> bool {
        match &x.kind {
            ExprKind::Call { callee, .. } => match &callee.kind {
                ExprKind::Name(n) if is_pascal(n) => true,
                ExprKind::Name(n) => self.function_gives_value(n),
                _ => false,
            },
            ExprKind::Unary { op: UnaryOp::Await, expr } => self.expr_gives_value(expr),
            // an if used as a value: every branch, and the else, give a value
            ExprKind::If(i) => {
                let gives = |b: &Block| match b.stmts.last() {
                    Some(Stmt::Expr(x)) => self.expr_gives_value(x),
                    _ => false,
                };
                i.otherwise.as_ref().is_some_and(gives) && i.branches.iter().all(|(_, b)| gives(b))
            }
            _ => true,
        }
    }

    fn value_is_result(&self, e: &Expr) -> Option<bool> {
        match &e.kind {
            ExprKind::If(i) => {
                let mut all: Vec<Option<bool>> = i.branches.iter().map(|(_, b)| self.block_is_result(b)).collect();
                all.push(i.otherwise.as_ref().map_or(Some(false), |b| self.block_is_result(b)));
                combine(all)
            }
            ExprKind::Match(m) => combine(
                m.arms
                    .iter()
                    .map(|a| match &a.body {
                        ArmBody::Expr(x) => self.value_is_result(x),
                        ArmBody::Block(b) => self.block_is_result(b),
                    })
                    .collect(),
            ),
            _ => Some(self.result_value(e).is_some()),
        }
    }

    fn block_is_result(&self, b: &Block) -> Option<bool> {
        match b.stmts.last() {
            Some(Stmt::Expr(x)) | Some(Stmt::Return { value: Some(x), .. }) => self.value_is_result(x),
            Some(Stmt::If(i)) if i.otherwise.is_some() => {
                let mut all: Vec<Option<bool>> = i.branches.iter().map(|(_, b)| self.block_is_result(b)).collect();
                all.extend(i.otherwise.as_ref().map(|b| self.block_is_result(b)));
                combine(all)
            }
            Some(Stmt::Match(m)) => {
                self.value_is_result(&Expr { span: m.span, kind: ExprKind::Match(Box::new(m.clone())) })
            }
            _ => Some(false),
        }
    }

    /// The function or method a Result comes from, for messages and temporary names.
    fn result_source(e: &Expr) -> String {
        match &e.kind {
            ExprKind::Unary { expr, .. } => Self::result_source(expr),
            ExprKind::Call { callee, .. } => match &callee.kind {
                ExprKind::Name(n) => n.clone(),
                ExprKind::Member { object, name, .. } if name.name == "ok" || name.name == "error" => {
                    Self::result_source(object)
                }
                ExprKind::Member { name, .. } => name.name.clone(),
                _ => "result".into(),
            },
            _ => "result".into(),
        }
    }

    /// A new local for a Result: `{hint}Result`, numbered when the name is taken.
    /// Records the types of a Result variable for the templates.
    fn note_result_types(&mut self, name: &str, info: &ResInfo) {
        let ok = info.ok.as_ref().map(|t| self.ty(t)).unwrap_or_default();
        let err = info.err.as_ref().map(|t| self.ty(t)).unwrap_or_default();
        self.result_types.insert(name.to_string(), (ok, err));
        self.result_infos.insert(name.to_string(), info.clone());
    }

    /// The name an arm binds (`Ok(user)`, `Err(e)`) as a local of its arm: what reads it and its type.
    fn bind_arm(&mut self, arm: &ResultArm, temp: &str) {
        let Some(name) = arm.bind.clone() else { return };
        let ok = arm.ok == Some(true);
        let text = self.tpl(if ok { "result_value" } else { "result_error" }, self.result_ctx(temp), arm.span);
        let ty = self.result_infos.get(temp).and_then(|i| if ok { i.ok.clone() } else { i.err.clone() });
        if let Some(f) = self.frames.last_mut() {
            match ty {
                Some(t) => f.types.insert(name.clone(), t),
                None => f.types.remove(&name),
            };
            f.vars.insert(name, text);
        }
    }

    /// Context of a template that reads a Result variable: `result`, `ok`, `err`.
    fn result_ctx(&self, name: &str) -> Ctx {
        // a type that is not known (a recovered error) is the target's dynamic type
        let any =
            || self.d.types.get("dynamic").map(|e| e.value.render(&Value::Map(BTreeMap::new()))).unwrap_or_default();
        let (ok, err) = self.result_types.get(name).cloned().unwrap_or_default();
        let ok = if ok.is_empty() { any() } else { ok };
        let err = if err.is_empty() { any() } else { err };
        Ctx::new().set("result", name).set("ok", ok).set("err", err)
    }

    fn temp_result(&mut self, hint: &str) -> String {
        let base = format!("{hint}Result");
        // named as the target names variables (options.snake_case_names: task_result)
        let base = if self.d.options.snake_case_names { crate::naming::snake(&base) } else { base };
        let mut name = base.clone();
        let mut i = 2;
        while self.lookup_local(&name).is_some() || self.is_member(&name) || self.decl_names.contains_key(&name) {
            name = format!("{base}{i}");
            i += 1;
        }
        self.declare_local(&name)
    }

    /// Checks that a Result can propagate here and writes the lines that do it before the current
    /// statement: `const r = call; if (r is Err) return its error;`. Returns the temporary name, or
    /// None (after reporting why) when it cannot propagate.
    fn propagate(&mut self, e: &Expr, info: &ResInfo) -> Option<String> {
        // a kind with `results = "keep"` (tests) keeps every Result as a value
        if self.cur_kind.is_some_and(|k| k.keep_results) {
            return None;
        }
        let source = Self::result_source(e);
        let ctx = self.fn_ctx.last().cloned().unwrap_or_default();
        let Some(fn_err) = ctx.result else {
            self.error(
                codes::UNHANDLED_RESULT,
                e.span,
                format!("'{source}' returns a Result that can fail and this function does not return a Result; a Result is always handled: handle its error with {call}.error((e) => ...) or a match (Ok(x) -> ... / Err(e) -> ...), or make this function return Result<E, ...> to propagate it", call = if matches!(e.kind, ExprKind::Unary { op: UnaryOp::Await, .. }) { format!("(~{source}(...))") } else { format!("{source}(...)") }),
            );
            return None;
        };
        if self.hoist_blocked > 0 {
            self.error(
                codes::RESULT_NOT_HOISTABLE,
                e.span,
                format!("the Result of '{source}' cannot propagate from a branch that may not run; assign it to a variable first"),
            );
            return None;
        }
        if let (Some(want_t), Some(got_t)) = (&fn_err, &info.err) {
            // only to compare: rendering a type records its import, and this one is not written
            let refs = self.refs.clone();
            let (want, got) = (self.ty(want_t), self.ty(got_t));
            self.refs = refs;
            // compared as written in the target: `Error` of the fastapi dialect is `AppError`
            let subtype = self.is_subtype(&got, &want);
            if want != got && !subtype {
                // a module of this file can be built from the error: Err(AppError(e))
                let convert = match &want_t.kind {
                    TypeKind::Named { name, .. } if self.decl_info(name).is_some() => format!("Err({name}(e))"),
                    _ => "Err(...)".to_string(),
                };
                self.error(
                    codes::RESULT_ERROR_TYPE,
                    e.span,
                    format!("'{source}' fails with '{got}' but this function returns errors of type '{want}'; convert the error first: {source}(...).error(e => {convert})"),
                );
            }
        }
        self.keep_next = true;
        let text = self.expr(e).0;
        let hint = self.temp_hint.take().unwrap_or(source);
        let temp = self.temp_result(&hint);
        self.note_result_types(&temp, info);
        let decl = self.tpl("const_decl", Ctx::new().set("name", temp.clone()).set("value", text), e.span);
        let check = self.tpl("result_propagate", self.result_ctx(&temp), e.span);
        self.pending.push(decl);
        self.pending.push(check);
        self.uses_result = true;
        Some(temp)
    }

    /// A Result used as a value: its Ok value, after propagating its error.
    fn unwrap_result(&mut self, e: &Expr, info: ResInfo) -> (String, u8) {
        match self.propagate(e, &info) {
            Some(temp) => (self.tpl("result_value", self.result_ctx(&temp), e.span), P_POSTFIX),
            None => {
                self.keep_next = true;
                self.expr(e)
            }
        }
    }

    /// `Ok(x)` / `Err(e)`
    fn result_literal(&mut self, ok: bool, args: &[Arg], span: Span) -> String {
        self.uses_result = true;
        let value = args.first().map(|a| self.expr(&a.value).0).unwrap_or_default();
        self.tpl(if ok { "result_ok" } else { "result_err" }, Ctx::new().set("value", value), span)
    }

    /// `result.ok(cb)` / `result.error(cb)`: transforms (cb returns Ok/Err) or observes.
    fn result_method(&mut self, object: &Expr, method: &str, cb: &Expr, span: Span) -> String {
        let transforms = match self.callback_returns_result(cb) {
            Some(t) => t,
            None => {
                self.error(
                    codes::RESULT_PATTERN,
                    cb.span,
                    format!("the callback of .{method}() returns Ok/Err in some branches only; return Ok(...)/Err(...) in every branch to transform, or in none to only observe"),
                );
                false
            }
        };
        self.keep_next = true;
        let target = self.expr(object);
        let target = self.wrap(target, P_POSTFIX);
        self.next_lambda_result = transforms;
        let callback = self.expr(cb).0;
        self.next_lambda_result = false;
        let value = !transforms && self.callback_gives_value(cb);
        let key = match (method, transforms, value) {
            ("ok", true, _) => "result_then",
            ("ok", false, true) => "result_map",
            ("ok", false, false) => "result_tap",
            (_, true, _) => "result_recover",
            (_, false, true) => "result_get_or_else",
            _ => "result_tap_error",
        };
        self.uses_result = true;
        self.tpl(key, Ctx::new().set("target", target).set("callback", callback), span)
    }

    /// Does a `.ok()`/`.error()` chain handle the error branch? (`call().error(...)`)
    fn handles_error(e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Unary { expr, .. } => Self::handles_error(expr),
            ExprKind::Call { callee, .. } => match &callee.kind {
                ExprKind::Member { name, .. } if name.name == "error" => true,
                ExprKind::Member { object, name, .. } if name.name == "ok" => Self::handles_error(object),
                _ => false,
            },
            _ => false,
        }
    }

    /// The arms of a match on a Result, or None when the match is not on a Result.
    fn result_arms<'m>(&mut self, m: &'m Match) -> Option<Vec<ResultArm<'m>>> {
        let is_ok_err = |p: &Pattern| {
            matches!(p, Pattern::Value(Expr { kind: ExprKind::Call { callee, .. }, .. })
                if matches!(&callee.kind, ExprKind::Name(n) if n == "Ok" || n == "Err"))
        };
        let on_result = self.result_builtin
            && (m.arms.iter().any(|a| a.patterns.iter().any(is_ok_err)) || self.result_value(&m.subject).is_some());
        if !on_result {
            return None;
        }
        self.result_needs_await(&m.subject, None);
        let mut arms = Vec::new();
        for arm in &m.arms {
            let parsed = match arm.patterns.as_slice() {
                [Pattern::Wildcard(_)] => Some((None, None)),
                [Pattern::Value(Expr { kind: ExprKind::Call { callee, args, .. }, .. })] => {
                    match (&callee.kind, args.as_slice()) {
                        (ExprKind::Name(n), [a]) if (n == "Ok" || n == "Err") && a.name.is_none() && !a.spread => {
                            match &a.value.kind {
                                ExprKind::Name(v) => Some((Some(n == "Ok"), (v != "_").then(|| v.clone()))),
                                _ => None,
                            }
                        }
                        (ExprKind::Name(n), []) if n == "Ok" || n == "Err" => Some((Some(n == "Ok"), None)),
                        _ => None,
                    }
                }
                _ => None,
            };
            match parsed {
                Some((ok, bind)) => arms.push(ResultArm { ok, bind, body: &arm.body, span: arm.span }),
                None => self.error(
                    codes::RESULT_PATTERN,
                    arm.span,
                    "a match on a Result has one pattern per arm: Ok(name) ->, Err(name) -> or _ ->",
                ),
            }
        }
        Some(arms)
    }

    /// The subject of a match on a Result as a name: itself when it is a variable, otherwise a new
    /// local written before (`lines`, or the pending lines of the statement when `hoist`).
    fn result_subject(&mut self, subject: &Expr, lines: &mut Vec<String>, hoist: bool) -> String {
        if let ExprKind::Name(n) = &subject.kind
            && self.lookup_local(n).is_some()
        {
            let name = self.name_value(n, subject.span);
            let ty = self.frames.iter().rev().find_map(|f| f.types.get(n).cloned());
            if let Some(info) = ty.and_then(|t| self.result_type(&t)) {
                self.note_result_types(&name, &info);
            }
            return name;
        }
        let info = self.result_info(subject, true);
        self.keep_next = true;
        let text = self.expr(subject).0;
        if hoist && self.hoist_blocked > 0 {
            self.error(
                codes::RESULT_NOT_HOISTABLE,
                subject.span,
                "this match on a Result is inside a branch that may not run; assign the Result to a variable first",
            );
        }
        let hint = Self::result_source(subject);
        let temp = self.temp_result(&hint);
        if let Some(info) = &info {
            self.note_result_types(&temp, info);
        }
        let decl = self.tpl("const_decl", Ctx::new().set("name", temp.clone()).set("value", text), subject.span);
        if hoist {
            self.pending.push(decl)
        } else {
            lines.push(decl)
        }
        temp
    }

    /// Ok(x) / Err(e) arms are exhaustive with both, or with `_`.
    fn result_arms_exhaustive(arms: &[ResultArm]) -> bool {
        arms.iter().any(|a| a.ok.is_none())
            || (arms.iter().any(|a| a.ok == Some(true)) && arms.iter().any(|a| a.ok == Some(false)))
    }

    /// Body of one arm with its name bound to the Ok value or the error.
    fn result_arm_body(&mut self, arm: &ResultArm, temp: &str, tail: &Tail) -> String {
        self.scoped(|e| {
            e.bind_arm(arm, temp);
            match arm.body {
                ArmBody::Expr(x) => e.lazy_block(|e| {
                    let v = e.tail_expr(x, tail);
                    e.tail_value(tail, v, x.span)
                }),
                ArmBody::Block(b) => e.stmts(&b.stmts, tail),
            }
        })
    }

    /// The test that selects an arm: `r.isOk` or `r.isErr` (None for `_`).
    fn result_test(&mut self, ok: Option<bool>, temp: &str, span: Span) -> Option<String> {
        let key = match ok? {
            true => "result_is_ok",
            false => "result_is_err",
        };
        Some(self.tpl(key, self.result_ctx(temp), span))
    }

    /// A match on a Result as statements: `if (r.isOk) { ... } else { ... }`.
    fn result_match_stmt(&mut self, m: &Match, arms: Vec<ResultArm>, tail: &Tail) -> String {
        self.uses_result = true;
        let mut lines = Vec::new();
        let temp = self.result_subject(&m.subject, &mut lines, false);
        let mut out = String::new();
        let mut first = true;
        let mut seen: HashSet<bool> = HashSet::new();
        for arm in &arms {
            if let Some(k) = arm.ok
                && !seen.insert(k)
            {
                continue; // a second Ok (or Err) arm never runs
            }
            let body = self.result_arm_body(arm, &temp, tail);
            // the last possible arm is the else
            let last = arm.ok.is_none() || seen.len() == 2;
            let test = if last && !first { None } else { self.result_test(arm.ok, &temp, arm.span) };
            match test {
                Some(c) => {
                    let key = if first { "if" } else { "else_if" };
                    out.push_str(&self.tpl(key, Ctx::new().set("cond", c).set("body", body), arm.span));
                }
                None if first => out.push_str(&body),
                None => out.push_str(&self.tpl("else", Ctx::new().set("body", body), arm.span)),
            }
            first = false;
            if last {
                break;
            }
        }
        lines.push(out);
        lines.join("\n")
    }

    /// A match on a Result with one expression per arm, used as a value: `r.isOk ? a : b`.
    fn result_match_value(&mut self, m: &Match, arms: Vec<ResultArm>) -> (String, u8) {
        self.uses_result = true;
        if !Self::result_arms_exhaustive(&arms) {
            self.error(
                codes::BRANCHING_VALUE,
                m.span,
                "a match on a Result used as a value needs Ok and Err arms, or '_'",
            );
            return (String::new(), P_PRIMARY);
        }
        let temp = self.result_subject(&m.subject, &mut Vec::new(), true);
        let first = &arms[0];
        let other = arms.iter().find(|a| a.ok.is_none() || a.ok != first.ok).unwrap_or(first);
        let render = |e: &mut Self, arm: &ResultArm| -> (String, u8) {
            let ArmBody::Expr(x) = arm.body else {
                e.error(
                    codes::BRANCHING_VALUE,
                    arm.span,
                    "when match is used as a value, each branch must be a single expression",
                );
                return (String::new(), P_PRIMARY);
            };
            e.hoist_blocked += 1;
            let v = e.scoped(|e| {
                e.bind_arm(arm, &temp);
                e.expr(x)
            });
            e.hoist_blocked -= 1;
            v
        };
        // arms run in order: a first `_` takes every value
        let Some(cond) = self.result_test(first.ok, &temp, m.span) else {
            return render(self, first);
        };
        let t = render(self, first);
        let o = render(self, other);
        let t = self.wrap(t, P_TERNARY + 1);
        let o = self.wrap(o, P_TERNARY);
        (self.tpl("ternary", Ctx::new().set("cond", cond).set("then", t).set("else", o), m.span), P_TERNARY)
    }

    /// The value of a block's last line: a Result is returned as it is where the function allows it.
    fn tail_expr(&mut self, e: &Expr, tail: &Tail) -> String {
        if matches!(tail, Tail::Return) && self.fn_ctx.last().is_some_and(|c| c.keep_tail) {
            self.keep_next = true;
        }
        if matches!(tail, Tail::Return)
            && let Some(t) = self.fn_ctx.last().and_then(|c| c.num_ret.clone())
        {
            self.check_big_value(&t, e);
            return self.expr_as(e, Some(&t));
        }
        // `taxer(factor: bigdouble) (net: bigdouble) => bigdouble` returns `(net) => net * factor`: `net` has its type
        if matches!(tail, Tail::Return)
            && matches!(e.kind, ExprKind::Lambda(_))
            && let Some(Type { kind: TypeKind::Func { params, ret }, .. }) = self.fn_ctx.last().and_then(|c| c.fn_ret.clone())
        {
            self.lambda_hints = params.iter().filter_map(|p| p.ty.clone()).collect();
            self.lambda_ret = Some(*ret);
        }
        self.expr(e).0
    }

    /// Runs `f` with its own pending lines and returns them with what `f` wrote.
    fn with_pending(&mut self, f: impl FnOnce(&mut Self) -> String) -> String {
        let saved = std::mem::take(&mut self.pending);
        let code = f(self);
        let pre = std::mem::replace(&mut self.pending, saved);
        match (pre.is_empty(), code.is_empty()) {
            (true, _) => code,
            (false, true) => pre.join("\n"),
            (false, false) => format!("{}\n{code}", pre.join("\n")),
        }
    }

    /// The context of a function or lambda with this return type.
    fn fn_ctx_for(&self, ret: Option<&Type>, result_callback: bool) -> FnCtx {
        let res = ret.and_then(|t| self.result_type(t));
        FnCtx {
            keep_tail: ret.is_none() || res.is_some(),
            typed_return: ret.is_some_and(|t| !is_void(t)),
            fn_ret: ret.filter(|t| matches!(t.kind, TypeKind::Func { .. })).cloned(),
            num_ret: ret.filter(|t| num_kind_of(&strip_nullable((*t).clone())).is_some_and(|k| k.is_big()) || wants_double(t)).cloned(),
            result: match res {
                Some(i) => Some(i.err),
                None if result_callback => Some(None),
                None => None,
            },
        }
    }

    // ---------- statements ----------

    /// A function body. With `returns`, the last expression is returned (spec section 4.1).
    fn body(&mut self, stmts: &[Stmt], returns: bool) -> String {
        self.stmts(stmts, if returns { &Tail::Return } else { &Tail::None })
    }

    /// The statements of one block. A variable created here is mutable when it is assigned again later.
    fn stmts(&mut self, stmts: &[Stmt], tail: &Tail) -> String {
        self.lazy_block(|e| e.stmts_in(stmts, tail))
    }

    /// Writes one block of a function body between the marker lines of lazy imports (when they are on).
    fn lazy_block(&mut self, f: impl FnOnce(&mut Self) -> String) -> String {
        let is_loop = std::mem::take(&mut self.lazy.loop_next);
        if !self.lazy.on || !self.lazy.marking {
            return f(self);
        }
        let id = self.lazy.blocks.len();
        if is_loop {
            self.lazy.loops.insert(id);
        }
        if self.lazy.open.is_empty() {
            // a function's body: its parameters are its locals
            let params = std::mem::take(&mut self.lazy.params);
            self.lazy.locals.entry(id).or_default().extend(params);
        }
        self.lazy.blocks.push(self.lazy.open.last().copied());
        self.lazy.open.push(id);
        let code = f(self);
        self.lazy.open.pop();
        if code.is_empty() {
            return code;
        }
        format!("{LAZY_OPEN}{id}{LAZY_CLOSE}\n{code}\n{LAZY_OPEN}/{id}{LAZY_CLOSE}")
    }

    fn stmts_in(&mut self, stmts: &[Stmt], tail: &Tail) -> String {
        let reassigned = analysis::reassigned_after(stmts);
        if let Some(f) = self.frames.last_mut() {
            f.mutable.extend(reassigned);
        }
        let n = stmts.len();
        let mut lines = Vec::new();
        let mut narrowed = Vec::new();
        for (i, s) in stmts.iter().enumerate() {
            let pre = self.comments_before(s.span().start);
            let code = self.with_pending(|e| if i + 1 == n { e.stmt_tail(s, tail) } else { e.stmt(s) });
            lines.push(attach(pre, mark(s.span().start, code)));
            // `if id == null` + `return`: the statements after it see `id` not null
            if let Stmt::If(f) = s
                && let [(cond, body)] = f.branches.as_slice()
                && f.otherwise.is_none()
                && matches!(body.stmts.last(), Some(Stmt::Return { .. } | Stmt::Throw { .. } | Stmt::Break(_) | Stmt::Continue(_)))
            {
                let fields = self.null_checked_fields(cond, false);
                narrowed.extend(self.narrow(fields));
            }
        }
        self.unnarrow(narrowed);
        lines.join("\n")
    }

    /// A nested block (if, for, while, match, try): the variables created in it end with it.
    /// The body of a `for` or a `while`: a lazy import never goes into it (it would run on every turn).
    fn loop_body(&mut self, b: &Block) -> String {
        self.lazy.loop_next = true;
        self.block(b, &Tail::None)
    }

    fn block(&mut self, b: &Block, tail: &Tail) -> String {
        self.scoped(|e| e.stmts(&b.stmts, tail))
    }

    fn scoped<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let Some(frame) = self.frames.last() else {
            return f(self);
        };
        let before: HashSet<String> = frame.vars.keys().cloned().collect();
        let mutable = frame.mutable.clone();
        let out = f(self);
        if let Some(frame) = self.frames.last_mut() {
            let created: Vec<String> = frame.vars.keys().filter(|k| !before.contains(*k)).cloned().collect();
            for k in created {
                frame.vars.remove(&k);
                frame.types.remove(&k);
                frame.gone.insert(k);
            }
            frame.mutable = mutable;
        }
        out
    }

    /// The value of the last statement, used as `tail` says.
    fn tail_value(&mut self, tail: &Tail, value: String, span: Span) -> String {
        match tail {
            Tail::None => self.tpl("expr_stmt", Ctx::new().set("expr", value), span),
            Tail::Return => self.tpl("return", Ctx::new().set("value", value), span),
            Tail::Assign(target) => {
                self.tpl("assign", Ctx::new().set("target", target.clone()).set("op", "=").set("value", value), span)
            }
        }
    }

    /// Last statement of a block whose value is returned or assigned (if/match work like Elixir).
    fn stmt_tail(&mut self, s: &Stmt, tail: &Tail) -> String {
        if matches!(tail, Tail::None) {
            return self.stmt(s);
        }
        match s {
            Stmt::Expr(e) => {
                let v = self.tail_expr(e, tail);
                self.tail_value(tail, v, e.span)
            }
            Stmt::Assign(a) if a.op == AssignOp::Set => {
                // `total = a + b` as the last line: the new variable is the value
                if let ExprKind::Name(n) = &a.target.kind
                    && self.lookup_local(n).is_none()
                    && !self.is_member(n)
                {
                    let decl = self.stmt(s);
                    let name = self.lookup_local(n).unwrap_or_else(|| n.clone());
                    let value = self.tail_value(tail, name, a.span);
                    return format!("{decl}\n{value}");
                }
                self.assigned_tail(s, a, tail)
            }
            Stmt::Assign(a) => self.assigned_tail(s, a, tail),
            Stmt::If(i) if i.otherwise.is_some() => self.if_stmt(i, tail),
            Stmt::Match(m) => self.match_stmt(m, tail),
            // `try` as the last line: the last line of `try` and of `catch` is the value
            Stmt::Try(t) => self.try_stmt(t, tail),
            _ => self.stmt(s),
        }
    }

    /// `count += by` or `count = v` as the last line of a function with a return type: the value assigned is
    /// returned, as a new variable is.
    fn assigned_tail(&mut self, s: &Stmt, a: &Assign, tail: &Tail) -> String {
        let stmt = self.stmt(s);
        let simple = matches!(a.target.kind, ExprKind::Name(_) | ExprKind::Member { .. });
        if !simple || !matches!(tail, Tail::Return) || !self.fn_ctx.last().is_some_and(|c| c.typed_return) {
            return stmt;
        }
        let target = self.expr(&a.target).0;
        let value = self.tail_value(tail, target, a.span);
        format!("{stmt}\n{value}")
    }

    fn try_stmt(&mut self, t: &Try, tail: &Tail) -> String {
        let body = self.block(&t.body, tail);
        let mut ctx = Ctx::new().set("body", body);
        if let Some((var, b)) = &t.catch {
            let name = var.as_ref().map_or_else(|| self.d.options.catch_var.clone(), |v| v.name.clone());
            let (out, cb) = self.scoped(|e| {
                let out = e.declare_local(&name);
                // the caught value is an Error of the library: `e.message`
                if let Some(f) = e.frames.last_mut() {
                    f.types.insert(name.clone(), named_type("Error", Vec::new(), t.span));
                }
                (out, e.stmts(&b.stmts, tail))
            });
            // `catch_used`: the block names the caught value (a target that reports an unused name binds none)
            ctx = ctx.flag("catch", true).flag("catch_used", contains_word(&cb, &out)).set("catch_var", out).set("catch_body", cb);
        }
        if let Some(b) = &t.finally {
            let fb = self.block(b, &Tail::None);
            ctx = ctx.flag("finally", true).set("finally_body", fb);
        }
        self.tpl("try", ctx, t.span)
    }

    fn stmt(&mut self, s: &Stmt) -> String {
        match s {
            Stmt::Expr(e) => {
                if let Some(info) = self.result_info(e, false) {
                    let in_result_fn = self.fn_ctx.last().is_some_and(|c| c.result.is_some());
                    if in_result_fn {
                        // a call whose value is not used: only its error propagates
                        if self.propagate(e, &info).is_some() {
                            return String::new();
                        }
                        self.keep_next = true;
                    } else if Self::handles_error(e) {
                        // `call().error(...)` in a function without Result: the error branch is handled
                        self.keep_next = true;
                    }
                }
                let v = self.expr(e).0;
                self.tpl("expr_stmt", Ctx::new().set("expr", v), e.span)
            }
            Stmt::Assign(a) => self.assign(a),
            Stmt::If(i) => self.if_stmt(i, &Tail::None),
            Stmt::For(f) => {
                self.loop_names.push(HashSet::new());
                let out = self.scoped(|e| e.for_stmt(f));
                self.loop_names.pop();
                out
            }
            Stmt::While { span, cond, body } => {
                // the condition runs again on every turn: a Result in it cannot be unwrapped before
                self.hoist_blocked += 1;
                self.check_boolean(cond);
                let c = self.expr(cond).0;
                self.hoist_blocked -= 1;
                self.loop_names.push(HashSet::new());
                let b = self.loop_body(body);
                self.loop_names.pop();
                self.tpl("while", Ctx::new().set("cond", c).set("body", b), *span)
            }
            Stmt::Match(m) => self.match_stmt(m, &Tail::None),
            Stmt::Try(t) => self.try_stmt(t, &Tail::None),
            Stmt::Return { span, value } => {
                // `return if ...` / `return match ...` with branches of several lines
                match value.as_ref().map(|e| &e.kind) {
                    Some(ExprKind::If(i)) if !single_expr_if(i) && i.otherwise.is_some() => {
                        return self.if_stmt(i, &Tail::Return);
                    }
                    Some(ExprKind::Match(m)) if !single_expr_match(m) => {
                        return self.match_stmt(m, &Tail::Return);
                    }
                    _ => {}
                }
                let v = value.as_ref().map(|e| self.tail_expr(e, &Tail::Return));
                self.tpl("return", Ctx::new().opt("value", v), *span)
            }
            Stmt::Throw { span, value } => {
                let v = self.expr(value).0;
                self.tpl("throw", Ctx::new().set("value", v), *span)
            }
            Stmt::Yield { span, value, all } => {
                let v = self.expr(value).0;
                self.tpl(if *all { "yield_all" } else { "yield" }, Ctx::new().set("value", v), *span)
            }
            Stmt::Break(span) => self.plain("break", *span),
            Stmt::Continue(span) => self.plain("continue", *span),
        }
    }

    /// The target's module of a file of the project (`project_import`): `nuclear_builder.member`.
    fn project_module(&mut self, p: &ProjectCtx, path: &str) -> String {
        let relative = p.relative(&p.out_stem(&self.file_path), path);
        // a file of an output folder of its own (`test/` → `tests/`) is imported from there, not from `sources`
        let (package, inner) = match p.outputs.iter().find_map(|(from, to)| path.strip_prefix(&format!("{from}/")).map(|r| (to.clone(), r.to_string()))) {
            Some((to, rest)) => (to, rest),
            None => (p.sources.clone(), path.to_string()),
        };
        let ctx = Ctx::new().set("project", &p.name).set("package", self.sep(&package)).set("path", self.sep(&inner)).set("relative", relative);
        self.tpl("project_import", ctx, Span::default())
    }

    /// N0117: `x: int = "s"`, a value known to be another basic type than the one declared (an `int` is a `double`).
    /// A value written where `want` is expected. In a target whose integers and decimals are different values
    /// (`options.decimal_literals`), an integer literal given for a `double` is written as a decimal (`3` → `3.0`).
    fn expr_as(&mut self, e: &Expr, want: Option<&Type>) -> String {
        // the literals of a list literal where a list of exact numbers goes (`xs: bigint[] = [1, 2]`)
        if let Some(TypeKind::List(item)) = want.map(|t| strip_nullable(t.clone()).kind)
            && let Some(big) = num_kind_of(&item).filter(|k| k.is_big())
            && let ExprKind::List(items) = &e.kind
            && items.iter().all(|i| !matches!(i.kind, ExprKind::Spread(_) | ExprKind::ListIf { .. }))
        {
            let rendered: Vec<String> = items.iter().map(|i| self.big_operand(i, big).0).collect();
            let items = self.join_items(&rendered, 2);
            let text = self.tpl("list", Ctx::new().set("items", items.clone()), e.span);
            return close_on_own_line(text, &items);
        }
        // the values of a map literal where a map of exact numbers goes (`m: <string, bigdouble> = { "x": 0.3 }`)
        if let Some(TypeKind::Map(_, value)) = want.map(|t| strip_nullable(t.clone()).kind)
            && let Some(big) = num_kind_of(&value).filter(|k| k.is_big())
            && matches!(e.kind, ExprKind::Object(_))
        {
            self.exact_values = Some(big);
            return self.expr(e).0;
        }
        // a literal where an exact number goes is written as one (`x: bigint = 5`)
        if let Some(big) = want.map(|t| strip_nullable(t.clone())).as_ref().and_then(num_kind_of).filter(|k| k.is_big())
            && let Some(n) = number_literal(e)
        {
            return self.big_literal(e, n, big).0;
        }
        // a list where a list of `double` goes: each item of a literal is written as one; a list of `int` is given as
        // a new list of its values (`int_list_to_double`)
        if let Some(TypeKind::List(item)) = want.map(|t| strip_nullable(t.clone()).kind)
            && wants_double(&item)
        {
            if let ExprKind::List(items) = &e.kind
                && items.iter().all(|i| !matches!(i.kind, ExprKind::Spread(_) | ExprKind::ListIf { .. }))
                && items.iter().any(|i| self.is_int(i))
            {
                let rendered: Vec<String> = items.iter().map(|i| self.expr_as(i, Some(&item))).collect();
                let items = self.join_items(&rendered, 2);
                let text = self.tpl("list", Ctx::new().set("items", items.clone()), e.span);
                return close_on_own_line(text, &items);
            }
            // (where an int is a double, only a list something else holds needs the copy: a new one has no other reader)
            let held = matches!(e.kind, ExprKind::Name(_) | ExprKind::Member { .. } | ExprKind::Index { .. });
            if !matches!(e.kind, ExprKind::List(_))
                && self.has("int_list_to_double")
                && (held || self.has("int_to_double"))
                && self.static_type(e).is_some_and(|t| matches!(&t.kind, TypeKind::List(i) if is_named(i, "int")))
            {
                let v = self.expr(e);
                let v = self.wrap(v, P_POSTFIX);
                return self.tpl("int_list_to_double", Ctx::new().set("expr", v), e.span);
            }
        }
        // a literal given for `any`: the literals inside it hold `any` too (Dart would type them by what they hold)
        self.any_literal = want.map_or(0, any_level);
        let (text, prec) = self.expr(e);
        self.any_literal = 0;
        let wants = want.is_some_and(wants_double);
        // an `int` where a `double` goes is converted, where the target tells them apart (`int_to_double`)
        if wants && self.has("int_to_double") && number_literal(e).is_none() && self.is_int(e) {
            let v = self.wrap((text.clone(), prec), P_POSTFIX);
            return self.tpl("int_to_double", Ctx::new().set("expr", v).set("value", text), e.span);
        }
        if !self.d.options.decimal_literals {
            return text;
        }
        let int_literal = match &e.kind {
            ExprKind::Number(n) => n.kind == NumberKind::Int,
            ExprKind::Unary { op: UnaryOp::Neg, expr } => {
                matches!(&expr.kind, ExprKind::Number(n) if n.kind == NumberKind::Int)
            }
            _ => false,
        };
        // only a decimal number: `0xff` and `0b1` stay as they are
        let plain = text.trim_start_matches('-').chars().all(|c| c.is_ascii_digit() || c == '_');
        if wants && int_literal && plain { format!("{text}.0") } else { text }
    }

    /// Whether a value is known to be an `int` (never one that may be missing).
    fn is_int(&self, e: &Expr) -> bool {
        self.static_type(e).is_some_and(|t| is_named(&t, "int"))
    }

    /// The type each type parameter takes in a call, read from the arguments given for the parameters that name it
    /// (`first<T>(xs: T[])` with an `int[]`: T is `int`).
    fn bind_generics(&self, generics: &[String], params: &[Param], args: &[Arg]) -> HashMap<String, Type> {
        let mut bound = HashMap::new();
        for (i, a) in args.iter().enumerate() {
            let param = match &a.name {
                Some(n) => params.iter().find(|p| p.name.name == n.name),
                None => params.get(i),
            };
            if let Some(want) = param.and_then(|p| p.ty.as_ref())
                && let Some(got) = self.static_type(&a.value)
            {
                unify_type(want, &got, generics, &mut bound);
            }
        }
        bound
    }

    /// N0119 where an exact number meets another number type: an argument, a return, an assignment (a declaration
    /// checks every basic type with `check_value_type`).
    fn check_big_value(&mut self, declared: &Type, value: &Expr) {
        let want_big = num_kind_of(&strip_nullable(declared.clone())).is_some_and(|k| k.is_big());
        if want_big || self.big_kind(value).is_some() {
            self.check_value_type(declared, value);
        }
    }

    fn check_value_type(&mut self, declared: &Type, value: &Expr) {
        const BASIC: [&str; 6] = ["int", "double", "string", "boolean", "bigint", "bigdouble"];
        let basic = |t: &Type| match &t.kind {
            TypeKind::Named { name, args } if args.is_empty() && BASIC.contains(&name.as_str()) => Some(name.clone()),
            _ => None,
        };
        let want = match &declared.kind {
            TypeKind::Nullable(inner) => basic(inner),
            _ => basic(declared),
        };
        let (Some(want), Some(got)) = (want, self.static_type(value).as_ref().and_then(basic)) else { return };
        if want == got || (want == "double" && got == "int") {
            return;
        }
        let number = |t: &str| matches!(t, "int" | "double" | "bigint" | "bigdouble");
        if number(&want) && number(&got) && (want.starts_with("big") || got.starts_with("big")) {
            // a literal takes the exact type of its place (a decimal one where a bigint goes: `big_literal` says it)
            if want.starts_with("big") && number_literal(value).is_some() {
                return;
            }
            let src = self.src_text_any(value.span);
            let to = match want.as_str() {
                "int" => "toInt()!",
                "double" => "toDouble()",
                "bigint" => "toBigInt()",
                _ => "toBigDouble()",
            };
            self.error(
                codes::BIG_MIX,
                value.span,
                format!("this value is {} {got}, and the name is declared {want}: an exact number is never converted silently; write {src}.{to}", if got == "int" { "an" } else { "a" }),
            );
            return;
        }
        self.error(
            codes::WRONG_TYPE,
            value.span,
            format!("this value is {} {got}, and the name is declared {want}: change the value or the type", if got == "int" { "an" } else { "a" }),
        );
    }

    fn assign(&mut self, a: &Assign) -> String {
        // `pieces = ~pieces(raw)` inside the module that has a method `pieces`: a method is not a variable
        if let ExprKind::Name(n) = &a.target.kind
            && self.lookup_local(n).is_none()
            && let Some(m) = self.module.as_ref().map(|m| m.name.clone())
            && self.decl_info(&m).is_some_and(|i| i.methods.contains_key(n))
        {
            self.error(
                codes::BAD_ASSIGN_TARGET,
                a.target.span,
                format!("'{n}' is a method of '{m}': it cannot be assigned; give the variable another name"),
            );
        }
        // `given = x` in a method of `Member: Chat`: it writes Chat's attribute, which the subclass may not know of
        if let ExprKind::Name(n) = &a.target.kind
            && self.lookup_local(n).is_none()
            && let Some(m) = self.module.as_ref().filter(|m| m.inherited.contains(n))
        {
            let msg = format!("'{n}' is an attribute '{}' inherits: this writes it; write ${n} to say the attribute is meant, or give the local another name", m.name);
            self.diags.push(Diagnostic::warning(codes::INHERITED_ASSIGN, a.target.span, msg).with_fix(a.target.span, format!("${n}")));
        }
        if a.op == AssignOp::Set
            && let Some(code) =
                self.assign_branching(a).or_else(|| self.destructure(a)).or_else(|| self.cascade_statements(a))
        {
            return code;
        }
        if let Some(t) = &a.ty
            && a.op == AssignOp::Set
        {
            self.check_value_type(t, &a.value);
        }
        // `r: Result<E, T> = call()` keeps the Result; `x = call()` unwraps it (x is the Ok value)
        let value_result = self.result_info(&a.value, false);
        // also a name already typed Result given another one (`chosen = gifs.pick(...)`)
        let kept_name = match &a.target.kind {
            ExprKind::Name(n) if a.ty.is_none() => self.var_type(n).is_some_and(|t| self.result_type(&t).is_some()),
            _ => false,
        };
        if kept_name || a.ty.as_ref().is_some_and(|t| self.result_type(t).is_some()) {
            self.keep_next = true;
        } else if value_result.is_some()
            && let ExprKind::Name(n) = &a.target.kind
        {
            self.temp_hint = Some(n.clone());
        }
        if let ExprKind::Name(n) = &a.target.kind
            && a.op == AssignOp::Set
            && self.lookup_local(n).is_none()
            && !self.is_member(n)
        {
            // first assignment: a declaration
            let value = self.expr_as(&a.value, a.ty.as_ref());
            self.temp_hint = None;
            let known = a.ty.clone().or_else(|| match &a.value.kind {
                // a kind that keeps its Results (tests) holds the Result itself; elsewhere it is unwrapped
                _ if value_result.is_some() && self.cur_kind.is_some_and(|k| k.keep_results) => value_result.as_ref().and_then(|r| {
                    let (ok, err) = (r.ok.clone()?, r.err.clone().unwrap_or_else(|| named_type("Error", Vec::new(), a.span)));
                    Some(named_type("Result", vec![err, ok], a.span))
                }),
                _ if value_result.is_some() => value_result.as_ref().and_then(|r| r.ok.clone()),
                ExprKind::Call { callee, type_args, .. } => match &callee.kind {
                    ExprKind::Name(c) if is_pascal(c) && self.decl_info(c).is_some() => {
                        // with its type parameters when they are known (`Box("hi")` is a `Box<string>`)
                        self.static_type(&a.value).or_else(|| {
                            Some(Type { span: a.span, kind: TypeKind::Named { name: c.clone(), args: Vec::new() } })
                        })
                    }
                    // `Map<string, int>()`: the platform's collections, for `for k, v in m` and `k in m`
                    ExprKind::Name(c) if matches!(c.as_str(), "Map" | "Set" | "List") => {
                        Some(Type { span: a.span, kind: TypeKind::Named { name: c.clone(), args: type_args.clone() } })
                    }
                    _ => None,
                },
                // a map literal: `k in o` asks for a key
                ExprKind::Object(_) => {
                    let any = || Box::new(Type { span: a.span, kind: TypeKind::Named { name: "dynamic".into(), args: Vec::new() } });
                    Some(Type { span: a.span, kind: TypeKind::Map(any(), any()) })
                }
                _ => None,
            })
            // the static type of the value (a literal, a library member, a declared call): for the library
            .or_else(|| if value_result.is_some() { None } else { self.static_type(&a.value) });
            let mutable = self.frames.iter().rev().any(|f| f.mutable.contains(n));
            let out = self.declare_local(n);
            if let Some(t) = known
                && let Some(f) = self.frames.last_mut()
            {
                f.types.insert(n.clone(), t);
            }
            let ty = a.ty.as_ref().map(|t| self.ty(t));
            let key = self.const_key(mutable);
            return self.tpl(key, Ctx::new().set("name", out).opt("type", ty).set("value", value), a.span);
        }
        // `m["a"] += 1` where a map's read is nullable (Dart): the map updates the value it has (`map_compound`)
        if !matches!(a.op, AssignOp::Set | AssignOp::Coalesce)
            && self.has("map_compound")
            && let ExprKind::Index { object, index } = &a.target.kind
            && {
                let (is_map, is_object) = self.map_kind(object);
                is_map || is_object
            }
        {
            let o = self.expr(object);
            let o = self.wrap(o, P_POSTFIX);
            let k = self.expr(index).0;
            let value = self.expr(&a.value).0;
            let op = a.op.as_str().trim_end_matches('=').to_string();
            let ctx = Ctx::new().set("object", o).set("key", k).set("op", op).set("value", value);
            return self.tpl("map_compound", ctx, a.span);
        }
        // a variable of the file assigned inside a function
        if let ExprKind::Name(n) = &a.target.kind
            && self.frames.len() > 1
            && !self.fn_names.is_empty()
            && self.frames.iter().position(|f| f.vars.contains_key(n)) == Some(0)
            && let Some(out) = self.frames[0].vars.get(n).cloned()
            && !self.global_names.contains(&out)
            && self.closures.is_empty()
        {
            self.global_names.push(out);
        }
        // a variable of the function around a block lambda, assigned inside it
        if let ExprKind::Name(n) = &a.target.kind
            && let Some(base) = self.closures.last().map(|c| c.base)
            && let Some(pos) = self.frames.iter().rposition(|f| f.vars.contains_key(n))
            && pos < base
            && let Some(out) = self.frames[pos].vars.get(n).cloned()
            && let Some(c) = self.closures.last_mut()
        {
            let list = if pos == 0 { &mut c.globals } else { &mut c.outer };
            if !list.contains(&out) {
                list.push(out);
            }
        }
        let keep = std::mem::take(&mut self.keep_next);
        self.assign_target = true;
        let target = self.expr(&a.target).0;
        self.assign_target = false;
        self.keep_next = keep;
        // `x >>>= 1`, `x **= 2`, `x ??= y`: a target without that compound operator (its operator template is
        // not a plain symbol) gets `x = x op y`
        let binary = match a.op {
            AssignOp::Set => None,
            AssignOp::Add => Some(BinaryOp::Add),
            AssignOp::Sub => Some(BinaryOp::Sub),
            AssignOp::Mul => Some(BinaryOp::Mul),
            AssignOp::Div => Some(BinaryOp::Div),
            AssignOp::Rem => Some(BinaryOp::Rem),
            AssignOp::Coalesce => Some(BinaryOp::Coalesce),
            AssignOp::BitAnd => Some(BinaryOp::BitAnd),
            AssignOp::BitOr => Some(BinaryOp::BitOr),
            AssignOp::BitXor => Some(BinaryOp::BitXor),
            AssignOp::Shl => Some(BinaryOp::Shl),
            AssignOp::Shr => Some(BinaryOp::Shr),
            AssignOp::UShr => Some(BinaryOp::UShr),
        };
        if let Some(op) = binary
            && (self.d.operators.get(op.key()).is_some_and(|t| !t.value.is_constant()) || self.big_kind(&a.target).is_some())
        {
            let expr = Expr {
                span: a.span,
                kind: ExprKind::Binary { op, left: Box::new(a.target.clone()), right: Box::new(a.value.clone()) },
            };
            let value = self.expr(&expr).0;
            self.temp_hint = None;
            return self.tpl("assign", Ctx::new().set("target", target).set("op", "=").set("value", value), a.span);
        }
        let target_type = if a.op == AssignOp::Set { self.static_type(&a.target) } else { None };
        if let Some(t) = a.ty.as_ref().or(target_type.as_ref()) {
            self.check_big_value(&t.clone(), &a.value);
        }
        let value = self.expr_as(&a.value, a.ty.as_ref().or(target_type.as_ref()));
        self.temp_hint = None;
        self.tpl("assign", Ctx::new().set("target", target).set("op", a.op.as_str()).set("value", value), a.span)
    }

    /// The `..` lines of a cascade, with the object written as `placeholder` (Dart: empty, so the
    /// member template gives `.color` and the cascade template adds the other dot).
    fn cascade_sections(&mut self, sections: &[CascadeSection], placeholder: String) -> Vec<String> {
        self.cascade_self.push(placeholder);
        let mut out = Vec::new();
        for sec in sections {
            let access = self.expr(&sec.access).0;
            out.push(match &sec.assign {
                Some((op, v)) => {
                    let v = self.expr(v).0;
                    format!("{access} {} {v}", op.as_str())
                }
                None => access,
            });
        }
        self.cascade_self.pop();
        out
    }

    /// `paint = Paint()` + `..color = red` with options.cascade_statements: the declaration and one
    /// statement per section (`paint.color = red;`).
    /// The template of a declared variable: a constant of the file is exported where the target asks for it
    /// (`toplevel_const_decl`: TypeScript's `export const`).
    fn const_key(&self, mutable: bool) -> &'static str {
        if mutable {
            "let_decl"
        } else if self.frames.len() == 1 && self.module.is_none() && self.has("toplevel_const_decl") {
            "toplevel_const_decl"
        } else {
            "const_decl"
        }
    }

    fn cascade_statements(&mut self, a: &Assign) -> Option<String> {
        let ExprKind::Cascade { target, sections } = &a.value.kind else {
            return None;
        };
        let ExprKind::Name(n) = &a.target.kind else {
            return None;
        };
        if !self.d.options.cascade_statements || self.lookup_local(n).is_some() || self.is_member(n) {
            return None;
        }
        let value = self.expr(target).0;
        let mutable = self.frames.iter().rev().any(|f| f.mutable.contains(n));
        let out = self.declare_local(n);
        let ty = a.ty.as_ref().map(|t| self.ty(t));
        let key = self.const_key(mutable);
        let mut lines =
            vec![self.tpl(key, Ctx::new().set("name", out.clone()).opt("type", ty).set("value", value), a.span)];
        for sec in self.cascade_sections(sections, out) {
            lines.push(format!("{sec};"));
        }
        Some(lines.join("\n"))
    }

    /// `[a, ...rest] = xs`, `{ name, "k": v } = map`: all the names are new (a declaration) or all
    /// already exist (an assignment).
    fn destructure(&mut self, a: &Assign) -> Option<String> {
        if !matches!(a.target.kind, ExprKind::List(_) | ExprKind::Object(_)) {
            return None;
        }
        let names = analysis::pattern_names(&a.target);
        let existing: Vec<&String> =
            names.iter().filter(|n| self.lookup_local(n).is_some() || self.is_member(n)).collect();
        if !existing.is_empty() && existing.len() != names.len() {
            let list = existing.iter().map(|n| format!("'{n}'")).collect::<Vec<_>>().join(", ");
            self.error(
                codes::MIXED_PATTERN,
                a.target.span,
                format!("this pattern mixes names that already exist ({list}) with new ones; use only new names or only existing ones"),
            );
            return Some(String::new());
        }
        let declare = existing.is_empty();
        let value_type = self.static_type(&a.value);
        let value = self.expr(&a.value).0;
        if !self.d.options.map_patterns
            && let ExprKind::Object(entries) = &a.target.kind
        {
            return Some(self.map_entries(entries, declare, value, a, value_type.as_ref()));
        }
        if declare {
            let mutable = names.iter().any(|n| self.frames.iter().rev().any(|f| f.mutable.contains(n)));
            let pattern = self.pattern(&a.target, true);
            // `[first, ...rest] = xs`: the names take the element type, the spread the list's
            if let ExprKind::List(items) = &a.target.kind
                && let Some(t) = value_type
                && let Some(elem) = elem_of(&t)
            {
                for item in items {
                    let (name, ty) = match &item.kind {
                        ExprKind::Name(n) => (n, elem.clone()),
                        ExprKind::Spread(inner) => match &inner.kind {
                            ExprKind::Name(n) => (n, strip_nullable(t.clone())),
                            _ => continue,
                        },
                        _ => continue,
                    };
                    if let Some(f) = self.frames.last_mut() {
                        f.types.insert(name.clone(), ty);
                    }
                }
            }
            let key = if mutable { "let_decl" } else { "const_decl" };
            return Some(self.tpl(key, Ctx::new().set("name", pattern).set("value", value), a.span));
        }
        let pattern = self.pattern(&a.target, false);
        Some(self.tpl("pattern_assign", Ctx::new().set("target", pattern).set("value", value), a.span))
    }

    /// `{ low, "k": v } = map` in a target without map patterns (`options.map_patterns = false`): one line per
    /// name, each reading its key.
    fn map_entries(
        &mut self,
        entries: &[ObjEntry],
        declare: bool,
        value: String,
        a: &Assign,
        value_type: Option<&Type>,
    ) -> String {
        let mut lines = Vec::new();
        // a value that is not a name is read once
        let source = if matches!(a.value.kind, ExprKind::Name(_)) {
            value
        } else {
            let temp = self.temp_result("entries");
            let temp = self.declare_local(&temp);
            lines.push(self.tpl("const_decl", Ctx::new().set("name", temp.clone()).set("value", value), a.span));
            temp
        };
        let entry_type = value_type.and_then(map_types).map(|(_, v)| v);
        for en in entries {
            let (key, name, span) = match en {
                ObjEntry::Shorthand(i) => (i.name.clone(), i.name.clone(), i.span),
                ObjEntry::Pair { key: ObjKey::Ident(i), value: Expr { kind: ExprKind::Name(n), span } } => {
                    (i.name.clone(), n.clone(), *span)
                }
                ObjEntry::Pair { key: ObjKey::Str(k), value: Expr { kind: ExprKind::Name(n), span } } => {
                    (k.clone(), n.clone(), *span)
                }
                _ => continue,
            };
            let key = self.tpl("object_key_string", Ctx::new().set("key", key), span);
            let read = self.tpl("index", Ctx::new().set("object", source.clone()).set("index", key), span);
            lines.push(if declare {
                let mutable = self.frames.iter().rev().any(|f| f.mutable.contains(&name));
                let out = self.declare_local(&name);
                if let (Some(t), Some(f)) = (&entry_type, self.frames.last_mut()) {
                    f.types.insert(name.clone(), t.clone());
                }
                let key = if mutable { "let_decl" } else { "const_decl" };
                self.tpl(key, Ctx::new().set("name", out).set("value", read), span)
            } else {
                let target = self.name_value(&name, span);
                self.tpl("assign", Ctx::new().set("target", target).set("op", "=").set("value", read), span)
            });
        }
        lines.join("\n")
    }

    fn pattern(&mut self, p: &Expr, declare: bool) -> String {
        match &p.kind {
            ExprKind::Name(n) if n == "_" => self.tpl("pattern_ignore", Ctx::new(), p.span),
            ExprKind::Name(n) => {
                if declare {
                    self.declare_local(n)
                } else {
                    self.name_value(n, p.span)
                }
            }
            ExprKind::Spread(x) => {
                let v = self.pattern(x, declare);
                self.tpl("spread_arg", Ctx::new().set("expr", v), p.span)
            }
            ExprKind::List(items) => {
                let items: Vec<String> = items.iter().map(|x| self.pattern(x, declare)).collect();
                self.tpl("list", Ctx::new().set("items", items.join(", ")), p.span)
            }
            ExprKind::Object(entries) => {
                let mut out = Vec::new();
                for en in entries {
                    out.push(match en {
                        ObjEntry::Shorthand(i) => {
                            let value =
                                self.pattern(&Expr { span: i.span, kind: ExprKind::Name(i.name.clone()) }, declare);
                            if value == i.name {
                                self.tpl("object_shorthand", Ctx::new().set("key", &i.name), i.span)
                            } else {
                                let k = self.tpl("object_key_ident", Ctx::new().set("key", &i.name), i.span);
                                self.tpl("object_entry", Ctx::new().set("key", k).set("value", value), i.span)
                            }
                        }
                        ObjEntry::Pair { key, value } => {
                            let k = match key {
                                ObjKey::Ident(i) => {
                                    self.tpl("object_key_ident", Ctx::new().set("key", &i.name), i.span)
                                }
                                ObjKey::Str(s) => self.tpl("object_key_string", Ctx::new().set("key", s), p.span),
                            };
                            let v = self.pattern(value, declare);
                            self.tpl("object_entry", Ctx::new().set("key", k).set("value", v), p.span)
                        }
                        ObjEntry::Spread(_) => String::new(),
                    });
                }
                self.tpl("object", Ctx::new().set("entries", out.join(", ")), p.span)
            }
            _ => self.expr(p).0,
        }
    }

    /// `x = if ...` / `x = match ...` with branches of several lines: x is declared, and the last line
    /// of each branch is assigned to it. Branches of one expression stay a ternary (see `expr`).
    fn assign_branching(&mut self, a: &Assign) -> Option<String> {
        // with lazy imports, a branch is a block that can import what only it uses (one-line branches too)
        let blocks = self.lazy.on && self.lazy.marking;
        match &a.value.kind {
            ExprKind::If(i) if !single_expr_if(i) || blocks => {
                if i.otherwise.is_none() {
                    self.error(codes::BRANCHING_VALUE, i.span, "an if used as a value needs an else branch");
                    return Some(String::new());
                }
            }
            ExprKind::Match(m) if !single_expr_match(m) || blocks => {
                let exhaustive = match self.result_arms(m) {
                    Some(arms) => Self::result_arms_exhaustive(&arms),
                    None => m.arms.iter().any(|arm| arm.patterns.iter().any(|p| matches!(p, Pattern::Wildcard(_)))),
                };
                if !exhaustive {
                    self.error(codes::BRANCHING_VALUE, m.span, "a match used as a value needs a '_ ->' arm");
                    return Some(String::new());
                }
            }
            _ => return None,
        }
        let mut out = String::new();
        let target = match &a.target.kind {
            ExprKind::Name(n) if self.lookup_local(n).is_none() && !self.is_member(n) => {
                let name = self.declare_local(n);
                // no type written: the one its branches give (`var n;` would be dynamic)
                let ty = a.ty.clone().or_else(|| self.static_type(&a.value)).map(|t| self.ty(&t));
                out.push_str(&self.tpl("declare", Ctx::new().set("name", name.clone()).opt("type", ty), a.span));
                out.push('\n');
                name
            }
            _ => self.expr(&a.target).0,
        };
        let tail = Tail::Assign(target);
        let code = match &a.value.kind {
            ExprKind::If(i) => self.if_stmt(i, &tail),
            ExprKind::Match(m) => self.match_stmt(m, &tail),
            _ => unreachable!(),
        };
        out.push_str(&code);
        Some(out)
    }

    fn if_stmt(&mut self, i: &If, tail: &Tail) -> String {
        let mut out = String::new();
        for (idx, (cond, body)) in i.branches.iter().enumerate() {
            self.check_boolean(cond);
            // `if not context.mounted` (or `if context.mounted`): the screen is checked after the wait
            let mut mounted = false;
            analysis::walk_expr(cond, &mut |x| mounted |= matches!(&x.kind, ExprKind::Member { name, .. } if name.name == "mounted"));
            if mounted {
                self.gap = None;
            }
            // an else-if condition may not run: it cannot unwrap a Result before the if
            self.hoist_blocked += u32::from(idx > 0);
            let c = self.expr(cond).0;
            self.hoist_blocked -= u32::from(idx > 0);
            // `if x is Dog`: inside the branch x is a Dog, as it is for every target's own checker
            let is = self.narrowing(Some(cond));
            let fields = if i.branches.len() == 1 { self.null_checked_fields(cond, true) } else { Vec::new() };
            let added = self.narrow(fields);
            let locals = self.null_checked_locals(cond, true, body);
            let proven = self.prove(locals);
            let b = self.narrowed(is, |e| e.block(body, tail));
            self.unnarrow(added);
            for n in proven {
                self.proven_locals.remove(&n);
            }
            let key = if idx == 0 { "if" } else { "else_if" };
            out.push_str(&self.tpl(key, Ctx::new().set("cond", c).set("body", b), i.span));
        }
        if let Some(b) = &i.otherwise {
            let fields = match i.branches.as_slice() {
                [(cond, _)] => self.null_checked_fields(cond, false),
                _ => Vec::new(),
            };
            let added = self.narrow(fields);
            let locals = match i.branches.as_slice() {
                [(cond, _)] => self.null_checked_locals(cond, false, b),
                _ => Vec::new(),
            };
            let proven = self.prove(locals);
            let body = self.block(b, tail);
            self.unnarrow(added);
            for n in proven {
                self.proven_locals.remove(&n);
            }
            out.push_str(&self.tpl("else", Ctx::new().set("body", body), i.span));
        }
        out
    }

    /// A condition is a boolean, as in Rust: a value known to be of another type is N0123. A value whose type is not
    /// known (`any`, a library's) and a `boolean?` (its null check may be around it) are not judged.
    fn check_boolean(&mut self, e: &Expr) {
        let Some(t) = self.static_type(e) else { return };
        // (an optional parameter or a field: its type does not say it may be null)
        let maybe = matches!(&e.kind, ExprKind::Name(n) if self.frames.iter().any(|f| f.optional.contains(n)) || self.lookup_local(n).is_none())
            || matches!(e.kind, ExprKind::Member { .. } | ExprKind::SelfField(_));
        let nullable = maybe || matches!(t.kind, TypeKind::Nullable(_));
        let inner = strip_nullable(t);
        let shown = match &e.kind {
            ExprKind::Binary { .. } | ExprKind::Ternary { .. } | ExprKind::Unary { .. } => "(...)".to_string(),
            _ => self.src_text_any(e.span),
        };
        let ask = match receiver_base(&inner) {
            Recv::Base("boolean") | Recv::Unknown => return,
            Recv::Base("string" | "list" | "map" | "set" | "bytes") if nullable => format!("{shown} != null` or `not {shown}.isEmpty"),
            Recv::Base("string" | "list" | "map" | "set" | "bytes") => format!("not {shown}.isEmpty"),
            Recv::Base("int" | "double" | "bigint" | "bigdouble") if !nullable => format!("{shown} != 0"),
            Recv::Base("int" | "double" | "bigint" | "bigdouble") => format!("{shown} != 0` or `{shown} != null"),
            Recv::Base(_) => format!("{shown} != null"),
            Recv::Other => match &inner.kind {
                TypeKind::Named { name, .. } if nullable || self.decl_info(name).is_some() => format!("{shown} != null"),
                _ => return,
            },
        };
        if self.not_boolean.insert((e.span.start, e.span.end)) {
            self.error(codes::NOT_A_BOOLEAN, e.span, format!("a condition is a boolean, and this is not one; write what is asked: `{ask}`"));
        }
    }

    /// Whether the name `n` is read here as a field a null check narrowed, so its read carries the `!`.
    fn reads_narrowed_field(&self, n: &str) -> bool {
        !self.d.options.narrow_fields
            && !self.assign_target
            && self.narrowed_fields.contains(n)
            && self.lookup_local(n).is_none()
            && self.is_member(n)
            && !self.provided.contains_key(n)
    }

    /// The nullable fields of the module that `cond` proves not null when it is `when` (`id != null` true,
    /// `id == null` false; `a != null and b != null` true proves both). Only for a target that does not narrow them.
    fn null_checked_fields(&self, cond: &Expr, when: bool) -> Vec<String> {
        if self.d.options.narrow_fields {
            return Vec::new();
        }
        let ExprKind::Binary { op, left, right } = &cond.kind else { return Vec::new() };
        match op {
            BinaryOp::And if when => {
                let mut out = self.null_checked_fields(left, true);
                out.extend(self.null_checked_fields(right, true));
                out
            }
            BinaryOp::Or if !when => {
                let mut out = self.null_checked_fields(left, false);
                out.extend(self.null_checked_fields(right, false));
                out
            }
            BinaryOp::Eq | BinaryOp::NotEq if (*op == BinaryOp::NotEq) == when => {
                let named = match (&left.kind, &right.kind) {
                    (ExprKind::Name(n), ExprKind::Null) | (ExprKind::Null, ExprKind::Name(n)) => n,
                    _ => return Vec::new(),
                };
                // a nullable field (`label?: string`, `label: string?`) or an optional constructor parameter (`id?: int`)
                let module = self.module.as_ref().map(|m| m.name.clone());
                let optional_param = module.as_deref().and_then(|m| self.decl_info(m)).is_some_and(|i| {
                    i.params.iter().any(|p| p.name.name == *named && (p.optional || p.ty.as_ref().is_some_and(|t| matches!(t.kind, TypeKind::Nullable(_)))) && p.default.is_none())
                });
                let nullable = self.lookup_local(named).is_none()
                    && self.is_member(named)
                    && (optional_param
                        || module.and_then(|m| self.field_type(&m, named)).is_some_and(|t| matches!(t.kind, TypeKind::Nullable(_))));
                if nullable { vec![named.clone()] } else { Vec::new() }
            }
            _ => Vec::new(),
        }
    }

    /// Marks fields as narrowed; gives back the ones that were not, to unmark them where the narrowing ends.
    fn narrow(&mut self, fields: Vec<String>) -> Vec<String> {
        fields.into_iter().filter(|f| self.narrowed_fields.insert(f.clone())).collect()
    }

    fn unnarrow(&mut self, added: Vec<String>) {
        for f in added {
            self.narrowed_fields.remove(&f);
        }
    }

    /// N0229 once per wait: `what` reached through the screen's context after the function waited.
    fn context_after_await(&mut self, what: &str, span: Span) {
        if self.gap.take().is_some() {
            self.diags.push(Diagnostic::warning(
                codes::CONTEXT_AFTER_AWAIT,
                span,
                format!("{what} is used after a `~` of this method: the screen may be gone by then. Do not wait in the screen: a confirmation calls on its answer (`SynapsisDialog.danger(..., onAccept = () => ...)`), an effect after a call is the manager's, said with an event; or check `if not context.mounted` then `return` first"),
            ));
        }
    }

    /// The locals `cond` proves not null when it is `when` (`user != null` true, `user == null` false, both sides
    /// of an `and`), leaving out those `body` assigns again.
    fn null_checked_locals(&self, cond: &Expr, when: bool, body: &Block) -> Vec<String> {
        fn names(cond: &Expr, when: bool, out: &mut Vec<String>) {
            let ExprKind::Binary { op, left, right } = &cond.kind else { return };
            match op {
                BinaryOp::And if when => {
                    names(left, true, out);
                    names(right, true, out);
                }
                BinaryOp::Or if !when => {
                    names(left, false, out);
                    names(right, false, out);
                }
                BinaryOp::Eq | BinaryOp::NotEq if (*op == BinaryOp::NotEq) == when => match (&left.kind, &right.kind) {
                    (ExprKind::Name(n), ExprKind::Null) | (ExprKind::Null, ExprKind::Name(n)) => out.push(n.clone()),
                    _ => {}
                },
                _ => {}
            }
        }
        let mut out = Vec::new();
        names(cond, when, &mut out);
        let assigned = analysis::assigned_in(&body.stmts);
        out.retain(|n| self.lookup_local(n).is_some() && !assigned.contains(n));
        out
    }

    /// Marks locals as proven not null; gives back the ones that were not, to unmark them where the branch ends.
    fn prove(&mut self, locals: Vec<String>) -> Vec<String> {
        locals.into_iter().filter(|n| self.proven_locals.insert(n.clone())).collect()
    }

    fn for_stmt(&mut self, f: &For) -> String {
        if f.vars.len() == 2 {
            // a Map object (not a map literal): TypeScript iterates it directly, not with Object.entries
            let is_map = match &f.iter.kind {
                ExprKind::Name(n) => self.frames.iter().rev().find_map(|fr| fr.types.get(n)).is_some_and(
                    |t| matches!(&t.kind, TypeKind::Named { name, .. } if name == "Map"),
                ),
                ExprKind::Call { callee, .. } => matches!(&callee.kind, ExprKind::Name(c) if c == "Map"),
                _ => false,
            };
            // the two names are a map's key and value: on a list every target would read something else
            let listed = matches!(&f.iter.kind, ExprKind::List(_) | ExprKind::Str(_) | ExprKind::Binary { op: BinaryOp::Range, .. })
                || self.static_type(&f.iter).is_some_and(|t| match strip_nullable(t).kind {
                    TypeKind::List(_) => true,
                    TypeKind::Named { name, .. } => matches!(name.as_str(), "List" | "Set" | "string"),
                    _ => false,
                });
            if listed {
                let (a, b) = (&f.vars[0].name, &f.vars[1].name);
                let msg = format!("`for {a}, {b} in` reads the keys and the values of a map, and this is not one: `for {a} in` reads each item, `for i in 0..xs.length` each position (`xs[i]`)");
                self.error(codes::WRONG_TYPE, f.iter.span, msg);
            }
            let iter = self.expr(&f.iter);
            // `{{iter_member}}.items()`: `m ?? {}` keeps its parentheses before a member
            let iter_member = self.wrap(iter.clone(), P_POSTFIX);
            let iter = iter.0;
            let key = self.declare_local(&f.vars[0].name);
            let value = self.declare_local(&f.vars[1].name);
            if let Some(t) = self.static_type(&f.iter)
                && let Some((k, v)) = map_types(&t)
                && let Some(fr) = self.frames.last_mut()
            {
                fr.types.insert(f.vars[0].name.clone(), k);
                fr.types.insert(f.vars[1].name.clone(), v);
            }
            let body = self.loop_body(&f.body);
            return self.tpl(
                "for_entries",
                Ctx::new()
                    .set("key", key)
                    .set("value", value)
                    .set("iter", iter)
                    .set("iter_member", iter_member)
                    .set("body", body)
                    .flag("map", is_map),
                f.span,
            );
        }
        if let ExprKind::Binary { op: BinaryOp::Range, left, right } = &f.iter.kind {
            let start = self.expr(left).0;
            let end = self.expr(right);
            // `i < (n ?? 0)`: a bound looser than a comparison
            let end_infix = self.wrap(end.clone(), BinaryOp::Add.precedence());
            let end = end.0;
            let var = self.declare_local(&f.vars[0].name);
            if let Some(fr) = self.frames.last_mut() {
                fr.types.insert(f.vars[0].name.clone(), named_type("int", Vec::new(), f.span));
            }
            let body = self.loop_body(&f.body);
            return self.tpl(
                "for_range",
                Ctx::new().set("var", var).set("start", start).set("end", end).set("end_infix", end_infix).set("body", body),
                f.span,
            );
        }
        let iter = self.expr(&f.iter).0;
        let var = self.declare_local(&f.vars[0].name);
        if let Some(t) = self.static_type(&f.iter).and_then(|t| elem_of(&t))
            && let Some(fr) = self.frames.last_mut()
        {
            fr.types.insert(f.vars[0].name.clone(), t);
        }
        let body = self.loop_body(&f.body);
        self.tpl("for_in", Ctx::new().set("var", var).set("iter", iter).set("body", body), f.span)
    }

    /// The local a condition narrows (`x is Dog`): its name and the type it has where the condition holds.
    fn narrowing(&self, cond: Option<&Expr>) -> Option<(String, Type)> {
        match cond.map(|c| &c.kind) {
            Some(ExprKind::Is { expr, ty }) => match &expr.kind {
                ExprKind::Name(n) if self.lookup_local(n).is_some() => Some((n.clone(), ty.clone())),
                _ => None,
            },
            _ => None,
        }
    }

    /// Writes with a local narrowed to a type (`narrowing`), then gives it back the type it had.
    fn narrowed<T>(&mut self, is: Option<(String, Type)>, f: impl FnOnce(&mut Self) -> T) -> T {
        let before = is.as_ref().and_then(|(n, ty)| self.frames.last_mut().map(|f| f.types.insert(n.clone(), ty.clone())));
        let out = f(self);
        if let (Some((n, _)), Some(old), Some(f)) = (is, before, self.frames.last_mut()) {
            match old {
                Some(t) => f.types.insert(n, t),
                None => f.types.remove(&n),
            };
        }
        out
    }

    /// Condition of one match arm: `subject == value`, `subject is T`, joined with `or`.
    fn arm_condition(&mut self, subject: &Expr, patterns: &[Pattern]) -> Option<Expr> {
        let mut cond: Option<Expr> = None;
        for p in patterns {
            let c = match p {
                Pattern::Wildcard(_) => return None,
                Pattern::Value(v) => Expr {
                    span: v.span,
                    kind: ExprKind::Binary {
                        op: BinaryOp::Eq,
                        left: Box::new(subject.clone()),
                        right: Box::new(v.clone()),
                    },
                },
                Pattern::Is(t) => {
                    Expr { span: t.span, kind: ExprKind::Is { expr: Box::new(subject.clone()), ty: t.clone() } }
                }
            };
            cond = Some(match cond {
                None => c,
                Some(prev) => Expr {
                    span: prev.span,
                    kind: ExprKind::Binary { op: BinaryOp::Or, left: Box::new(prev), right: Box::new(c) },
                },
            });
        }
        cond
    }

    /// Whether the arms of a match on an enum's value (never a missing one) name every item of the enum, with no `_`.
    fn names_every_item(&self, m: &Match) -> bool {
        let Some(Type { kind: TypeKind::Named { name, args }, .. }) = self.static_type(&m.subject) else { return false };
        let Some(info) = self.decl_info(&name).or_else(|| self.project.and_then(|p| p.decls.get(&name)).map(|x| &x.info)) else { return false };
        let named: HashSet<&str> = m
            .arms
            .iter()
            .flat_map(|a| &a.patterns)
            .filter_map(|p| match p {
                Pattern::Value(Expr { kind: ExprKind::Member { object, name: item, .. }, .. }) if matches!(&object.kind, ExprKind::Name(n) if *n == name) => Some(item.name.as_str()),
                _ => None,
            })
            .collect();
        args.is_empty() && matches!(info.kind, DeclKind::Enum) && info.members.iter().all(|i| named.contains(i.as_str()))
    }

    fn match_stmt(&mut self, m: &Match, tail: &Tail) -> String {
        if let Some(arms) = self.result_arms(m) {
            return self.result_match_stmt(m, arms, tail);
        }
        let mut out = String::new();
        let mut first = true;
        // a match that gives a value and names every item of an enum has no other case: its last arm is the `else`
        let last = (!matches!(tail, Tail::None) && self.names_every_item(m)).then(|| m.arms.len() - 1);
        for (i, arm) in m.arms.iter().enumerate() {
            let cond = self.arm_condition(&m.subject, &arm.patterns);
            // `is Dog ->`: in its arm the subject is a Dog, as in an if
            let is = self.narrowing(cond.as_ref());
            let body = self.narrowed(is, |s| match &arm.body {
                // `"x" -> match r` whose arms throw: lowered as the block form is
                ArmBody::Expr(e) if !single_value(e) => s.block(&Block { span: e.span, stmts: vec![value_stmt(e)] }, tail),
                ArmBody::Expr(e) => s.lazy_block(|s| {
                    let v = s.tail_expr(e, tail);
                    s.tail_value(tail, v, e.span)
                }),
                ArmBody::Block(b) => s.block(b, tail),
            });
            match cond.filter(|_| last != Some(i)) {
                Some(cond) => {
                    let c = self.expr(&cond).0;
                    let key = if first { "if" } else { "else_if" };
                    out.push_str(&self.tpl(key, Ctx::new().set("cond", c).set("body", body), arm.span));
                    first = false;
                }
                None => {
                    if first {
                        // only a wildcard: run the body directly
                        out.push_str(&body);
                    } else {
                        out.push_str(&self.tpl("else", Ctx::new().set("body", body), arm.span));
                    }
                    break;
                }
            }
        }
        out
    }

    // ---------- expressions ----------

    fn wrap(&self, (text, prec): (String, u8), min: u8) -> String {
        if prec < min { format!("({text})") } else { text }
    }

    fn expr(&mut self, e: &Expr) -> (String, u8) {
        // only a list or a map literal reads the level, and only the one it was set for
        let level = std::mem::take(&mut self.any_literal);
        self.any_here = if matches!(e.kind, ExprKind::List(_) | ExprKind::Object(_)) { level } else { 0 };
        // `u?.name.upper()` where `?.` is not native (Python): the whole chain waits for its receivers, as it does in
        // TypeScript and Dart (`(u.name.upper() if u is not None else None)`)
        // a `?.` whose receiver is more than a path (`find()?.name`, `a?.b()?.c`), where `?.` is not native: the
        // receiver is evaluated once and the rest of the chain is a function of its value
        if self.has("optional_chain")
            && self.has("optional_once")
            && let Some((receiver, rest)) = once_chain(e, &format!("_v{}", self.frames.len()), false)
        {
            let name = Ident { name: format!("_v{}", self.frames.len()), span: e.span };
            let param = Param { span: e.span, decorators: Vec::new(), name, optional: false, ty: None, default: None, named: false };
            let l = Lambda { span: e.span, params: vec![param], ret: None, body: LambdaBody::Expr(rest) };
            // a lambda cannot wait: a chain that does keeps the receiver in its condition
            if !analysis::lambda_awaits(&l) {
                let hint = self.static_type(&receiver).map(strip_nullable);
                let object = self.expr(&receiver).0;
                self.lambda_hints = hint.into_iter().collect();
                let read = self.lambda(&l);
                return (self.tpl("optional_once", Ctx::new().set("object", object).set("read", read), e.span), P_PRIMARY);
            }
        }
        // a `?.` the target has (`a?.name`): the rest of the chain is written as what reads the receiver's value `v`.
        // When that is the value and its own links (`v.name`, `v.toUpperCase()`), the chain is the target's
        // `a?.toUpperCase()`; a member of the library written another way (`_max(v)`, `v.length === 0`) is a function
        // of the value (a lambda cannot wait: a chain that does is written as it was)
        if !self.has("optional_chain")
            && self.has("optional_once")
            && let Some((receiver, rest)) = once_chain(e, &format!("_v{}", self.frames.len() + self.chains), true)
            && !analysis::awaits_expr(&rest)
        {
            let v = format!("_v{}", self.frames.len() + self.chains);
            let hint = self.static_type(&receiver).map(strip_nullable);
            let object = self.expr(&receiver);
            let object = self.wrap(object, P_POSTFIX);
            if let Some(f) = self.frames.last_mut() {
                f.vars.insert(v.clone(), v.clone());
                hint.map(|t| f.types.insert(v.clone(), t));
            }
            self.chains += 1;
            let body = self.expr(&rest).0;
            self.chains -= 1;
            if let Some(f) = self.frames.last_mut() {
                f.vars.remove(&v);
                f.types.remove(&v);
            }
            // the value itself is what is read (`level?.value` where an item is its value)
            if body == v {
                return (object, P_POSTFIX);
            }
            if is_chain_of(&body, &v) {
                let name = &body[v.len() + 1..];
                return (self.tpl("optional_member", Ctx::new().set("object", object).set("name", name), e.span), P_POSTFIX);
            }
            let read = self.tpl("lambda_expr", Ctx::new().set("params", v.as_str()).set("expr", body), e.span);
            return (self.tpl("optional_once", Ctx::new().set("object", object).set("read", read), e.span), P_PRIMARY);
        }
        // (the last link too: `a?.length` is `len(a)`)
        if self.has("optional_chain") && (has_inner_optional(e) || is_optional_member(e)) {
            let mut guards = Vec::new();
            let whole = strip_optionals(e, &mut guards);
            let value = self.expr(&whole).0;
            let conds: Vec<String> = guards
                .iter()
                .map(|g| {
                    let object = self.expr(g);
                    let object = self.wrap(object, P_POSTFIX);
                    self.tpl("optional_cond", Ctx::new().set("object", object), g.span)
                })
                .collect();
            let conds = conds.join(" and ");
            return (self.tpl("optional_chain", Ctx::new().set("value", value).set("conds", conds), e.span), P_PRIMARY);
        }
        let keep = std::mem::take(&mut self.keep_next);
        if !keep
            && matches!(e.kind, ExprKind::Call { .. } | ExprKind::Unary { op: UnaryOp::Await, .. })
            && let Some(info) = self.result_info(e, false)
        {
            return self.unwrap_result(e, info);
        }
        match &e.kind {
            ExprKind::Name(n) => (self.name_value(n, e.span), P_PRIMARY),
            ExprKind::SelfField(n) => (self.member_access(n, true, e.span), P_POSTFIX),
            ExprKind::This => (self.plain("this", e.span), P_PRIMARY),
            ExprKind::Super => (self.plain("super", e.span), P_PRIMARY),
            ExprKind::Null => (self.plain("null", e.span), P_PRIMARY),
            ExprKind::Bool(b) => (self.plain(if *b { "true" } else { "false" }, e.span), P_PRIMARY),
            ExprKind::Number(n) => {
                // an exact place writes its literal with `big_literal`: here, a whole literal is an int
                if n.kind == NumberKind::Int && n.text.replace('_', "").parse::<u128>().is_ok_and(|v| v > u128::from(MAX_EXACT_INT)) {
                    let msg = format!("'{}' is beyond 2^53 − 1: an int does not hold it exactly in every target; declare it bigint (n: bigint = {})", n.text, n.text);
                    self.error(codes::BIG_MIX, e.span, msg);
                }
                let mut text = if self.d.options.number_separators { n.text.clone() } else { n.text.replace('_', "") };
                if n.kind == NumberKind::Bin && !self.d.options.binary_literals {
                    let digits: String = n.text[2..].chars().filter(|c| *c != '_').collect();
                    text = match u128::from_str_radix(&digits, 2) {
                        Ok(v) => format!("0x{v:x}"),
                        Err(_) => text,
                    };
                }
                (text, P_PRIMARY)
            }
            ExprKind::Str(pieces) => (self.string(pieces), P_PRIMARY),
            ExprKind::List(items) => {
                // only the items of the list given to a slot argument, not lists inside them
                let slot = std::mem::take(&mut self.slot_list);
                // a list given for a parameter that is a list of functions: each lambda takes their parameters' types
                let item_hints = std::mem::take(&mut self.item_hints);
                let any_here = std::mem::take(&mut self.any_here);
                let rendered: Vec<String> = items
                    .iter()
                    .map(|i| {
                        self.any_literal = if any_here > 0 { 2 } else { 0 };
                        self.slot_item = slot && matches!(i.kind, ExprKind::ListIf { .. });
                        if matches!(i.kind, ExprKind::Lambda(_)) {
                            self.lambda_hints = item_hints.clone();
                            self.typed_hints = !item_hints.is_empty();
                        }
                        let text = self.expr(i).0;
                        self.lambda_hints.clear();
                        text
                    })
                    .collect();
                self.any_literal = 0;
                let items = self.join_items(&rendered, 2);
                let key = if any_here >= 2 && self.has("list_any") { "list_any" } else { "list" };
                let text = self.tpl(key, Ctx::new().set("items", items.clone()), e.span);
                (close_on_own_line(text, &items), P_PRIMARY)
            }
            ExprKind::Object(entries) => (self.object(entries, e.span), P_PRIMARY),
            // `~load(id)!`: `~` waits for the whole chain, and the `!` is of the value that came, never of the future
            ExprKind::Unary { op: UnaryOp::Await, expr } if awaited_non_null(expr).is_some() => {
                let call = awaited_non_null(expr).cloned().unwrap_or_else(|| (**expr).clone());
                let waited = Expr { span: Span::new(e.span.start, call.span.end), kind: ExprKind::Unary { op: UnaryOp::Await, expr: Box::new(call) } };
                let v = self.expr(&waited);
                let v = self.wrap(v, P_POSTFIX);
                (self.tpl("non_null", Ctx::new().set("expr", v), e.span), P_POSTFIX)
            }
            ExprKind::Unary { op, expr } => {
                if *op == UnaryOp::Await {
                    self.check_not_async(expr, e.span);
                }
                if *op == UnaryOp::Not {
                    self.check_boolean(expr);
                }
                // `~call()` kept as a Result keeps the call too
                self.keep_next = keep && *op == UnaryOp::Await;
                // `not xs.isEmpty`: the member's own `not` form (`xs.isNotEmpty`), when the dialect has one
                self.negate = (*op == UnaryOp::Not).then_some(expr.span);
                let operand = self.expr(expr);
                self.negate = None;
                // written whole, with the precedence of its own text
                if *op == UnaryOp::Not && self.negated_at.take_if(|s| *s == expr.span).is_some() {
                    return operand;
                }
                // `-(a ** b)`: TypeScript rejects `-a ** b`
                let pow = matches!(expr.kind, ExprKind::Binary { op: BinaryOp::Pow, .. });
                let operand = self.wrap(operand, if pow { P_POSTFIX } else { P_UNARY });
                let big = if matches!(op, UnaryOp::Neg | UnaryOp::BitNot) { self.big_kind(expr) } else { None };
                if let Some(big) = big
                    && *op == UnaryOp::BitNot
                {
                    self.error(codes::BIG_UNSUPPORTED, e.span, format!("the bitwise operators are not operations of a {}", big.name()));
                }
                // `-x` of an exact number: `[operators] <kind>_neg` where the plain `neg` is not it
                let neg = match big.map(|k| format!("{}_neg", k.name())) {
                    Some(own) if self.operator(&own).is_some() => own,
                    _ => "neg".to_string(),
                };
                if *op == UnaryOp::Await {
                    self.gap = Some(e.span);
                }
                let text = match op {
                    UnaryOp::Await => self.tpl("await", Ctx::new().set("expr", operand), e.span),
                    UnaryOp::Not => self.unary_op("not", operand, e.span),
                    UnaryOp::Neg => self.unary_op(&neg, operand, e.span),
                    UnaryOp::BitNot => self.unary_op("bit_not", operand, e.span),
                };
                (text, P_UNARY)
            }
            ExprKind::Binary { op, left, right } => self.binary(*op, left, right, e.span),
            ExprKind::Ternary { cond, then, otherwise } => {
                self.check_boolean(cond);
                let c = self.expr(cond);
                let c = self.wrap(c, P_TERNARY + 1);
                self.hoist_blocked += 1;
                let t = self.expr(then);
                // a conditional in the first branch keeps its parentheses: in Python's `t if c else o` it would join `o`
                let t = self.wrap(t, P_TERNARY + 1);
                let o = self.expr(otherwise);
                self.hoist_blocked -= 1;
                let o = self.wrap(o, P_TERNARY);
                (self.tpl("ternary", Ctx::new().set("cond", c).set("then", t).set("else", o), e.span), P_TERNARY)
            }
            ExprKind::Is { expr, ty } => {
                if let Some(big) = num_kind_of(ty).filter(|k| k.is_big()) {
                    let msg = format!("'is {}' cannot be told apart from another number in every target (an exact whole number is a plain int in some): keep exact numbers in values of their own type", big.name());
                    self.error(codes::BIG_UNSUPPORTED, ty.span, msg);
                }
                let x = self.expr(expr);
                let x = self.wrap(x, P_POSTFIX);
                let t = self.ty(ty);
                let info = self.type_info(Some(ty));
                let text = self.tpl("is", Ctx::new().set("expr", x).set("type", t).value("t", info), e.span);
                let prec = if is_atomic(&text) { P_POSTFIX } else { 6 };
                (text, prec)
            }
            ExprKind::Member { object, name, optional } => {
                self.check_awaited(object);
                self.check_result_member(object, name);
                if !*optional && let Some(text) = self.result_member(object, name, e.span) {
                    self.callee_member = false;
                    return (text, P_POSTFIX);
                }
                let callee = std::mem::take(&mut self.callee_member);
                if !*optional && !callee && let Some(text) = self.library_access(object, name, None, &[], e.span) {
                    let prec = written_prec(&text);
                    return (text, prec);
                }
                if let Some(text) = self.enum_member(object, name, e.span) {
                    return (text, P_POSTFIX);
                }
                self.check_project_member(object, name);
                self.check_module_member(object, name, callee);
                let o = self.expr(object);
                let mut o = self.wrap(o, P_POSTFIX);
                // `(5).toString(2)`: in JavaScript `5.` would start a decimal
                if self.d.options.int_member_parens
                    && matches!(&object.kind, ExprKind::Number(n) if n.kind == NumberKind::Int)
                {
                    o = format!("({o})");
                }
                // `dice.roll` given as a value: a target whose methods forget their object binds it
                if !*optional
                    && !callee
                    && self.has("method_ref")
                    && let Some(t) = self.static_type(object)
                    && let Some(info) = class_name(&t).and_then(|c| self.decl_info(&c))
                    && info.methods.contains_key(&name.name)
                    && !info.field_types.contains_key(&name.name)
                {
                    return (self.tpl("method_ref", Ctx::new().set("object", o).set("name", &name.name), e.span), P_POSTFIX);
                }
                let key = if *optional { "optional_member" } else { "member" };
                (self.tpl(key, Ctx::new().set("object", o).set("name", &name.name), e.span), P_POSTFIX)
            }
            ExprKind::Index { object, index } => {
                self.check_awaited(object);
                self.check_result_index(object);
                // `m[k]` on a map is `V?` (null when absent): a dialect whose index throws writes a lookup instead
                let (is_map, is_object) = self.map_kind(object);
                let is_map = (is_map || is_object) && !std::mem::take(&mut self.assign_target);
                let o = self.expr(object);
                let o = self.wrap(o, P_POSTFIX);
                let i = self.expr(index).0;
                (self.tpl("index", Ctx::new().set("object", o).set("index", i).flag("map", is_map), e.span), P_POSTFIX)
            }
            ExprKind::Call { callee, args, type_args } => {
                let text = self.call(callee, args, type_args, e.span);
                let prec = written_prec(&text);
                (text, prec)
            }
            ExprKind::ListIf { cond, value } => {
                self.check_boolean(cond);
                let slot = std::mem::take(&mut self.slot_item) && self.has("list_if_slot");
                let c = self.expr(cond).0;
                self.hoist_blocked += 1;
                let v = self.expr(value).0;
                self.hoist_blocked -= 1;
                let key = if slot { "list_if_slot" } else { "list_if" };
                (self.tpl(key, Ctx::new().set("cond", c).set("value", v), e.span), P_PRIMARY)
            }
            ExprKind::Cascade { target, sections } => {
                let t = self.expr(target);
                let t = self.wrap(t, P_POSTFIX);
                let placeholder = self.tpl("cascade_self", Ctx::new(), e.span);
                let secs = self.cascade_sections(sections, placeholder);
                let list = Value::List(secs.into_iter().map(Value::Str).collect());
                let text = self.tpl("cascade", Ctx::new().set("target", t).value("sections", list), e.span);
                (text.trim_end().to_string(), P_POSTFIX)
            }
            ExprKind::CascadeSelf => (self.cascade_self.last().cloned().unwrap_or_default(), P_PRIMARY),
            ExprKind::NonNull(x) => {
                if let ExprKind::Name(n) = &x.kind
                    && self.proven_locals.contains(n)
                    && self.lookup_local(n).is_some()
                {
                    self.diags.push(
                        Diagnostic::warning(codes::NEEDLESS_NON_NULL, e.span, format!("'{n}' is not null here (the `if` above checked it): its `!` asserts nothing; write `{n}`"))
                            .with_fix(e.span, n.clone()),
                    );
                }
                // `m[k]!` of a map whose values are never null: the target's own read that fails when absent
                if let ExprKind::Index { object, index } = &x.kind
                    && self.has("map_sure")
                    && self.plain_values_map(object)
                {
                    let o = self.expr(object);
                    let o = self.wrap(o, P_POSTFIX);
                    let i = self.expr(index).0;
                    return (self.tpl("map_sure", Ctx::new().set("object", o).set("index", i), e.span), P_POSTFIX);
                }
                // a field a null check narrowed is already read with its `!` (`narrowed_fields`)
                if let ExprKind::Name(n) = &x.kind
                    && self.reads_narrowed_field(n)
                {
                    return self.expr(x);
                }
                let v = self.expr(x);
                let v = self.wrap(v, P_POSTFIX);
                (self.tpl("non_null", Ctx::new().set("expr", v), e.span), P_POSTFIX)
            }
            ExprKind::Cast { expr, ty } => {
                let x = self.expr(expr);
                let x = self.wrap(x, P_POSTFIX);
                // `x as HTMLButtonElement`: a cast is where a target's own type is named, known to the definitions or not
                self.in_cast = true;
                let t = self.ty(ty);
                self.in_cast = false;
                (self.tpl("cast", Ctx::new().set("expr", x).set("type", t), e.span), 6)
            }
            ExprKind::Spread(x) => {
                // `...(c ? a : b)`: an operand below a postfix keeps its parentheses (Python's `*` binds tighter
                // than its conditional)
                let v = self.expr(x);
                let v = self.wrap(v, P_POSTFIX);
                (self.tpl("spread_arg", Ctx::new().set("expr", v), e.span), P_PRIMARY)
            }
            ExprKind::Lambda(l) => (self.lambda(l), P_LAMBDA),
            ExprKind::If(i) => self.if_value(i),
            ExprKind::Match(m) => self.match_value(m),
        }
    }

    fn unary_op(&mut self, key: &str, operand: String, span: Span) -> String {
        if let Some(h) = self.d.syntax_helpers.get(key) {
            self.helpers.entry(format!("operators.{key}")).or_insert_with(|| h.render(&Value::Map(BTreeMap::new())));
        }
        match self.operator(key) {
            Some(t) if t.is_constant() => {
                let prefix = t.render(&Value::Map(BTreeMap::new()));
                // `-(-x)`: two signs written together are a decrement
                if prefix == "-" && operand.starts_with('-') {
                    return format!("-({operand})");
                }
                format!("{prefix}{operand}")
            }
            Some(t) => t.render(&Ctx::new().set("expr", operand).into_value()),
            None => {
                if self.missing_reported.insert(format!("operators.{key}")) {
                    self.error(
                        codes::MISSING_TEMPLATE,
                        span,
                        format!("dialect '{}' has no [operators] entry '{key}'", self.d.name),
                    );
                }
                operand
            }
        }
    }

    /// A map (a literal's type, `<K, V>`) whose values are known and never null: a missing key is its only null.
    fn plain_values_map(&self, object: &Expr) -> bool {
        let Some(t) = self.static_type(object) else { return false };
        match map_types(&t) {
            Some((_, v)) => !matches!(&v.kind, TypeKind::Nullable(_))
                && !matches!(&v.kind, TypeKind::Named { name, .. } if matches!(name.as_str(), "any" | "dynamic" | "Object")),
            None => false,
        }
    }

    fn binary(&mut self, op: BinaryOp, left: &Expr, right: &Expr, span: Span) -> (String, u8) {
        if matches!(op, BinaryOp::And | BinaryOp::Or) {
            self.check_boolean(left);
            self.check_boolean(right);
        }
        if let Some(out) = self.big_binary(op, left, right, span) {
            return out;
        }
        let ordered = matches!(op, BinaryOp::Lt | BinaryOp::Gt | BinaryOp::LtEq | BinaryOp::GtEq);
        // `m[k] ?? 0` with a plain default: the target's lookup with a default (Python's `m.get(k, 0)`)
        if op == BinaryOp::Coalesce
            && let ExprKind::Index { object, index } = &left.kind
            && matches!(right.kind, ExprKind::Number(_) | ExprKind::Bool(_) | ExprKind::Name(_))
            && self.has("map_get_or")
            && self.plain_values_map(object)
        {
            let o = self.expr(object);
            let o = self.wrap(o, P_POSTFIX);
            let i = self.expr(index).0;
            let d = self.expr(right).0;
            let ctx = Ctx::new().set("object", o).set("index", i).set("default", d);
            return (self.tpl("map_get_or", ctx, span), P_POSTFIX);
        }
        let prec = op.precedence();
        // the right side of and, or, ?? may not run
        let lazy = u32::from(matches!(op, BinaryOp::And | BinaryOp::Or | BinaryOp::Coalesce));
        // `f(x) ?? d`, `m[k] ?? d`: a target whose `coalesce` writes the left side twice evaluates it once instead
        let key = if op == BinaryOp::Coalesce && !is_plain_path(left) && self.operator("coalesce_once").is_some() {
            "coalesce_once"
        } else if matches!(op, BinaryOp::Eq | BinaryOp::NotEq)
            && (self.is_collection(left) || self.is_collection(right))
            // `m[k] == null` asks whether the value is missing, never what it holds
            && !matches!(left.kind, ExprKind::Null)
            && !matches!(right.kind, ExprKind::Null)
            && self.operator(if op == BinaryOp::Eq { "eq_deep" } else { "not_eq_deep" }).is_some()
        {
            // `==` of two lists, maps or sets compares what they hold, where the target compares the objects
            let deep = if op == BinaryOp::Eq { "eq_deep" } else { "not_eq_deep" };
            // collections of exact decimals compare their values (`bigdouble_eq_deep`), where the target's are objects
            let exact = [left, right].iter().any(|x| self.holds(x, &["bigdouble"]));
            match deep {
                "eq_deep" if exact && self.operator("bigdouble_eq_deep").is_some() => "bigdouble_eq_deep",
                "not_eq_deep" if exact && self.operator("bigdouble_not_eq_deep").is_some() => "bigdouble_not_eq_deep",
                _ => deep,
            }
        } else if matches!(op, BinaryOp::Eq | BinaryOp::NotEq)
            && [left, right].iter().all(|x| matches!(self.static_type(x).map(|t| receiver_base(&t)), Some(Recv::Base("datetime"))))
            && self.operator(if op == BinaryOp::Eq { "datetime_eq" } else { "datetime_not_eq" }).is_some()
        {
            // two dates are equal when they are the same instant, where the target compares the objects (TypeScript)
            // or also their kind, local or UTC (Dart)
            if op == BinaryOp::Eq { "datetime_eq" } else { "datetime_not_eq" }
        } else {
            op.key()
        };
        if let Some(h) = self.d.syntax_helpers.get(key) {
            self.helpers.entry(format!("operators.{key}")).or_insert_with(|| h.render(&Value::Map(BTreeMap::new())));
        }
        let Some(t) = self.operator(key) else {
            if self.missing_reported.insert(format!("operators.{}", op.key())) {
                self.error(
                    codes::MISSING_TEMPLATE,
                    span,
                    format!("dialect '{}' has no [operators] entry '{}'", self.d.name, op.key()),
                );
            }
            return (String::new(), prec);
        };
        // the operands of a comparison that are bitwise operations get parentheses: TypeScript (like C)
        // binds `==` tighter than `&`, `^` and `|`
        let operand_prec = if prec == 6 { 11 } else { prec };
        if t.is_constant() {
            let sym = t.render(&Value::Map(BTreeMap::new()));
            let l = self.expr(left);
            let l = self.wrap(l, operand_prec.max(if op == BinaryOp::Pow { prec + 1 } else { prec }));
            self.hoist_blocked += lazy;
            let r = self.expr(right);
            self.hoist_blocked -= lazy;
            let r = self.wrap(r, operand_prec.max(prec + 1));
            return (format!("{l} {sym} {r}"), prec);
        }
        let l = self.expr(left);
        let l_arg = l.0.clone();
        // `left_infix` / `right_infix`: with parentheses only where the operator's precedence needs them
        let l_infix = self.wrap(l.clone(), operand_prec.max(prec + 1));
        let l = self.wrap(l, P_POSTFIX);
        self.hoist_blocked += lazy;
        let r = self.expr(right);
        self.hoist_blocked -= lazy;
        let r_arg = r.0.clone();
        let r_infix = self.wrap(r.clone(), operand_prec.max(prec + 1));
        let r = self.wrap(r, P_POSTFIX);
        // `int` / `double`: both operands are known integers / one is a decimal (Dart's `pow` returns num)
        let (lk, rk) = (self.num_kind(left), self.num_kind(right));
        // `k in m`: `map` = a Map object, `object` = a map literal or a `<K, V>` value (else a list)
        let (is_map, is_object) = if op == BinaryOp::In { self.map_kind(right) } else { (false, false) };
        // `x in s` on a Set of the library (TypeScript: `has`, not `includes`)
        let is_set = op == BinaryOp::In
            && matches!(self.static_type(right).map(|t| receiver_base(&t)), Some(Recv::Base("set")));
        let ctx = Ctx::new()
            .set("left", l)
            .set("right", r)
            // without parentheses, for a template that passes them as arguments: `pow(a + 1, 2)`
            .set("left_arg", l_arg)
            .set("right_arg", r_arg)
            .set("left_infix", l_infix)
            .set("right_infix", r_infix)
            .flag("map", is_map)
            .flag("set", is_set)
            .flag("object", is_object)
            .flag("int", lk == Some(NumKind::Int) && rk == Some(NumKind::Int))
            .flag("double", lk == Some(NumKind::Double) || rk == Some(NumKind::Double))
            // `a < b` of two texts, for a target whose texts have no `<` (Dart's `compareTo`)
            .flag("string", ordered && [left, right].iter().any(|x| {
                matches!(self.static_type(x).map(|t| receiver_base(&t)), Some(Recv::Base("string")))
            }))
            // a comparison with `null` (Python: `x is None`)
            .flag("null", matches!(left.kind, ExprKind::Null) || matches!(right.kind, ExprKind::Null));
        let text = t.render(&ctx.into_value());
        let p = if is_atomic(&text) {
            P_POSTFIX
        } else if self.conditional_form(t) {
            P_TERNARY
        } else {
            prec
        };
        (text, p)
    }

    /// An operation on an exact number (ADR-lang-0015): the other side is the same kind, or a literal written as one
    /// (`big + 1` → `big + 1n`); `[operators] <kind>_<op>` writes it where the plain operator is not it
    /// (`bigdouble_add`). `None`: not an exact operation (or refused, with its diagnostic): the plain path writes it.
    fn big_binary(&mut self, op: BinaryOp, left: &Expr, right: &Expr, span: Span) -> Option<(String, u8)> {
        if matches!(op, BinaryOp::And | BinaryOp::Or | BinaryOp::Range)
            || matches!(left.kind, ExprKind::Null)
            || matches!(right.kind, ExprKind::Null)
        {
            return None;
        }
        if op == BinaryOp::In {
            return self.big_in(left, right);
        }
        let (lb, rb) = (self.big_kind(left), self.big_kind(right));
        let big = lb.or(rb)?;
        let name = big.name();
        if matches!(op, BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::BitXor | BinaryOp::Shl | BinaryOp::Shr | BinaryOp::UShr) {
            self.error(codes::BIG_UNSUPPORTED, span, format!("the bitwise operators are not operations of a {name}"));
            return None;
        }
        if op == BinaryOp::Div && big == NumKind::BigInt {
            self.error(
                codes::BIG_UNSUPPORTED,
                span,
                "`/` of two bigint has no exact result: write `~/` for the whole quotient, or convert both with toBigDouble()",
            );
            return None;
        }
        if op == BinaryOp::Pow {
            if lb != Some(big) || self.num_kind(right) != Some(NumKind::Int) {
                let msg = format!("the base of `**` is the {name} and the exponent an int: `x ** 3`, `x ** n.toInt()!`");
                self.error(codes::BIG_MIX, span, msg);
                return None;
            }
        } else {
            // `??` on a nullable exact value: only the fallback must fit
            let sides: &[&Expr] = if op == BinaryOp::Coalesce { &[right] } else { &[left, right] };
            for side in sides {
                if self.big_kind(side) == Some(big) || self.literal_fits(side, big) {
                    continue;
                }
                let src = self.src_text_any(side.span);
                let msg = if number_literal(side).is_some() {
                    format!("'{src}' is a decimal literal, and the other side is a bigint: write a whole number, or use bigdouble")
                } else {
                    let what = self.big_kind(side).or_else(|| self.num_kind(side)).map(|k| k.name()).unwrap_or("another type");
                    let to = if big == NumKind::BigInt { "toBigInt" } else { "toBigDouble" };
                    format!("'{src}' is {what}, and the other side is a {name}: an exact number is never mixed with another type; convert it ({src}.{to}())")
                };
                self.error(codes::BIG_MIX, side.span, msg);
                return None;
            }
        }
        let prec = op.precedence();
        let lazy = u32::from(op == BinaryOp::Coalesce);
        let l = self.big_operand(left, big);
        self.hoist_blocked += lazy;
        let r = if op == BinaryOp::Pow { self.expr(right) } else { self.big_operand(right, big) };
        self.hoist_blocked -= lazy;
        let own = format!("{name}_{}", op.key());
        let key = if self.operator(&own).is_some() {
            own
        } else if op == BinaryOp::Coalesce && !is_plain_path(left) && self.operator("coalesce_once").is_some() {
            "coalesce_once".to_string()
        } else {
            op.key().to_string()
        };
        if let Some(h) = self.d.syntax_helpers.get(&key) {
            self.helpers.entry(format!("operators.{key}")).or_insert_with(|| h.render(&Value::Map(BTreeMap::new())));
        }
        let Some(t) = self.operator(&key) else {
            self.error(codes::MISSING_TEMPLATE, span, format!("dialect '{}' has no [operators] entry '{key}'", self.d.name));
            return Some((String::new(), prec));
        };
        let operand_prec = if prec == 6 { 11 } else { prec };
        if t.is_constant() {
            let sym = t.render(&Value::Map(BTreeMap::new()));
            let l = self.wrap(l, operand_prec.max(prec));
            let r = self.wrap(r, operand_prec.max(prec + 1));
            return Some((format!("{l} {sym} {r}"), prec));
        }
        let ctx = Ctx::new()
            .set("left_arg", l.0.clone())
            .set("right_arg", r.0.clone())
            .set("left_infix", self.wrap(l.clone(), operand_prec.max(prec + 1)))
            .set("right_infix", self.wrap(r.clone(), operand_prec.max(prec + 1)))
            .set("left", self.wrap(l, P_POSTFIX))
            .set("right", self.wrap(r, P_POSTFIX));
        let text = t.render(&ctx.into_value());
        let p = if is_atomic(&text) {
            P_POSTFIX
        } else if self.conditional_form(t) {
            P_TERNARY
        } else {
            prec
        };
        Some((text, p))
    }

    /// `x in xs` where `xs` is a list or a set of exact numbers: `x` is of that type (a literal takes it, N0119
    /// otherwise), and `[operators] <kind>_in` compares values where the target's `in` compares objects.
    fn big_in(&mut self, left: &Expr, right: &Expr) -> Option<(String, u8)> {
        let t = strip_nullable(self.static_type(right)?);
        let elem = match &t.kind {
            TypeKind::List(e) => (**e).clone(),
            TypeKind::Named { name, args } if name == "Set" && args.len() == 1 => args[0].clone(),
            _ => return None,
        };
        // `x in [0.3]`: the literal list takes the exact type of `x`
        let literal_list = match (&right.kind, self.big_kind(left)) {
            (ExprKind::List(items), Some(big)) if items.iter().all(|i| number_literal(i).is_some() || self.big_kind(i) == Some(big)) => Some(big),
            _ => None,
        };
        let big = literal_list.or_else(|| num_kind_of(&elem).filter(|k| k.is_big()))?;
        if self.big_kind(left) != Some(big) && !self.literal_fits(left, big) {
            let src = self.src_text_any(left.span);
            let msg = if number_literal(left).is_some() {
                format!("'{src}' is a decimal literal, and the list holds bigint: write a whole number")
            } else {
                format!("the list holds {}, and '{src}' is another type: convert it", big.name())
            };
            self.error(codes::BIG_MIX, left.span, msg);
            return None;
        }
        let l = self.big_operand(left, big);
        let r = match &right.kind {
            ExprKind::List(items) if literal_list.is_some() => {
                let rendered: Vec<String> = items.iter().map(|i| self.big_operand(i, big).0).collect();
                let items = self.join_items(&rendered, 2);
                (self.tpl("list", Ctx::new().set("items", items), right.span), P_PRIMARY)
            }
            _ => self.expr(right),
        };
        let own = format!("{}_in", big.name());
        if self.operator(&own).is_none() {
            // the target's own `in`, with the literal written as the exact value
            let is_set = matches!(&t.kind, TypeKind::Named { name, .. } if name == "Set");
            let (lw, rw) = (self.wrap(l, P_POSTFIX), self.wrap(r, P_POSTFIX));
            let tpl = self.operator("in")?;
            let text = if tpl.is_constant() {
                format!("{lw} {} {rw}", tpl.render(&Value::Map(BTreeMap::new())))
            } else {
                let ctx = Ctx::new().set("left", lw).set("right", rw).flag("map", false).flag("object", false).flag("set", is_set);
                tpl.render(&ctx.into_value())
            };
            return Some((text, 6));
        }
        if let Some(h) = self.d.syntax_helpers.get(&own) {
            self.helpers.entry(format!("operators.{own}")).or_insert_with(|| h.render(&Value::Map(BTreeMap::new())));
        }
        let t = self.operator(&own)?;
        let ctx = Ctx::new()
            .set("left_arg", l.0.clone())
            .set("right_arg", r.0.clone())
            .set("left", self.wrap(l, P_POSTFIX))
            .set("right", self.wrap(r, P_POSTFIX));
        let text = t.render(&ctx.into_value());
        let prec = if is_atomic(&text) { P_POSTFIX } else { 6 };
        Some((text, prec))
    }

    /// An operand of an exact operation: a literal is written as the exact kind, anything else as it is.
    fn big_operand(&mut self, e: &Expr, big: NumKind) -> (String, u8) {
        match number_literal(e) {
            Some(n) if self.big_kind(e).is_none() => self.big_literal(e, n, big),
            _ => self.expr(e),
        }
    }

    /// A literal where an exact number goes (`x: bigint = 5`, `big + 1`), from its exact text: never through a
    /// binary number (N0119 for a decimal literal where a `bigint` goes).
    fn big_literal(&mut self, e: &Expr, n: &nuclear_syntax::token::Number, big: NumKind) -> (String, u8) {
        let neg = !matches!(e.kind, ExprKind::Number(_));
        let digits = n.text.replace('_', "");
        let text = match n.kind {
            NumberKind::Float if big == NumKind::BigInt => {
                let msg = format!("'{}' is a decimal literal, and a bigint goes here: write a whole number, or use bigdouble", n.text);
                self.error(codes::BIG_MIX, e.span, msg);
                digits
            }
            NumberKind::Hex | NumberKind::Bin => {
                let radix = if n.kind == NumberKind::Hex { 16 } else { 2 };
                match u128::from_str_radix(&digits[2..], radix) {
                    Ok(v) => v.to_string(),
                    Err(_) => {
                        self.error(codes::BIG_MIX, e.span, format!("'{}' is too large for a literal in base {radix}: write it in decimal", n.text));
                        digits
                    }
                }
            }
            _ => digits,
        };
        let small = text.len() < 16 || text.parse::<u64>().is_ok_and(|v| v <= MAX_EXACT_INT);
        let value = if neg { format!("-{text}") } else { text };
        let key = format!("{}_literal", big.name());
        let out = self.tpl(&key, Ctx::new().set("value", value).flag("small", small), e.span);
        let prec = if out.starts_with('-') { P_UNARY } else { P_POSTFIX };
        (out, prec)
    }

    /// A value as `print` and `"${x}"` write it where the target's text of it is not Nuclear's: a decimal keeps its
    /// `.0` (`show_double`: TypeScript prints `2.0` as `2`) and a missing value is `null` (`show_nullable`: a missed
    /// `?.` or an absent optional is TypeScript's `undefined`).
    fn shown(&mut self, e: &Expr, text: (String, u8)) -> String {
        // an exact number: its digits (`bigint`), its shortest exact text with a decimal (`bigdouble`)
        if let Some(big) = self.big_kind(e) {
            let nullable = self.static_type(e).is_some_and(|t| matches!(t.kind, TypeKind::Nullable(_)));
            let key = format!("show_{}{}", big.name(), if nullable { "_nullable" } else { "" });
            if self.has(&key) {
                return self.tpl(&key, Ctx::new().set("expr", text.0), e.span);
            }
            if !nullable {
                return text.0;
            }
        }
        // known decimals only: a decimal literal, a division, a value declared `double` (`Math.min(3, 9)` keeps an int)
        let double = matches!(&e.kind, ExprKind::Number(n) if n.kind == NumberKind::Float)
            || matches!(e.kind, ExprKind::Binary { op: BinaryOp::Div, .. })
            || (!is_library_call(e)
                && self.static_type(e).is_some_and(|t| matches!(&t.kind, TypeKind::Named { name, .. } if name == "double")));
        if double && self.has("show_double") {
            return self.tpl("show_double", Ctx::new().set("expr", text.0), e.span);
        }
        // a decimal that may be missing: its `.0`, or `null`
        let maybe_double = !is_library_call(e)
            && self.static_type(e).is_some_and(|t| match &t.kind {
                TypeKind::Nullable(inner) => matches!(&inner.kind, TypeKind::Named { name, .. } if name == "double"),
                _ => false,
            });
        if maybe_double && self.has("show_double_nullable") {
            return self.tpl("show_double_nullable", Ctx::new().set("expr", text.0), e.span);
        }
        // an enum: its value (`show_enum_value`), or its name when its items have none (`show_enum_name`); not the
        // target's own text of it (`Color.green` in Dart and Python, `1` in TypeScript)
        if let Some(t) = self.static_type(e)
            && let nullable = matches!(t.kind, TypeKind::Nullable(_))
            && let inner = strip_nullable(t)
            && let TypeKind::Named { name, args } = &inner.kind
            && args.is_empty()
            && let Some(valued) = self.enum_valued(name)
        {
            let base = if valued { "show_enum_value" } else { "show_enum_name" };
            let optional = format!("{base}_nullable");
            let key = if nullable && self.has(&optional) { optional.as_str() } else { base };
            if self.has(key) {
                let ty = self.ty(&inner);
                let v = self.wrap(text, P_POSTFIX);
                return self.tpl(key, Ctx::new().set("expr", v).set("type", ty), e.span);
            }
        }
        let nullable = is_optional_member(e)
            || has_inner_optional(e)
            || self.static_type(e).is_some_and(|t| matches!(t.kind, TypeKind::Nullable(_)));
        if nullable && self.has("show_nullable") {
            let v = self.wrap(text, P_TERNARY);
            return self.tpl("show_nullable", Ctx::new().set("expr", v), e.span);
        }
        // a boolean is `true` / `false` (`show_bool`: Python writes `True`)
        let boolean = matches!(e.kind, ExprKind::Bool(_))
            || self.static_type(e).is_some_and(|t| matches!(&t.kind, TypeKind::Named { name, .. } if name == "boolean"));
        if boolean && self.has("show_bool") {
            return self.tpl("show_bool", Ctx::new().set("expr", text.0), e.span);
        }
        // a value declared `any` may be a boolean or missing: written as Nuclear writes them (Python's `None`); so may
        // a member or an element of an `any` (`data.active`)
        let any = self.of_any(e);
        if any && self.has("show_any") {
            return self.tpl("show_any", Ctx::new().set("expr", text.0), e.span);
        }
        text.0
    }

    /// The enum an item's value is of (`level` typed `Level`), whether its items have values, and whether it may be
    /// missing.
    fn enum_of(&self, e: &Expr) -> Option<(String, bool, bool)> {
        let t = self.static_type(e)?;
        let nullable = matches!(t.kind, TypeKind::Nullable(_));
        let TypeKind::Named { name, args } = &strip_nullable(t).kind else { return None };
        if !args.is_empty() {
            return None;
        }
        Some((name.clone(), self.enum_valued(name)?, nullable))
    }

    /// The one member of an enum's item: `value` of a key-value enum, `name` of the others (N0116 for any other).
    fn enum_member_name(valued: bool) -> &'static str {
        if valued { "value" } else { "name" }
    }

    /// `level.value` / `role.name`: written by the dialect (`show_enum_value` / `show_enum_name`); absent, the item
    /// itself is its value. Another member is N0116. (`?.` arrives here as a plain member: `expr` rewrites the chain.)
    fn enum_member(&mut self, object: &Expr, name: &Ident, span: Span) -> Option<String> {
        if let ExprKind::Name(n) = &object.kind
            && self.lookup_local(n).is_none()
            && !self.is_member(n)
            && self.enum_valued(n).is_some()
        {
            return None; // `Level.high`: an item, not a member of one
        }
        let (en, valued, _) = self.enum_of(object)?;
        let member = Self::enum_member_name(valued);
        if name.name != member {
            let what = if valued { "a key-value enum" } else { "an enum" };
            let item = en[..1].to_lowercase() + &en[1..];
            let msg = format!("'{en}' is {what}: an item has only '{member}' (`{item}.{member}`)");
            self.diags.push(Diagnostic::error(codes::UNKNOWN_MEMBER, name.span, msg).with_fix(name.span, member.to_string()));
            return None;
        }
        let o = self.expr(object);
        let o = self.wrap(o, P_POSTFIX);
        let key = if valued { "show_enum_value" } else { "show_enum_name" };
        if !self.has(key) {
            return Some(o);
        }
        let ty = self.ty(&named_type(&en, Vec::new(), span));
        Some(self.tpl(key, Ctx::new().set("expr", o).set("type", ty), span))
    }

    /// Whether a type name is an enum of the file or the project, and whether its items have values.
    fn enum_valued(&self, name: &str) -> Option<bool> {
        let info = self.decl_info(name).or_else(|| self.project.and_then(|p| p.decls.get(name)).map(|x| &x.info))?;
        matches!(info.kind, DeclKind::Enum).then_some(info.valued)
    }

    /// Whether a value is declared `any`, or is a member or an element of one (`data["flags"][0]`).
    fn of_any(&self, e: &Expr) -> bool {
        match self.static_type(e) {
            Some(t) => is_any(&strip_nullable(t)),
            None => match &e.kind {
                ExprKind::Member { object, .. } | ExprKind::Index { object, .. } => self.of_any(object),
                _ => false,
            },
        }
    }

    /// Whether a value is known to be an item of an enum (also one that may be missing).
    fn is_enum_value(&self, e: &Expr) -> bool {
        self.static_type(e).is_some_and(|t| {
            matches!(&strip_nullable(t).kind, TypeKind::Named { name, args } if args.is_empty() && self.enum_valued(name).is_some())
        })
    }

    /// Whether a value is known to be a list, a map or a set.
    fn is_collection(&self, e: &Expr) -> bool {
        matches!(e.kind, ExprKind::List(_) | ExprKind::Object(_))
            || self.static_type(e).is_some_and(|t| match strip_nullable(t).kind {
                TypeKind::List(_) | TypeKind::Map(..) => true,
                TypeKind::Named { name, .. } => matches!(name.as_str(), "Set" | "Map" | "List"),
                _ => false,
            })
    }

    /// An operator written in the shape of the dialect's conditional expression (Python's `??`: `a if a is not None
    /// else b`) binds like it: it needs parentheses wherever a conditional does.
    fn conditional_form(&self, t: &Template) -> bool {
        let Some(ternary) = self.d.syntax("ternary") else { return false };
        let shape = ternary.literals();
        let mine = t.literals().join(" ");
        shape.len() >= 2 && shape.iter().all(|w| mine.contains(w.as_str()))
    }

    /// A member's name as the source writes it (`trimStart`), when naming rewrote it for the target
    /// (`trim_start`): the standard library is looked up by the Nuclear name.
    fn src_name(&self, id: &Ident) -> String {
        self.src_text(id.span).unwrap_or_else(|| id.name.clone())
    }

    /// The identifier a span covers in the source, if it is one.
    fn src_text(&self, span: Span) -> Option<String> {
        let (a, b) = (span.start, span.end);
        match self.source.get(a..b) {
            Some(t) if b > a && t.chars().all(|c| c.is_alphanumeric() || c == '_') => Some(t.to_string()),
            _ => None,
        }
    }

    /// A member of Nuclear's standard library (nuclearlang/docs/07-reference/library.md) on a value of a base type, or on one of its
    /// objects (`Math.sqrt(x)`), rendered with the dialect's `[library.<base>]` template. `None`: not a library
    /// member (an ordinary member access is written), after N0114 for a target's name on a base type and N0115
    /// for a receiver without a known type whose member differs between bases.
    fn library_access(&mut self, object: &Expr, name: &Ident, args: Option<&[Arg]>, type_args: &[Type], span: Span) -> Option<String> {
        let negating = self.negate.take() == Some(span) && args.is_none();
        let member_name = self.src_name(name);
        if let ExprKind::Name(obj) = &object.kind
            && self.lookup_local(obj).is_none()
            && !self.is_member(obj)
            && !self.decl_names.contains_key(obj)
        {
            if library::OBJECTS.contains(&obj.as_str()) {
                return self.library_static(obj, &member_name, args, type_args, name.span);
            }
            if let Some((_, _, fix)) = library::WRONG_STATIC.iter().find(|(o, n, _)| o == obj && *n == member_name) {
                self.error(codes::LIBRARY_NAME, name.span, format!("'{obj}.{}' is not Nuclear: use {fix}", member_name));
                return None;
            }
        }
        // a class or module (`GetOne.exec`, `Theme.of`, `np` of `use numpy as np`), a function or object of a library
        // (`lodash.max(...)`: its default export) or a cascade target: not a value of a base type
        match &object.kind {
            // (`PROFILES` of another file is a value: its members are the library's)
            ExprKind::Name(obj)
                if self.lookup_local(obj).is_none()
                    && is_pascal(obj)
                    && !self.decl_info(obj).is_some_and(|i| i.kind == DeclKind::Value) =>
            {
                return None;
            }
            ExprKind::Name(obj)
                if self.lookup_local(obj).is_none()
                    && !self.is_member(obj)
                    && !self.decl_names.contains_key(obj)
                    && (self.modules.contains(obj) || self.library_object(obj)) =>
            {
                return None;
            }
            ExprKind::CascadeSelf | ExprKind::Super => return None,
            _ => {}
        }
        let is_call = args.is_some();
        let recv_type = self.static_type(object);
        let base = match recv_type.as_ref().map(receiver_base) {
            Some(Recv::Other) => return None,
            Some(Recv::Base(b)) => b,
            Some(Recv::Unknown) | None => {
                // a property of a value without a type is the value's own (`m.text` of a chat message): only a
                // method call whose name belongs to one base, or is written the same for all of them, is the library's.
                // A container's property this dialect writes otherwise (`isEmpty`: `len(x) == 0`) would fail or lie as
                // the value's own: its type is asked for
                if !is_call {
                    // only a container's (`isEmpty`, `length`): `e.message`, `m.text` are a value's own fields too
                    let bases: Vec<&str> = library::bases_with(&member_name)
                        .into_iter()
                        .filter(|b| library::member(b, &member_name).is_some_and(|m| m.property))
                        .collect();
                    let containers = ["string", "list", "map", "set", "bytes"];
                    let bases = if bases.iter().all(|b| containers.contains(b)) { bases } else { Vec::new() };
                    let plain = format!("_recv.{member_name}");
                    let written_otherwise = bases.iter().any(|b| {
                        self.lib_entry(b, &member_name)
                            .is_some_and(|e| e.template.render(&Ctx::new().set("recv", "_recv".to_string()).into_value()) != plain)
                    });
                    if written_otherwise {
                        let shown = match &object.kind {
                            ExprKind::Name(n) | ExprKind::SelfField(n) => format!("'{n}'"),
                            _ => "the value before the dot".to_string(),
                        };
                        let msg = format!(
                            "the type of {shown} is not known, and '{member_name}' is written differently for {} in this dialect: declare its type",
                            bases.join(", ")
                        );
                        self.error(codes::RECEIVER_TYPE, object.span, msg);
                        return None;
                    }
                    // `not w.isEmpty` where every container writes its `not` form the same (Dart's `w.isNotEmpty`)
                    let entries: Vec<_> = bases.iter().filter_map(|b| self.lib_entry(b, &member_name)).collect();
                    if negating
                        && !entries.is_empty()
                        && entries.len() == bases.len()
                        && entries[0].negated.is_some()
                        && entries.iter().all(|e| e.negated == entries[0].negated)
                    {
                        let mut entry = entries[0].clone();
                        entry.template = entry.negated.take()?;
                        let recv = self.expr(object);
                        let recv = self.wrap(recv, P_POSTFIX);
                        self.negated_at = Some(span);
                        let key = format!("{}.{member_name}", bases[0]);
                        return Some(self.library_render(&key, &entry, Some(recv), None, Vec::new(), &[], type_args));
                    }
                    return None;
                }
                // what a method of a module of the program gives and nothing declares (`orders.where(...)`, a
                // query its base class makes) is that module's own value: its `count()` is not a list's. A class
                // of the type definitions keeps the rule of the name (`file.readText().trim()`)
                if let ExprKind::Call { callee, .. } = &object.kind
                    && let ExprKind::Member { object: owner, .. } = &callee.kind
                    && self.static_type(owner).and_then(|t| class_name(&t)).is_some_and(|c| self.decl_info(&c).is_some())
                {
                    return None;
                }
                // what every value has (`toString`) is `any`'s, never the one base that also declares it
                let candidates = if library::member_of("any", &member_name).is_some() {
                    Vec::new()
                } else {
                    library::bases_with(&member_name)
                };
                if candidates.is_empty() {
                    // `toString` exists on every value
                    library::member_of("any", &member_name)?;
                    "any"
                } else {
                    let mut templates = Vec::new();
                    for b in &candidates {
                        let m = library::member(b, &member_name)?;
                        if m.property == is_call {
                            return None;
                        }
                        templates.push(self.lib_entry(m.base, &member_name).map(|e| e.template));
                    }
                    if templates[0].is_some() && templates.iter().all(|t| t == &templates[0]) {
                        candidates[0]
                    } else {
                        let shown = match &object.kind {
                            ExprKind::Name(n) | ExprKind::SelfField(n) => format!("'{n}'"),
                            _ => "the value before the dot".to_string(),
                        };
                        self.error(
                            codes::RECEIVER_TYPE,
                            object.span,
                            format!(
                                "the type of {shown} is not known, and '{}' is written differently for {} in this dialect: declare its type",
                                member_name,
                                candidates.join(", ")
                            ),
                        );
                        return None;
                    }
                }
            }
        };
        // the dialect's own extension of the base type (`"key".tr` in the mobile platform): a property when it
        // is used as one, a method when it is called
        if library::member(base, &member_name).is_none()
            && let Some(entry) = self.lib_entry(base, &member_name)
        {
            let recv = self.expr(object);
            let recv = self.wrap(recv, P_POSTFIX);
            let key = format!("{base}.{member_name}");
            return Some(self.library_render(&key, &entry, Some(recv), None, Vec::new(), args.unwrap_or(&[]), type_args));
        }
        let Some(m) = library::member(base, &member_name) else {
            // a dialect's errors extend Error (status, code...): only `message` is the library's
            if base == "error" {
                return None;
            }
            let msg = match library::wrong(base, &member_name) {
                Some(fix) => format!("'{}' is not a member of Nuclear's {base}: use {fix}", member_name),
                None => format!("'{}' is not a member of Nuclear's {base} (nuclear help library)", member_name),
            };
            self.error(codes::LIBRARY_NAME, name.span, msg);
            return None;
        };
        if m.property && is_call {
            self.error(codes::LIBRARY_NAME, name.span, format!("'{}' is a property of {base}: write it without parentheses", member_name));
            return None;
        }
        if !m.property && !is_call {
            self.error(codes::LIBRARY_NAME, name.span, format!("'{0}' is a method of {base}: write {0}(...)", member_name));
            return None;
        }
        let Some(mut entry) = self.lib_entry(m.base, &member_name) else {
            self.error(codes::MISSING_TEMPLATE, span, format!("the dialect has no template for library.{}.{}", m.base, member_name));
            return None;
        };
        // under `not`: the member's own negation (`xs.isNotEmpty`, `len(xs) > 0`)
        if negating && let Some(not) = entry.negated.take() {
            entry.template = not;
            self.negated_at = Some(span);
        }
        let recv = self.expr(object);
        let mut recv = self.wrap(recv, P_POSTFIX);
        // `(5).toFixed(2)`: in JavaScript `5.` would start a decimal
        if self.d.options.int_member_parens && matches!(&object.kind, ExprKind::Number(n) if n.kind == NumberKind::Int) {
            recv = format!("({recv})");
        }
        let elem = recv_type.as_ref().and_then(elem_of);
        // the list members that compare or add the elements work on binary numbers in some targets
        if base == "list"
            && let Some(big) = elem.as_ref().and_then(num_kind_of).filter(|k| k.is_big())
            && (matches!(member_name.as_str(), "sum" | "min" | "max")
                || (big == NumKind::BigDouble
                    && matches!(member_name.as_str(), "sorted" | "sort" | "unique" | "indexOf" | "lastIndexOf" | "remove")))
        {
            let msg = format!("'{member_name}' of a list of {} is not in the standard library yet: write it with reduce or a loop", big.name());
            self.error(codes::BIG_UNSUPPORTED, name.span, msg);
        }
        // the types of a callback's parameters: the element (reduce: the accumulator first; replaceAll: a Match)
        let hints: Vec<Type> = match (base, member_name.as_str()) {
            ("list", "reduce") => {
                let acc = args.and_then(|a| a.first()).and_then(|a| self.static_type(&a.value));
                acc.into_iter().chain(elem.clone()).collect()
            }
            ("string", "replaceAll") => vec![named_type("Match", Vec::new(), span)],
            // a comparator: `(a, b) => ...`, both elements
            ("list", "sorted" | "sort") => elem.iter().flat_map(|t| [t.clone(), t.clone()]).collect(),
            _ => elem.clone().into_iter().collect(),
        };
        let key = format!("{}.{}", m.base, member_name);
        // the other number of `compareTo` is of the receiver's exact type: a literal takes it, anything else is N0119
        let exact = num_kind_of(&named_type(base, Vec::new(), span)).filter(|k| k.is_big() && member_name == "compareTo");
        if let Some(big) = exact {
            for a in args.unwrap_or(&[]) {
                if self.big_kind(&a.value) != Some(big) && number_literal(&a.value).is_none() {
                    let src = self.src_text_any(a.value.span);
                    let to = if big == NumKind::BigInt { "toBigInt" } else { "toBigDouble" };
                    let what = self.big_kind(&a.value).or_else(|| self.num_kind(&a.value)).map(|k| k.name()).unwrap_or("another type");
                    let msg = format!("'{src}' is {what}, and compareTo of a {} takes the same type: convert it ({src}.{to}())", big.name());
                    self.error(codes::BIG_MIX, a.value.span, msg);
                }
            }
        }
        self.exact_args = exact;
        let out = self.library_render(&key, &entry, Some(recv), elem.as_ref(), hints, args.unwrap_or(&[]), type_args);
        self.exact_args = None;
        Some(out)
    }

    /// A name of the dialect's imports that is not a value of a base type: a module imported as itself (`math`), or a
    /// function, a class or an object of a library's type definitions (`lodash: LoDashStatic`). Its members are the
    /// library's own (`lodash.max(list)`), never Nuclear's standard library. A variable the definitions give a base
    /// type (`urlAlphabet: string`) is a value like any other.
    fn library_object(&self, name: &str) -> bool {
        if self.d.default_imports.contains_key(name) {
            return true;
        }
        if !self.d.auto_imports.contains_key(name) {
            return false;
        }
        let base = |t: &str| {
            let t = t.trim_end_matches('?');
            matches!(t, "string" | "int" | "double" | "number" | "boolean") || t.ends_with("[]") || t.starts_with('<')
        };
        self.d.typedefs.get(name).is_some_and(|(_, d)| d.kind != "variable" || !d.ty.as_deref().is_some_and(base))
    }

    /// `Math.sqrt(x)`, `Json.encode(v)`, `DateTime.now()`, and the constructors `Regex(...)`, `Duration(...)`,
    /// `Set<int>()` (`new`).
    fn library_static(&mut self, obj: &str, name: &str, args: Option<&[Arg]>, type_args: &[Type], span: Span) -> Option<String> {
        let Some(m) = library::member_of(obj, name) else {
            let fix = library::WRONG_STATIC.iter().find(|(o, n, _)| *o == obj && *n == name).map(|(_, _, f)| *f);
            let msg = match fix {
                Some(fix) => format!("'{obj}.{name}' is not Nuclear: use {fix}"),
                None => format!("'{obj}.{name}' is not Nuclear (nuclear help library)"),
            };
            self.error(codes::LIBRARY_NAME, span, msg);
            return None;
        };
        if m.property && args.is_some() {
            self.error(codes::LIBRARY_NAME, span, format!("'{obj}.{name}' is a property: write it without parentheses"));
            return None;
        }
        if !m.property && args.is_none() {
            self.error(codes::LIBRARY_NAME, span, format!("'{obj}.{name}' is a method: write {obj}.{name}(...)"));
            return None;
        }
        let Some(entry) = self.lib_entry(obj, name) else {
            self.error(codes::MISSING_TEMPLATE, span, format!("the dialect has no template for library.{obj}.{name}"));
            return None;
        };
        // `Math` works on binary numbers; JSON has no exact number: an exact one goes as the text of `toString()`
        if obj == "Set" && type_args.iter().any(|t| matches!(&t.kind, TypeKind::Named { name, .. } if name == "bigdouble")) {
            self.error(codes::BIG_UNSUPPORTED, span, "a Set of bigdouble is not in the standard library yet: use a list, or a map keyed by toString()");
        }
        for a in args.unwrap_or(&[]) {
            let held = self.holds_big(&a.value);
            if obj == "Set" && self.holds(&a.value, &["bigdouble"]) {
                self.error(codes::BIG_UNSUPPORTED, a.value.span, "a Set of bigdouble is not in the standard library yet: use a list, or a map keyed by toString()");
            }
            if (obj == "Math" && self.big_kind(&a.value).is_some()) || (obj == "Json" && name == "encode" && held) {
                let msg = if obj == "Math" {
                    format!("'Math.{name}' works on int and double, not on an exact number: convert it, or use the exact number's own members")
                } else {
                    "JSON has no exact number: write a bigint or a bigdouble as the text of its toString(), and read it back with toBigInt() / toBigDouble()".to_string()
                };
                self.error(codes::BIG_UNSUPPORTED, a.value.span, msg);
            }
        }
        let key = format!("{obj}.{name}");
        Some(self.library_render(&key, &entry, None, None, Vec::new(), args.unwrap_or(&[]), type_args))
    }

    /// Whether a value is or holds an exact number: its type (`bigint[]`, `<string, bigdouble>`), or the items of a
    /// list or map literal.
    fn holds_big(&self, e: &Expr) -> bool {
        self.holds(e, &["bigint", "bigdouble"])
    }

    /// Whether a value is or holds a value of one of the types `names`.
    fn holds(&self, e: &Expr, names: &[&str]) -> bool {
        fn in_type(t: &Type, names: &[&str]) -> bool {
            match &t.kind {
                TypeKind::Nullable(i) | TypeKind::List(i) => in_type(i, names),
                TypeKind::Map(k, v) => in_type(k, names) || in_type(v, names),
                TypeKind::Named { name, args } => names.contains(&name.as_str()) || args.iter().any(|a| in_type(a, names)),
                _ => false,
            }
        }
        match &e.kind {
            ExprKind::List(items) => items.iter().any(|i| self.holds(i, names)),
            ExprKind::Object(entries) => entries.iter().any(|en| match en {
                ObjEntry::Pair { value, .. } => self.holds(value, names),
                ObjEntry::Shorthand(n) => self.var_type(&n.name).is_some_and(|t| in_type(&t, names)),
                ObjEntry::Spread(x) => self.holds(x, names),
            }),
            ExprKind::Spread(x) => self.holds(x, names),
            _ => self.static_type(e).is_some_and(|t| in_type(&t, names)),
        }
    }

    fn lib_entry(&self, base: &str, name: &str) -> Option<nuclear_dialect::model::LibMember> {
        self.d.library.get(base)?.get(name).map(|e| e.value.clone())
    }

    /// Renders a library template: `recv`, the arguments (`args`, `argN`, `named.<name>`), `elem`, `type_args`
    /// and, for the first expression lambda among the arguments, `fn` (`param`, `params`, `p0`, `p1`, `body`).
    #[allow(clippy::too_many_arguments)]
    fn library_render(
        &mut self,
        key: &str,
        entry: &nuclear_dialect::model::LibMember,
        recv: Option<String>,
        elem: Option<&Type>,
        hints: Vec<Type>,
        args: &[Arg],
        type_args: &[Type],
    ) -> String {
        let mut ctx = Ctx::new();
        if let Some(r) = recv {
            ctx = ctx.set("recv", r);
        }
        let mut positional = Vec::new();
        let mut named: BTreeMap<String, Value> = BTreeMap::new();
        let mut named_texts = Vec::new();
        let mut fn_parts: Option<Value> = None;
        let mut arg_bases = Vec::new();
        let mut arg_plain = Vec::new();
        let mut positional_prec = Vec::new();
        for a in args {
            let lambda = match &a.value.kind {
                ExprKind::Lambda(l) if fn_parts.is_none() => Some(l),
                _ => None,
            };
            if lambda.is_some() {
                self.lambda_hints = hints.clone();
            }
            let (text, prec) = match (self.exact_args, number_literal(&a.value)) {
                (Some(big), Some(n)) => self.big_literal(&a.value, n, big),
                _ => self.expr(&a.value),
            };
            self.lambda_hints.clear();
            if let Some(l) = lambda
                && let LambdaBody::Expr(body) = &l.body
            {
                fn_parts = Some(self.lambda_parts(l, body, &hints));
            }
            match &a.name {
                Some(n) => {
                    // a literal flag (`ignoreCase = true`) is a boolean, so `{{#named.ignoreCase}}` works
                    let value = match a.value.kind {
                        ExprKind::Bool(b) => Value::Bool(b),
                        _ => Value::str(&text),
                    };
                    // by the name as written: naming may have rewritten `ignoreCase` as `ignore_case`
                    let name = self.src_name(n);
                    named_texts.push(if self.d.options.named_args_native {
                        self.tpl("named_arg", Ctx::new().set("name", &name).set("value", &text), a.span)
                    } else {
                        format!("{name}: {text}")
                    });
                    named.insert(name, value);
                }
                None => {
                    let base = match self.static_type(&a.value).map(|t| receiver_base(&t)) {
                        Some(Recv::Base(b)) => Some(b),
                        _ => None,
                    };
                    // a text with nothing a target reads as a pattern (`$&` in JavaScript, `\1` in Python)
                    let plain = match &a.value.kind {
                        ExprKind::Str(pieces) => pieces
                            .iter()
                            .all(|p| matches!(p, StrPiece::Text(t) if !t.contains(['$', '\\']))),
                        _ => false,
                    };
                    arg_bases.push(base);
                    arg_plain.push(plain);
                    positional.push(text);
                    positional_prec.push(prec);
                }
            }
        }
        ctx = ctx.set("args", positional.join(", ")).flag("has_args", !positional.is_empty()).set("n", positional.len().to_string());
        for (i, base) in arg_bases.iter().enumerate() {
            // a marker, replaced after rendering by the argument, parenthesized where the template puts it next to
            // an operator (`{{recv}} * {{arg0}}` of `"x".repeat(a + b)`)
            ctx = ctx.set(&format!("arg{i}"), arg_marker(i));
            // `arg0_is.regex`: what the argument is, for a member that takes a string or a Regex
            let mut is = BTreeMap::new();
            if let Some(b) = base {
                is.insert(b.to_string(), Value::Bool(true));
            }
            // `arg1_is.plain`: a literal text that is the same text for every target's replace
            if arg_plain.get(i) == Some(&true) {
                is.insert("plain".to_string(), Value::Bool(true));
            }
            ctx = ctx.value(&format!("arg{i}_is"), Value::Map(is));
        }
        ctx = ctx.value("named", Value::Map(named));
        if let Some(f) = fn_parts {
            ctx = ctx.value("fn", f);
        }
        if let Some(e) = elem {
            let t = self.ty(e);
            ctx = ctx.set("elem", t);
            // `elem_is.double`: what the elements are, for a member written another way for them (`sum`, `join`)
            if let Recv::Base(b) = receiver_base(e) {
                ctx = ctx.value("elem_is", Value::Map(BTreeMap::from([(b.to_string(), Value::Bool(true))])));
            }
        }
        let targs: Vec<String> = type_args.iter().map(|t| self.ty(t)).collect();
        ctx = ctx.set("type_args", targs.join(", "));
        // `call_args`: every argument as the target writes a call (`days: 1, hours: 2` in Dart, `days=1` in Python)
        let call_args: Vec<String> = positional.iter().cloned().chain(named_texts).collect();
        ctx = ctx.set("call_args", call_args.join(", "));
        let rendered = entry.template.render(&ctx.into_value());
        if let Some(h) = &entry.helper
            && !self.helpers.contains_key(key)
        {
            let text = h.render(&Value::Map(BTreeMap::new()));
            // a template with two forms (`replaceAll` with a text or with a function) writes its helper only
            // for the form that calls it
            let own: Vec<&str> = text
                .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .filter(|w| w.len() > 1 && w.starts_with('_') && !w.starts_with("__"))
                .collect();
            if own.is_empty() || own.iter().any(|w| rendered.contains(w)) {
                self.helpers.insert(key.to_string(), text);
            }
        }
        fill_args(rendered, &positional, &positional_prec)
    }

    /// The parts of an expression lambda for a library template (Python writes a comprehension with them):
    /// its parameters' emitted names and its body. The body was already checked when the lambda was rendered.
    fn lambda_parts(&mut self, l: &Lambda, body: &Expr, hints: &[Type]) -> Value {
        let reported = self.diags.len();
        self.frames.push(Frame::default());
        let mut names = Vec::new();
        for (i, p) in l.params.iter().enumerate() {
            let n = self.declare_local(&p.name.name);
            if let Some(t) = p.ty.clone().or_else(|| hints.get(i).cloned())
                && let Some(f) = self.frames.last_mut()
            {
                f.types.insert(p.name.name.clone(), t);
            }
            names.push(n);
        }
        self.hoist_blocked += 1;
        let text = self.expr(body).0;
        self.hoist_blocked -= 1;
        self.frames.pop();
        self.diags.truncate(reported);
        let mut m = BTreeMap::new();
        m.insert("param".to_string(), Value::str(names.first().cloned().unwrap_or_default()));
        m.insert("params".to_string(), Value::str(names.join(", ")));
        for (i, n) in names.iter().enumerate() {
            m.insert(format!("p{i}"), Value::str(n));
        }
        // where a template writes the body as a condition (a comprehension's `if`), a conditional expression
        // keeps its own parentheses
        let cond = if matches!(body.kind, ExprKind::Ternary { .. }) { format!("({text})") } else { text.clone() };
        m.insert("cond".to_string(), Value::str(cond));
        m.insert("body".to_string(), Value::str(text));
        Value::Map(m)
    }

    /// The static type of an expression, when it is known: literals, typed or constructed variables, fields
    /// and methods of the program's classes, the members of the standard library, awaited calls.
    /// The type every branch that gives a value gives (a `null` one makes it nullable); `None` when they differ, one
    /// is not known or none gives a value.
    fn branches_type(&self, values: Vec<Result<Option<&Expr>, ()>>) -> Option<Type> {
        let (mut found, mut nullable): (Option<(Type, String)>, bool) = (None, false);
        for v in values {
            let Some(x) = v.ok()? else { continue };
            if matches!(x.kind, ExprKind::Null) {
                nullable = true;
                continue;
            }
            let t = self.static_type(x)?;
            let key = type_key(&t)?;
            match &found {
                Some((_, k)) if *k != key => return None,
                Some(_) => {}
                None => found = Some((t, key)),
            }
        }
        let (t, _) = found?;
        Some(if nullable && !matches!(t.kind, TypeKind::Nullable(_)) { Type { span: t.span, kind: TypeKind::Nullable(Box::new(t)) } } else { t })
    }

    fn static_type(&self, e: &Expr) -> Option<Type> {
        let sp = e.span;
        match &e.kind {
            // an if or a match used as a value: the type its branches give, when they all give the same one
            ExprKind::If(i) => {
                let blocks = i.branches.iter().map(|(_, b)| b).chain(i.otherwise.as_ref());
                self.branches_type(blocks.map(block_value).collect())
            }
            ExprKind::Match(m) => self.branches_type(
                m.arms
                    .iter()
                    .map(|a| match &a.body {
                        ArmBody::Expr(x) => Ok(Some(x)),
                        ArmBody::Block(b) => block_value(b),
                    })
                    .collect(),
            ),
            ExprKind::Str(_) => Some(named_type("string", Vec::new(), sp)),
            ExprKind::Number(n) => Some(named_type(if n.kind == NumberKind::Float { "double" } else { "int" }, Vec::new(), sp)),
            ExprKind::Bool(_) => Some(named_type("boolean", Vec::new(), sp)),
            ExprKind::List(items) => {
                // `[...xs, y]`: a spread gives the elements of its list
                let elem = items
                    .iter()
                    .find_map(|i| match &i.kind {
                        ExprKind::Spread(inner) => match self.static_type(inner)?.kind {
                            TypeKind::List(elem) => Some(*elem),
                            _ => None,
                        },
                        _ => self.static_type(i),
                    })
                    .unwrap_or_else(|| named_type("dynamic", Vec::new(), sp));
                Some(Type { span: sp, kind: TypeKind::List(Box::new(elem)) })
            }
            ExprKind::Object(_) => {
                let any = || Box::new(named_type("dynamic", Vec::new(), sp));
                Some(Type { span: sp, kind: TypeKind::Map(any(), any()) })
            }
            ExprKind::Name(n) => self.var_type(n),
            // `this` inside `extension X on String` is a String
            ExprKind::This => {
                let m = self.module.as_ref()?;
                let info = self.decl_info(&m.name)?;
                match (&info.kind, info.bases.as_slice()) {
                    (DeclKind::Kind(k), [on]) if k == "extension" => Some(named_type(on, Vec::new(), sp)),
                    _ => None,
                }
            }
            ExprKind::SelfField(n) => {
                let m = self.module.as_ref()?;
                self.field_type(&m.name, n)
            }
            ExprKind::Member { object, name, .. } => {
                if let ExprKind::Name(obj) = &object.kind
                    && self.lookup_local(obj).is_none()
                    && !self.is_member(obj)
                    && library::OBJECTS.contains(&obj.as_str())
                {
                    let m = library::member_of(obj, &self.src_name(name)).filter(|m| m.property)?;
                    return self.lib_ret(m.returns, None, sp);
                }
                // `Color.green`: an item of an enum is of the enum
                if let ExprKind::Name(obj) = &object.kind
                    && self.lookup_local(obj).is_none()
                    && self.enum_valued(obj).is_some()
                {
                    // (a member that is no item is the target's own: its type is not known)
                    let info = self.decl_info(obj).or_else(|| self.project.and_then(|p| p.decls.get(obj)).map(|x| &x.info))?;
                    return info.members.contains(&name.name).then(|| named_type(obj, Vec::new(), sp));
                }
                let t = self.static_type(object)?;
                // `level.value` / `role.name`: the text of an enum's item
                if let TypeKind::Named { name: tn, args } = &strip_nullable(t.clone()).kind
                    && args.is_empty()
                    && let Some(valued) = self.enum_valued(tn)
                {
                    if name.name != Self::enum_member_name(valued) {
                        return None;
                    }
                    let text = named_type("string", Vec::new(), sp);
                    let nullable = matches!(t.kind, TypeKind::Nullable(_));
                    return Some(if nullable { Type { kind: TypeKind::Nullable(Box::new(text)), span: sp } } else { text });
                }
                // `r.value` / `r.error` of a Result<E, T>
                if let TypeKind::Named { name: tn, args } = &strip_nullable(t.clone()).kind
                    && tn == "Result"
                    && let [e, v] = args.as_slice()
                {
                    return match name.name.as_str() {
                        "value" => Some(v.clone()),
                        "error" => Some(e.clone()),
                        "isOk" | "isErr" => Some(named_type("boolean", Vec::new(), sp)),
                        _ => None,
                    };
                }
                if let Some(cls) = class_name(&t)
                    && let Some(info) = self.decl_info(&cls)
                {
                    let field =
                        info.field_types.get(&name.name).cloned().or_else(|| self.field_type(&cls, &name.name))?;
                    return Some(subst_type(&field, &class_generics(info, &t)));
                }
                let Recv::Base(base) = receiver_base(&t) else { return None };
                let m = library::member(base, &self.src_name(name)).filter(|m| m.property)?;
                self.lib_ret(m.returns, Some(&t), sp)
            }
            // a call of a value that holds a function (`withTax(100)`, `halver()(4)`): what its type gives
            ExprKind::Call { callee, .. }
                if matches!(&callee.kind, ExprKind::Name(c) if self.lookup_local(c).is_some())
                    || matches!(callee.kind, ExprKind::Call { .. }) =>
            {
                match self.static_type(callee)?.kind {
                    TypeKind::Func { ret, .. } => Some(*ret),
                    _ => None,
                }
            }
            ExprKind::Call { callee, args, type_args } => match &callee.kind {
                ExprKind::Name(c) if self.lookup_local(c).is_none() => {
                    // `inject<Repo>()`: a function of the runtime whose only type argument is what it gives
                    if let [t] = type_args.as_slice()
                        && args.is_empty()
                        && !is_pascal(c)
                        && self.decl_info(c).is_none()
                        && !self.is_member(c)
                    {
                        return Some(t.clone());
                    }
                    if is_pascal(c) {
                        if library::OBJECTS.contains(&c.as_str()) {
                            let m = library::member_of(c, "new")?;
                            return self.lib_ret(m.returns, None, sp);
                        }
                        // `Box("hi")` is a `Box<string>`: its type parameters are written, or come from its arguments
                        let type_args = match self.decl_info(c) {
                            Some(info) if !info.generics.is_empty() && type_args.len() == info.generics.len() => {
                                type_args.clone()
                            }
                            Some(info) if !info.generics.is_empty() => {
                                let bound = self.bind_generics(&info.generics, &info.params, args);
                                let found: Vec<Type> =
                                    info.generics.iter().filter_map(|g| bound.get(g).cloned()).collect();
                                if found.len() == info.generics.len() { found } else { Vec::new() }
                            }
                            _ => Vec::new(),
                        };
                        // (a class a file imports without definitions is a class all the same: its `map` is its own)
                        return (self.decl_info(c).is_some() || self.d.defs.contains_key(c.as_str()) || self.imported.contains(c))
                            .then(|| named_type(c, type_args, sp));
                    }
                    // `~awaitAll([a(), b()])`: the results of its futures, in order
                    if self.decl_info(c).is_none()
                        && !self.is_member(c)
                        && self.src_text(callee.span).as_deref().unwrap_or(c) == "awaitAll"
                        && let [list] = args.as_slice()
                        && let Some(Type { kind: TypeKind::List(elem), .. }) = self.static_type(&list.value)
                    {
                        let result = match elem.kind {
                            TypeKind::Named { name, mut args } if (name == "Future" || name == "Promise") && args.len() == 1 => args.remove(0),
                            kind => Type { span: elem.span, kind },
                        };
                        return Some(named_type("Future", vec![Type { span: sp, kind: TypeKind::List(Box::new(result)) }], sp));
                    }
                    // `env("PORT")`: a function of the type definitions returns what they declare
                    if self.decl_info(c).is_none() && !self.module.as_ref().is_some_and(|m| m.members.contains(c)) {
                        return self.def_function_ret(c);
                    }
                    let sig = match self.decl_info(c) {
                        Some(info) => info.sig.clone(),
                        None => {
                            let m = self.module.as_ref().filter(|m| m.members.contains(c))?;
                            self.sig_of_method(self.decl_info(&m.name)?, c)?
                        }
                    };
                    let ret = sig.ret.clone()?;
                    // `first<T>(xs: T[]) T` called with an `int[]` gives an `int`
                    let ret = match self.decl_info(c) {
                        Some(info) if !info.generics.is_empty() => {
                            let mut bound = self.bind_generics(&info.generics, &info.params, args);
                            if type_args.len() == info.generics.len() {
                                bound = info.generics.iter().cloned().zip(type_args.iter().cloned()).collect();
                            }
                            subst_type(&ret, &bound)
                        }
                        _ => ret,
                    };
                    Some(if sig.is_async { named_type("Future", vec![ret], sp) } else { ret })
                }
                ExprKind::Member { object, name, .. } => {
                    if let ExprKind::Name(obj) = &object.kind
                        && self.lookup_local(obj).is_none()
                        && !self.is_member(obj)
                        && library::OBJECTS.contains(&obj.as_str())
                    {
                        let m = library::member_of(obj, &self.src_name(name)).filter(|m| !m.property)?;
                        return self.lib_ret(m.returns, None, sp);
                    }
                    // `Conf.all()`: a static method of a class of the project
                    if let ExprKind::Name(obj) = &object.kind
                        && self.lookup_local(obj).is_none()
                        && is_pascal(obj)
                        && let Some(info) = self.decl_info(obj)
                        && let Some(sig) = self.sig_of_method(info, &name.name)
                    {
                        let ret = sig.ret.clone()?;
                        return Some(if sig.is_async { named_type("Future", vec![ret], sp) } else { ret });
                    }
                    // `Paths.machine()`: a static method of a class of the type definitions
                    if let ExprKind::Name(obj) = &object.kind
                        && self.lookup_local(obj).is_none()
                        && is_pascal(obj)
                        && self.decl_info(obj).is_none()
                    {
                        let snake = crate::naming::snake(&name.name);
                        if let Some(ret) = self.d.typedefs.members(obj).into_iter().find_map(|(_, m)| {
                            (m.is_static && m.kind == "method" && (m.name == name.name || m.name == snake))
                                .then(|| m.returns.as_deref().and_then(nuclear_syntax::parse_type))
                                .flatten()
                        }) {
                            return Some(ret);
                        }
                    }
                    let Some(t) = self.static_type(object) else {
                        return self.only_base_ret(&self.src_name(name), false, sp);
                    };
                    if let Some(cls) = class_name(&t)
                        && let Some(info) = self.decl_info(&cls)
                    {
                        let sig = self.sig_of_method(info, &name.name)?;
                        let ret = subst_type(&sig.ret.clone()?, &class_generics(info, &t));
                        return Some(if sig.is_async { named_type("Future", vec![ret], sp) } else { ret });
                    }
                    let base = match receiver_base(&t) {
                        Recv::Base(b) => b,
                        Recv::Unknown => return self.only_base_ret(&self.src_name(name), false, sp),
                        Recv::Other => return None,
                    };
                    let m = library::member(base, &self.src_name(name)).filter(|m| !m.property)?;
                    // `xs.map((x) => x * 2.5)` is a list of what the lambda gives
                    if base == "list"
                        && self.src_name(name) == "map"
                        && let Some(ExprKind::Lambda(l)) = args.first().map(|a| &a.value.kind)
                        && let LambdaBody::Expr(body) = &l.body
                        && let [p] = l.params.as_slice()
                    {
                        let elem = p.ty.clone().or_else(|| elem_of(&strip_nullable(t.clone())))?;
                        self.hint_types.borrow_mut().push((p.name.name.clone(), elem));
                        let given = self.static_type(body);
                        self.hint_types.borrow_mut().pop();
                        if let Some(given) = given {
                            return Some(Type { span: sp, kind: TypeKind::List(Box::new(given)) });
                        }
                    }
                    if m.returns == library::Ret::Any && self.src_name(name) == "reduce" {
                        return args.first().and_then(|a| self.static_type(&a.value));
                    }
                    self.lib_ret(m.returns, Some(&t), sp)
                }
                _ => None,
            },
            ExprKind::Index { object, .. } => {
                let t = self.static_type(object)?;
                let t = strip_nullable(t);
                match &t.kind {
                    TypeKind::List(inner) => Some((**inner).clone()),
                    TypeKind::Map(_, v) => Some(Type { span: sp, kind: TypeKind::Nullable(v.clone()) }),
                    TypeKind::Named { name, args } => match (name.as_str(), args.as_slice()) {
                        ("string" | "String", _) => Some(named_type("string", Vec::new(), sp)),
                        ("Bytes", _) => Some(named_type("int", Vec::new(), sp)),
                        ("Match", _) => Some(Type { span: sp, kind: TypeKind::Nullable(Box::new(named_type("string", Vec::new(), sp))) }),
                        ("List", [a]) => Some(a.clone()),
                        ("Map", [_, v]) => Some(Type { span: sp, kind: TypeKind::Nullable(Box::new(v.clone())) }),
                        _ => None,
                    },
                    _ => None,
                }
            }
            ExprKind::Unary { op: UnaryOp::Await, expr } => {
                let t = self.static_type(expr)?;
                match &t.kind {
                    TypeKind::Named { name, args } if (name == "Future" || name == "Promise") && args.len() == 1 => Some(args[0].clone()),
                    _ => Some(t),
                }
            }
            ExprKind::Unary { op: UnaryOp::Neg | UnaryOp::BitNot, expr } => self.static_type(expr),
            ExprKind::Unary { op: UnaryOp::Not, .. } | ExprKind::Is { .. } => Some(named_type("boolean", Vec::new(), sp)),
            ExprKind::NonNull(inner) => self.static_type(inner).map(strip_nullable),
            ExprKind::Cast { ty, .. } => Some(ty.clone()),
            ExprKind::Ternary { then, .. } => self.static_type(then),
            ExprKind::Binary { op, left, right } => match op {
                BinaryOp::Eq
                | BinaryOp::NotEq
                | BinaryOp::Lt
                | BinaryOp::Gt
                | BinaryOp::LtEq
                | BinaryOp::GtEq
                | BinaryOp::And
                | BinaryOp::Or
                | BinaryOp::In => Some(named_type("boolean", Vec::new(), sp)),
                BinaryOp::Range => Some(Type { span: sp, kind: TypeKind::List(Box::new(named_type("int", Vec::new(), sp))) }),
                BinaryOp::Coalesce => match self.big_kind(left) {
                    Some(big) => Some(named_type(big.name(), Vec::new(), sp)),
                    None => self.static_type(right).or_else(|| self.static_type(left).map(strip_nullable)),
                },
                BinaryOp::Add
                    if [left, right].iter().any(|x| matches!(self.static_type(x).map(|t| receiver_base(&t)), Some(Recv::Base("string")))) =>
                {
                    Some(named_type("string", Vec::new(), sp))
                }
                _ => self.num_kind(e).map(|k| named_type(k.name(), Vec::new(), sp)),
            },
            _ => None,
        }
    }

    /// N0222: a member or an index of what an asynchronous call returns, without `~` (`books.exec(a).length`): the value
    /// is not there yet, so the target reads a promise or a coroutine.
    fn check_awaited(&mut self, object: &Expr) {
        // `found = books.all()` then `found.length`: the variable holds the call not awaited
        if let ExprKind::Name(n) = &object.kind
            && self.lookup_local(n).is_some()
            && let Some(t) = self.static_type(object)
            && let TypeKind::Named { name, args } = &strip_nullable(t).kind
            && name == "Future"
            && args.len() == 1
        {
            self.diags.push(Diagnostic::error(
                codes::NOT_AWAITED,
                object.span,
                format!("'{n}' holds an asynchronous call that was not awaited: its value is there only once awaited; write `{n} = ~...` where it is assigned"),
            ));
            return;
        }
        let Some((sig, shown, _)) = self.callee_sig(object) else { return };
        if sig.is_some_and(|s| s.is_async) {
            let call = self.src_text_any(object.span);
            self.diags.push(
                Diagnostic::error(
                    codes::NOT_AWAITED,
                    object.span,
                    format!("'{shown}' is asynchronous: its value is there only once awaited; write `(~{call})`"),
                )
                .with_fix(object.span, format!("(~{call})")),
            );
        }
    }

    /// The signature of what a call calls, when it is declared in Nuclear (a function, a method of a typed value),
    /// with the callee's name.
    /// with the callee's name and the module it belongs to.
    fn callee_sig(&self, call: &Expr) -> Option<(Option<Sig>, String, Option<String>)> {
        let ExprKind::Call { callee, .. } = &call.kind else { return None };
        match &callee.kind {
            ExprKind::Member { object: recv, name, .. } => {
                // `Module.method()`: the module itself (an injected use case in a test, a static method)
                let tn = match &recv.kind {
                    ExprKind::Name(n) if self.lookup_local(n).is_none() && self.decl_info(n).is_some() => n.clone(),
                    _ => {
                        let t = self.static_type(recv)?;
                        let TypeKind::Named { name: tn, .. } = &strip_nullable(t).kind else { return None };
                        tn.clone()
                    }
                };
                let tn = &tn;
                let info = self.decl_info(tn)?;
                let owner = match info.aliases.get(&name.name) {
                    Some((module, _)) => module.clone(),
                    None => tn.clone(),
                };
                Some((self.sig_of_method(info, &name.name), name.name.clone(), Some(owner)))
            }
            ExprKind::Name(f) if self.lookup_local(f).is_none() => Some((self.decl_info(f).map(|i| i.sig.clone()), f.clone(), None)),
            _ => None,
        }
    }

    /// What a call of `sig` gives can never be awaited: its body awaits nothing, it does not return a `Future`, and
    /// the call its last line returns (followed through the functions and methods of the project) is known sync too.
    fn known_sync(&self, sig: &Sig, owner: Option<&str>, depth: usize) -> bool {
        let gives_future = sig.ret.as_ref().is_some_and(|t| matches!(&t.kind, TypeKind::Named { name, .. } if name == "Future" || name == "Stream"));
        if !sig.sync || gives_future || depth > 8 {
            return false;
        }
        let owner_info = owner.and_then(|o| self.decl_info(o));
        let (next, next_owner) = match &sig.tail {
            None => return true,
            Some(TailCall::Unknown) => return false,
            Some(TailCall::Name(n)) => match owner_info.and_then(|i| self.sig_of_method(i, n)) {
                Some(s) => (s, owner.map(str::to_string)),
                None => match self.decl_info(n).filter(|i| matches!(i.kind, DeclKind::Function)) {
                    Some(i) => (i.sig.clone(), None),
                    None => return false,
                },
            },
            Some(TailCall::Of(module, method)) => match self.decl_info(module).and_then(|i| self.sig_of_method(i, method)) {
                Some(s) => (s, Some(module.clone())),
                None => return false,
            },
            Some(TailCall::Member(field, method)) => {
                let Some(TypeKind::Named { name: tn, .. }) = owner_info.and_then(|i| i.field_types.get(field)).map(|t| strip_nullable(t.clone()).kind) else {
                    return false;
                };
                let Some(s) = self.decl_info(&tn).and_then(|i| self.sig_of_method(i, method)) else { return false };
                (s, Some(tn))
            }
        };
        self.known_sync(&next, next_owner.as_deref(), depth + 1)
    }

    /// N0216 for `[kinds.<k>] state_value`: a method with `@state(Model.field)` gives what that field holds (the Ok of
    /// its Result), and nothing for a boolean field (a state without data).
    fn check_state_value(&mut self, md: &Decl, dec: &str) {
        for d in md.decorators.iter().filter(|d| d.name == dec) {
            let Some(arg) = d.args.iter().flatten().next() else { continue };
            let ExprKind::Member { object, name: field, .. } = &arg.value.kind else { continue };
            let ExprKind::Name(model) = &object.kind else { continue };
            let Some(want) = self.decl_info(model).and_then(|i| i.field_types.get(&field.name)).cloned() else { continue };
            let gives = md.ret.clone().map(|t| self.result_type(&t).map_or(Some(t.clone()), |r| r.ok)).unwrap_or(None).filter(|t| !is_void(t));
            let boolean = matches!(&want.kind, TypeKind::Named { name, .. } if name == "boolean");
            let shown = |me: &mut Self, t: &Type| me.ty(&strip_nullable(t.clone()));
            let wrong = match (&gives, boolean) {
                (Some(_), true) => Some(format!(
                    "'{model}.{}' is a state without data (boolean), so '{}' cannot give it a value: declare @{dec}({model}.{}) on a method without body (`done()`) and call it from another method once its Result is handled (`Ok(_) -> done()`)",
                    field.name, md.name.name, field.name
                )),
                (Some(g), false) if shown(self, g) != shown(self, &want) => Some(format!(
                    "'{model}.{}' holds {}: '{}' gives {}; return what the state shows, or point @{dec} at the field that holds it",
                    field.name,
                    nuc_type(&want),
                    md.name.name,
                    nuc_type(g)
                )),
                _ => None,
            };
            if let Some(msg) = wrong {
                self.error(codes::KIND_RETURN_TYPE, md.name.span, msg);
            }
        }
    }

    /// N0224: `~` before a call of a function or method written in Nuclear that awaits nothing (the mirror of N0222):
    /// Python cannot await what it returns.
    fn check_not_async(&mut self, awaited: &Expr, whole: Span) {
        let Some((Some(sig), shown, owner)) = self.callee_sig(awaited) else { return };
        if !self.known_sync(&sig, owner.as_deref(), 0) {
            return;
        }
        let call = self.src_text_any(awaited.span);
        self.diags.push(
            Diagnostic::error(
                codes::NOT_ASYNC,
                whole,
                format!("'{shown}' is not asynchronous (it awaits nothing): its value is there already; write `{call}` without `~`"),
            )
            .with_fix(whole, call),
        );
    }

    /// `r.isOk`, `r.isErr`, `r.value`, `r.error` of a kept Result, as the dialect writes each (`r.isRight()`).
    fn result_member(&mut self, object: &Expr, name: &Ident, span: Span) -> Option<String> {
        let key = match self.src_name(name).as_str() {
            "isOk" => "result_is_ok",
            "isErr" => "result_is_err",
            "value" => "result_value",
            "error" => "result_error",
            _ => return None,
        };
        let t = self.static_type(object)?;
        let TypeKind::Named { name: tn, args } = &t.kind else { return None };
        let [err, ok] = args.as_slice() else { return None };
        if tn != "Result" || !self.has(key) {
            return None;
        }
        let (ok, err) = (self.ty(ok), self.ty(err));
        let result = self.expr(object);
        let result = self.wrap(result, P_POSTFIX);
        Some(self.tpl(key, Ctx::new().set("result", result).set("ok", ok).set("err", err), span))
    }

    /// N0114: a `Result` has `value`, `error`, `isOk` and `isErr` only (`found.length` of a `Result<E, T[]>`).
    fn check_result_member(&mut self, object: &Expr, name: &Ident) {
        // inside a function that returns a Result a call's Result unwraps by itself (`findUser(id).name`)
        let unwraps = self.fn_ctx.last().is_some_and(|c| c.result.is_some()) && !self.cur_kind.is_some_and(|k| k.keep_results);
        if unwraps && matches!(object.kind, ExprKind::Call { .. } | ExprKind::Unary { op: UnaryOp::Await, .. }) {
            return;
        }
        let Some(t) = self.static_type(object) else { return };
        let TypeKind::Named { name: tn, args } = &strip_nullable(t).kind else { return };
        if tn != "Result" || args.len() != 2 || matches!(self.src_name(name).as_str(), "value" | "error" | "isOk" | "isErr") {
            return;
        }
        let shown = self.src_name(name);
        let recv = self.src_text_any(object.span);
        let fix = format!("{recv}.value.{shown}");
        self.diags.push(
            Diagnostic::error(
                codes::LIBRARY_NAME,
                name.span,
                format!("'{shown}' is not a member of a Result (it has value, error, isOk and isErr): the value is `{fix}`"),
            )
            .with_fix(Span::new(object.span.start, name.span.end), fix),
        );
    }

    /// N0114: an index of a kept `Result` (`found[0]` of a `Result<E, T[]>`): the list is its `value`.
    fn check_result_index(&mut self, object: &Expr) {
        let Some(t) = self.static_type(object) else { return };
        if !matches!(&strip_nullable(t).kind, TypeKind::Named { name, args } if name == "Result" && args.len() == 2) {
            return;
        }
        let recv = self.src_text_any(object.span);
        self.diags.push(
            Diagnostic::error(codes::LIBRARY_NAME, object.span, format!("a Result has no index: the list is `{recv}.value`"))
                .with_fix(object.span, format!("{recv}.value")),
        );
    }

    /// The source text a span covers (any text, unlike `src_text`).
    fn src_text_any(&self, span: Span) -> String {
        self.source.get(span.start..span.end).unwrap_or("...").to_string()
    }

    /// The signature of a method of a declaration; an alias (`list() = ListTasks.exec`) takes its target's.
    fn sig_of_method(&self, info: &DeclInfo, name: &str) -> Option<Sig> {
        match info.method_sigs.get(name) {
            Some(sig) if sig.ret.is_some() => Some(sig.clone()),
            own => {
                let Some((module, method)) = info.aliases.get(name) else { return own.cloned() };
                let target = self.decl_info(module)?.method_sigs.get(method)?.clone();
                let is_async = target.is_async || own.is_some_and(|s| s.is_async);
                Some(Sig { ret: target.ret, is_async, sync: target.sync && !is_async, tail: target.tail, is_static: target.is_static })
            }
        }
    }

    /// What a member of an unknown receiver gives when the name belongs to one base type only, and its result
    /// does not depend on the receiver (`x.split(",")` is a `string[]`).
    fn only_base_ret(&self, name: &str, property: bool, sp: Span) -> Option<Type> {
        let bases = library::bases_with(name);
        let [base] = bases.as_slice() else { return None };
        let m = library::member(base, name).filter(|m| m.property == property)?;
        self.lib_ret(m.returns, None, sp)
    }

    /// The type a library member gives, from the receiver's type.
    fn lib_ret(&self, r: library::Ret, recv: Option<&Type>, sp: Span) -> Option<Type> {
        use library::Ret;
        let t = |n: &str| named_type(n, Vec::new(), sp);
        let list = |inner: Type| Type { span: sp, kind: TypeKind::List(Box::new(inner)) };
        let opt = |inner: Type| Type { span: sp, kind: TypeKind::Nullable(Box::new(inner)) };
        let recv_t = recv.cloned().map(strip_nullable);
        let elem = recv_t.as_ref().and_then(elem_of);
        Some(match r {
            Ret::Str => t("string"),
            Ret::StrOpt => opt(t("string")),
            Ret::Int => t("int"),
            Ret::IntOpt => opt(t("int")),
            Ret::Double => t("double"),
            Ret::DoubleOpt => opt(t("double")),
            Ret::BigInt => t("bigint"),
            Ret::BigIntOpt => opt(t("bigint")),
            Ret::BigDouble => t("bigdouble"),
            Ret::BigDoubleOpt => opt(t("bigdouble")),
            Ret::Bool => t("boolean"),
            Ret::Void => t("void"),
            Ret::Same => recv_t?,
            Ret::Elem => elem?,
            Ret::ElemOpt => opt(elem?),
            Ret::ListElem => list(elem?),
            Ret::ListStr => list(t("string")),
            Ret::ListInt => list(t("int")),
            Ret::ListAny => list(t("dynamic")),
            Ret::Keys => list(map_types(recv_t.as_ref()?)?.0),
            Ret::Values => list(map_types(recv_t.as_ref()?)?.1),
            Ret::GroupMap => Type { span: sp, kind: TypeKind::Map(Box::new(t("dynamic")), Box::new(list(elem?))) },
            Ret::Num => match recv_t.as_ref().map(receiver_base) {
                Some(Recv::Base("list")) => elem?,
                Some(Recv::Base("int")) => t("int"),
                _ => t("double"),
            },
            Ret::MatchOpt => opt(t("Match")),
            Ret::ListMatch => list(t("Match")),
            Ret::DateTime => t("DateTime"),
            Ret::DateTimeOpt => opt(t("DateTime")),
            Ret::Duration => t("Duration"),
            Ret::Bytes => t("Bytes"),
            Ret::Regex => t("Regex"),
            Ret::SetAny => named_type("Set", vec![t("dynamic")], sp),
            Ret::Error => t("Error"),
            Ret::Any => return None,
        })
    }

    fn map_kind(&self, e: &Expr) -> (bool, bool) {
        let ty = match &e.kind {
            ExprKind::Object(_) => return (false, true),
            ExprKind::Call { callee, .. } if matches!(&callee.kind, ExprKind::Name(c) if c == "Map") => return (true, false),
            ExprKind::Name(n) => self.frames.iter().rev().find_map(|f| f.types.get(n)).cloned().or_else(|| {
                let m = self.module.as_ref()?;
                self.field_type(&m.name, n)
            }),
            // a call, a member, a static method: what it returns (`Conf.all()["k"]`)
            _ => self.static_type(e),
        };
        let mut ty = ty;
        if let Some(Type { kind: TypeKind::Nullable(inner), .. }) = &ty {
            ty = Some((**inner).clone());
        }
        match ty.map(|t| t.kind) {
            Some(TypeKind::Map(..)) => (false, true),
            Some(TypeKind::Named { name, .. }) if name == "Map" => (true, false),
            _ => (false, false),
        }
    }

    /// Whether an expression is surely an integer or a decimal, from literals, typed variables and
    /// arithmetic between them. `None` when it is not known.
    fn num_kind(&self, e: &Expr) -> Option<NumKind> {
        match &e.kind {
            ExprKind::Number(n) => Some(if n.kind == NumberKind::Float { NumKind::Double } else { NumKind::Int }),
            ExprKind::Name(n) | ExprKind::SelfField(n) => {
                // a local, then a field of the module being written
                let local = self.var_type(n).or_else(|| self.frames.iter().rev().find_map(|f| f.types.get(n)).cloned());
                let ty = local.or_else(|| {
                    let m = self.module.as_ref()?;
                    self.field_type(&m.name, n)
                })?;
                num_kind_of(&ty)
            }
            // `item.price`, `xs.length`, `half(n)`, `xs[0]`: what its type says
            ExprKind::Call { .. } | ExprKind::Member { .. } | ExprKind::Index { .. } | ExprKind::NonNull(_) => {
                num_kind_of(&self.static_type(e)?)
            }
            ExprKind::Unary { op: UnaryOp::Neg | UnaryOp::BitNot, expr } => self.num_kind(expr),
            ExprKind::Binary { op: BinaryOp::Coalesce, left, .. } => self.big_kind(left),
            ExprKind::Binary { op, left, right } => {
                let (l, r) = (self.num_kind(left), self.num_kind(right));
                if let Some(big) = [l, r].into_iter().flatten().find(|k| k.is_big()) {
                    return self.big_result(*op, big, left, right);
                }
                match op {
                    BinaryOp::Div => Some(NumKind::Double),
                    BinaryOp::IntDiv
                    | BinaryOp::BitAnd
                    | BinaryOp::BitOr
                    | BinaryOp::BitXor
                    | BinaryOp::Shl
                    | BinaryOp::Shr
                    | BinaryOp::UShr => Some(NumKind::Int),
                    BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Rem | BinaryOp::Pow => {
                        if l == Some(NumKind::Double) || r == Some(NumKind::Double) {
                            Some(NumKind::Double)
                        } else if l == Some(NumKind::Int) && r == Some(NumKind::Int) {
                            Some(NumKind::Int)
                        } else {
                            None
                        }
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// The kind of an operation on an exact number, when its operands allow it: the other side is the same kind or a
    /// literal that takes it; the exponent of `**` is an `int`. `None` is an operation N0119 or N0120 refuses.
    fn big_result(&self, op: BinaryOp, big: NumKind, left: &Expr, right: &Expr) -> Option<NumKind> {
        let fits = |e: &Expr| self.num_kind(e) == Some(big) || self.literal_fits(e, big);
        match op {
            BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Rem if fits(left) && fits(right) => Some(big),
            BinaryOp::Div if big == NumKind::BigDouble && fits(left) && fits(right) => Some(big),
            BinaryOp::IntDiv if fits(left) && fits(right) => Some(NumKind::BigInt),
            BinaryOp::Pow if self.num_kind(left) == Some(big) && self.num_kind(right) == Some(NumKind::Int) => Some(big),
            _ => None,
        }
    }

    /// A literal that takes the exact kind `big`: a whole literal for both, a decimal one only for `bigdouble`.
    fn literal_fits(&self, e: &Expr, big: NumKind) -> bool {
        number_literal(e).is_some_and(|n| n.kind != NumberKind::Float || big == NumKind::BigDouble)
    }

    /// The exact kind of a value (`bigint`, `bigdouble`), also when it may be missing (`"7".toBigInt() ?? 0`).
    fn big_kind(&self, e: &Expr) -> Option<NumKind> {
        self.num_kind(e).filter(|k| k.is_big()).or_else(|| {
            let t = strip_nullable(self.static_type(e)?);
            num_kind_of(&t).filter(|k| k.is_big())
        })
    }

    fn name_value(&mut self, n: &str, span: Span) -> String {
        if let Some(local) = self.lookup_local(n) {
            self.count_local_write(&local);
            if self.provided_needs.values().any(|v| v == n) {
                self.context_after_await(&format!("`{n}`"), span);
            }
            return local;
        }
        if self.is_member(n) && !self.provided.contains_key(n) {
            let read = self.member_access(n, false, span);
            if self.reads_narrowed_field(n) {
                return self.tpl("non_null", Ctx::new().set("expr", read), span);
            }
            return read;
        }
        // a member of the module is not a free name: only what reaches outside the file may import another
        self.free_names.insert(n.to_string());
        if let Some(t) = self.provided.get(n).cloned() {
            // a member of the module gives it too (`context` of a stateful screen's `State`, in `initState`)
            if let Some(needs) = self.provided_needs.get(n).cloned()
                && self.lookup_local(&needs).is_none()
                && !self.is_member(&needs)
            {
                self.error(
                    codes::PROVIDED_WITHOUT_CONTEXT,
                    span,
                    format!(
                        "'{n}' is the screen's, reached through its `{needs}`, which this method does not have: give the method a parameter `{needs}: BuildContext` and pass the screen's (`build` has it)"
                    ),
                );
            }
            if let Some(needs) = self.provided_needs.get(n).cloned()
                && self.lookup_local(&needs).is_some()
            {
                self.context_after_await(&format!("`{n}` (through `{needs}`)"), span);
            }
            let name = self.decl_names.get(n).cloned().unwrap_or_else(|| n.to_string());
            return t.render(&Ctx::new().set("name", name).into_value());
        }
        if let Some(out) = self.decl_names.get(n) {
            return out.clone();
        }
        // a name of neither the file, its imports nor the project: when it is a helper of the language
        // (`helpers.rs`) the helper is brought, also where the target has a function of that name
        if !self.imported.contains(n)
            && !self.project.is_some_and(|p| p.decls.contains_key(n))
            && !self.open_imports
            && !self.module.as_ref().is_some_and(|m| m.open)
        {
            self.undefined.insert(n.to_string());
        }
        self.check_defined(n, span);
        if !self.known_symbol(n) || self.d.auto_imports.contains_key(n) {
            self.check_plugin_name(n, span);
            self.refs.insert(n.to_string());
        }
        n.to_string()
    }

    /// N0105 for a variable of a block that already ended, N0106 for a camelCase name that nothing
    /// defines. Not reported when the file or module brings names this file cannot see (a whole-module
    /// `use`, a base declared elsewhere).
    fn check_defined(&mut self, n: &str, span: Span) {
        if self.known_symbol(n) || !n.starts_with(|c: char| c.is_lowercase() || c == '_') {
            return;
        }
        // `string`, `int`, `any`...: a type of the language is not a value (the target has no such name)
        if PRIMITIVES.contains(&n) {
            self.error(codes::UNDEFINED_NAME, span, format!("'{n}' is a type, not a value"));
            return;
        }
        if self.d.types.contains_key(n) {
            return;
        }
        if self.frames.iter().any(|f| f.gone.contains(n)) {
            self.error(
                codes::OUT_OF_SCOPE,
                span,
                format!("'{n}' was created inside a block (if, for, while, match, try) and does not exist here; to take a value out of an if or match, use it as a value: {n} = if ..."),
            );
            return;
        }
        if self.open_imports || self.module.as_ref().is_some_and(|m| m.open) {
            return;
        }
        let candidates: Vec<String> = self
            .frames
            .iter()
            .flat_map(|f| f.vars.keys().cloned())
            .chain(self.module.iter().flat_map(|m| m.members.iter().cloned()))
            .collect();
        let hint = closest(n, candidates.iter().map(String::as_str))
            .map(|c| format!("; did you mean '{c}'?"))
            .unwrap_or_default();
        self.error(codes::UNDEFINED_NAME, span, format!("'{n}' is not defined{hint}"));
    }

    /// F6 of specs/001: a class of the type definitions called with a named argument it does not have
    /// (N0219), or a PascalCase call nothing defines (N0220). Only in a project (a single file cannot see the
    /// classes of the files beside it) and with type definitions, which list every class the target can see.
    fn check_construct(&mut self, n: &str, args: &[Arg], span: Span) {
        if self.project.is_none()
            || self.d.typedefs.packages.is_empty()
            || self.open_imports
            || self.module.as_ref().is_some_and(|m| m.open)
        {
            return;
        }
        let local = self.decl_names.contains_key(n) || self.decls.contains_key(n) || self.imported.contains(n);
        // the class imported under that name must be the one of the definitions (a dialect can import another)
        let same = match self.d.auto_imports.get(n) {
            Some(m) => self.d.def_libraries.get(n).is_some_and(|libs| libs.contains(&m.value)),
            None => true,
        };
        // with named_args = "object" (TypeScript) the named arguments are one options object, not the parameters
        let native = self.d.options.named_args_native;
        if let Some(params) = self.d.defs.get(n).and_then(|c| c.params.as_ref()).filter(|_| !local && same && native) {
            for a in args {
                let Some(name) = &a.name else { continue };
                if params.iter().any(|p| p == &name.name) {
                    continue;
                }
                let hint = closest(&name.name, params.iter().map(String::as_str))
                    .map(|c| format!("did you mean '{c}'? "))
                    .unwrap_or_default();
                let msg = format!("{n}(...) has no parameter '{}'; {hint}its parameters: {}", name.name, params.join(", "));
                self.error(codes::UNKNOWN_NAMED_ARG, name.span, msg);
            }
            return;
        }
        if local || self.known_symbol(n) || self.d.types.contains_key(n) || self.d.defs.contains_key(n) {
            return;
        }
        let names = self.decl_names.keys().chain(self.d.auto_imports.keys()).chain(self.d.globals.iter());
        let hint = closest(n, names.map(String::as_str)).map(|c| format!("; did you mean '{c}'?")).unwrap_or_default();
        self.error(
            codes::UNKNOWN_CONSTRUCTOR,
            span,
            format!("'{n}' is not a class of this project nor of the dialect's type definitions{hint} (nuclear defs search)"),
        );
    }

    /// A type written in the file is Nuclear's or a declaration: of the file, of the project, imported or of the
    /// type definitions (N0220). Checked in a file built alone too, but for a class in a platform's dialect.
    fn check_type_name(&mut self, name: &str, span: Span) {
        // what other languages call Nuclear's own types: an error also where the target has a class of that name
        let own = match name {
            "str" | "text" | "char" => Some("string"),
            "float" | "decimal" => Some("double"),
            "integer" | "long" | "short" => Some("int"),
            "num" => Some("number"),
            "unit" => Some("void"),
            "object" | "unknown" => Some("any"),
            _ => None,
        };
        let nuclear = PRIMITIVES.contains(&name) || name == "null" || NUCLEAR_TYPES.contains(&name);
        let declared = self.decl_names.contains_key(name) || self.decls.contains_key(name) || self.imported.contains(name);
        if nuclear || declared || self.open_imports {
            return;
        }
        if own.is_none()
            && (self.module.as_ref().is_some_and(|m| m.open)
            || self.known_symbol(name)
            || self.d.types.contains_key(name)
            || self.d.defs.contains_key(name)
            || self.d.typedefs.get(name).is_some())
        {
            return;
        }
        let names = self.decl_names.keys().chain(self.decls.keys()).chain(self.d.auto_imports.keys()).map(String::as_str);
        let near = own.or_else(|| closest(name, PRIMITIVES.iter().copied().chain(NUCLEAR_TYPES.iter().copied()).chain(names)));
        // a piece of a platform's project built alone does not see the classes of the files beside it
        if is_pascal(name) && self.project.is_none() && self.d.platform.is_some() {
            return;
        }
        // a dialect without type definitions cannot tell a class of the target (`HTMLElement`) from a mistake: there
        // only a name close to a known one is reported
        if is_pascal(name) && near.is_none() && self.d.typedefs.packages.is_empty() {
            return;
        }
        let hint = near.map(|c| format!("; did you mean '{c}'?")).unwrap_or_default();
        let d = Diagnostic::error(
            codes::UNKNOWN_CONSTRUCTOR,
            span,
            format!("'{name}' is not a type: not one of Nuclear's, nor a class declared or imported here{hint}"),
        );
        self.diags.push(match own {
            Some(o) => d.with_fix(Span::new(span.start, span.start + name.len()), o),
            None => d,
        });
    }

    /// N0304: a kind or a name of a plugin the project's `config.nuc` does not enable.
    fn plugin_hint(&self, plugin: &str) -> String {
        let file = self.d.project.manifest.as_ref().map_or("config.nuc", |m| m.file.as_str());
        format!("it belongs to the plugin '{plugin}': enable it in {file} with plugins({plugin} = true)")
    }

    /// `plugins.<name>` of a kind's or a method's template: the plugins `config.nuc` enables, so a dialect writes
    /// a plugin's part only when it is on (`{{#plugins.telemetry}}`).
    fn plugin_flags(&self) -> Value {
        let on = self.project.and_then(|p| p.plugins.as_ref()).unwrap_or(&self.plugins);
        Value::Map(on.iter().map(|n| (n.clone(), Value::Bool(true))).collect())
    }

    /// `package.<key>` of a kind's template: the `[plugin] values` of the package whose source this file is.
    fn package_values(&self) -> Value {
        let values = self.project.and_then(|p| p.package_values.get(&self.file_path));
        Value::Map(values.into_iter().flatten().map(|(k, v)| (k.clone(), Value::str(v))).collect())
    }

    /// `runtime.<word>` of a method's template: the dialect's `[runtime]` dictionary.
    fn runtime_names(&self) -> Value {
        Value::Map(self.d.runtime.iter().map(|(k, v)| (k.clone(), Value::str(v))).collect())
    }

    /// `site` of a method's template: where it is written, the parts of `[call_site]`'s breadcrumb as constants
    /// (`site.component`, `site.kind`, `site.path`, `site.line`).
    fn site(&self, span: Span) -> Value {
        let line = self.line_starts.partition_point(|&s| s <= span.start);
        Ctx::new()
            .set("component", self.component())
            .set("kind", &self.kind_name)
            .set("path", &self.file_path)
            .set("line", line.to_string())
            .into_value()
    }

    fn disabled_plugin_of_kind(&self, kind: &str) -> Option<String> {
        let enabled = self.project?.plugins.as_ref()?;
        let p = self.d.project.plugins.iter().find(|p| p.kinds.iter().any(|k| k == kind))?;
        (!enabled.contains(&p.name)).then(|| p.name.clone())
    }

    fn check_plugin_name(&mut self, name: &str, span: Span) {
        let Some(enabled) = self.project.and_then(|p| p.plugins.as_ref()) else { return };
        if self.plugin_names.is_none() {
            let mut map = HashMap::new();
            for p in self.d.project.plugins.iter().filter(|p| !enabled.contains(&p.name)) {
                for n in &p.names {
                    map.entry(n.clone()).or_insert_with(|| p.name.clone());
                }
                for r in &p.defs {
                    let pkg = r.split('@').next().unwrap_or(r);
                    if let Some(index) = self.d.typedefs.package(pkg).and_then(|pk| pk.index().ok()) {
                        for sym in index.symbols.keys() {
                            map.entry(sym.clone()).or_insert_with(|| p.name.clone());
                        }
                    }
                }
            }
            self.plugin_names = Some(map);
        }
        let plugin = self.plugin_names.as_ref().and_then(|m| m.get(name)).cloned();
        if let Some(plugin) = plugin
            && !self.decl_names.contains_key(name)
            && self.plugin_reported.insert(name.to_string())
        {
            let msg = format!("'{name}' is not available: {}", self.plugin_hint(&plugin));
            self.error(codes::PLUGIN_DISABLED, span, msg);
        }
    }

    /// `= null` is left out when the target already defaults to null (options.omit_null_default).
    fn omitted_default(&self, e: &Expr) -> bool {
        self.d.options.omit_null_default && matches!(e.kind, ExprKind::Null)
    }

    fn string(&mut self, pieces: &[StrPiece]) -> String {
        let o = &self.d.options;
        let interp = pieces.iter().any(|p| matches!(p, StrPiece::Interp(_)));
        let quote = if interp { o.interp_quote.clone() } else { o.string_quote.clone() };
        let dollar = o.dollar_escape.clone();
        let (open, close) = (o.interp_open.clone(), o.interp_close.clone());
        let braces = interp && o.interp_brace_escape;
        let mut out = if interp { format!("{}{quote}", o.interp_prefix) } else { quote.clone() };
        for (i, p) in pieces.iter().enumerate() {
            match p {
                StrPiece::Text(t) => {
                    let mut chars = t.chars().peekable();
                    while let Some(c) = chars.next() {
                        match c {
                            '\\' => out.push_str("\\\\"),
                            '\n' => out.push_str("\\n"),
                            '\t' => out.push_str("\\t"),
                            '\r' => out.push_str("\\r"),
                            '\0' => out.push_str("\\0"),
                            '$' if dollar == "always"
                                || (dollar == "before_brace" && interp && chars.peek() == Some(&'{')) =>
                            {
                                out.push_str("\\$")
                            }
                            c if quote.starts_with(c) => {
                                out.push('\\');
                                out.push(c);
                            }
                            '{' | '}' if braces => {
                                out.push(c);
                                out.push(c);
                            }
                            c => out.push(c),
                        }
                    }
                }
                StrPiece::Interp(e) => {
                    let v = self.expr(e);
                    let v = self.shown(e, v);
                    // `$name` when the next character cannot continue the name
                    let bare = self.d.options.interp_bare_names
                        && is_plain_name(&v)
                        && matches!(e.kind, ExprKind::Name(_))
                        && !matches!(pieces.get(i + 1), Some(StrPiece::Text(t)) if t.starts_with(|c: char| c.is_alphanumeric() || c == '_'));
                    if bare {
                        out.push('$');
                        out.push_str(&v);
                    } else {
                        out.push_str(&open);
                        out.push_str(&v);
                        out.push_str(&close);
                    }
                }
            }
        }
        out.push_str(&quote);
        out
    }

    fn object(&mut self, entries: &[ObjEntry], span: Span) -> String {
        let any_here = std::mem::take(&mut self.any_here);
        let exact = self.exact_values.take();
        let mut rendered = Vec::new();
        for en in entries {
            let text = match en {
                ObjEntry::Pair { key, value } => {
                    let k = match key {
                        ObjKey::Ident(i) => self.tpl("object_key_ident", Ctx::new().set("key", &i.name), i.span),
                        ObjKey::Str(s) => self.tpl("object_key_string", Ctx::new().set("key", s), span),
                    };
                    self.any_literal = if any_here > 0 { 2 } else { 0 };
                    let v = match exact {
                        Some(big) => self.big_operand(value, big).0,
                        None => self.expr(value).0,
                    };
                    self.any_literal = 0;
                    self.tpl("object_entry", Ctx::new().set("key", k).set("value", v), span)
                }
                ObjEntry::Shorthand(i) => {
                    let value = self.name_value(&i.name, i.span);
                    if value == i.name {
                        self.tpl("object_shorthand", Ctx::new().set("key", &i.name), i.span)
                    } else {
                        // `{ text }` where text is a member: write the full entry
                        let k = self.tpl("object_key_ident", Ctx::new().set("key", &i.name), i.span);
                        self.tpl("object_entry", Ctx::new().set("key", k).set("value", value), i.span)
                    }
                }
                ObjEntry::Spread(e) => {
                    // `...(c ? x : y)`: Python's `**` binds tighter than its conditional
                    let v = self.expr(e);
                    let v = self.wrap(v, P_POSTFIX);
                    self.tpl("object_spread", Ctx::new().set("expr", v), span)
                }
            };
            rendered.push(text);
        }
        let joined = self.join_items(&rendered, 4);
        let key = if any_here >= 2 && self.has("object_any") { "object_any" } else { "object" };
        let text = self.tpl(key, Ctx::new().set("entries", joined.clone()), span);
        close_on_own_line(text, &joined)
    }

    /// Items of a call, list or object: on one line, or one per line when long or multi-line.
    fn join_items(&self, items: &[String], extra: usize) -> String {
        self.join_items_at(items, &[], extra)
    }

    /// `join_items` that, when it puts one item per line, marks each line with its source offset (`starts`).
    fn join_items_at(&self, items: &[String], starts: &[usize], extra: usize) -> String {
        let inline = items.join(", ");
        let multiline_item = items.iter().any(|i| i.contains('\n'));
        let too_long = inline.len() + extra > self.d.options.line_width;
        if items.is_empty() || (!multiline_item && !too_long) {
            return inline;
        }
        // a single lambda, object or list stays hugged: f((x) => {\n...\n})
        if items.len() == 1
            && (!multiline_item || items[0].starts_with(['(', '{', '[']) || items[0].starts_with("async"))
        {
            return inline;
        }
        let indent = &self.d.indent;
        let mut out = String::from("\n");
        let n = items.len();
        for (i, item) in items.iter().enumerate() {
            match starts.get(i) {
                Some(&pos) => out.push_str(&indent_lines(&mark(pos, item.clone()), indent)),
                None => out.push_str(&indent_lines(item, indent)),
            }
            if i + 1 < n || self.d.options.trailing_comma {
                out.push(',');
            }
            out.push('\n');
        }
        out
    }

    fn call(&mut self, callee: &Expr, args: &[Arg], type_args: &[Type], span: Span) -> String {
        if matches!(callee.kind, ExprKind::Super) && self.has("super_ctor") {
            let a = self.args(args, None, span, 0);
            return self.tpl("super_ctor", Ctx::new().set("args", a), span);
        }
        if self.result_builtin {
            match &callee.kind {
                ExprKind::Name(n) if (n == "Ok" || n == "Err") && self.lookup_local(n).is_none() => {
                    return self.result_literal(n == "Ok", args, span);
                }
                ExprKind::Member { object, name, .. } if self.is_result_callback(object, &name.name, args) => {
                    return self.result_method(object, &name.name, &args[0].value, span);
                }
                ExprKind::Member { object, name, .. } if name.name == "ok" || name.name == "error" => {
                    self.result_needs_await(object, Some(&name.name));
                }
                _ => {}
            }
        }
        // function shortcuts: `print` → `console.log`, `now()` → template (looked up by the name as written:
        // naming may have rewritten `awaitAll` as `await_all`)
        let shortcut = match &callee.kind {
            ExprKind::Name(n) => self.src_text(callee.span).unwrap_or_else(|| n.clone()),
            _ => String::new(),
        };
        if let ExprKind::Name(n) = &callee.kind
            && self.lookup_local(n).is_none()
            && !self.is_member(n)
            && !self.decl_names.contains_key(n)
            && self.d.function_arity.get(&shortcut).is_none_or(|&want| args.iter().filter(|a| a.name.is_none()).count() == want)
            && let Some(f) = self.d.functions.get(&shortcut).map(|e| e.value.clone())
        {
            match f {
                FunctionShortcut::Rename(to) => {
                    let a = self.args(args, None, span, to.len());
                    return self.tpl("call", Ctx::new().set("callee", to).set("args", a), span);
                }
                FunctionShortcut::Template(t) => {
                    // `args`, `arg0`...: the positional ones; `call_args`: all, a named one as the target names it
                    // (`print(line, flush = true)` → Python's `flush=True`); `shown`: the positional ones as Nuclear
                    // prints them (`shown`)
                    let mut rendered: Vec<String> = Vec::new();
                    let mut precs: Vec<u8> = Vec::new();
                    let mut all: Vec<String> = Vec::new();
                    let mut shown: Vec<String> = Vec::new();
                    let wants_shown = t.used_vars().iter().any(|v| v.name == "shown");
                    for a in args {
                        let mut full = self.expr(&a.value);
                        // an exact number and an enum are given as their text (`print(x)`: Dart and Python write a
                        // decimal and an enum another way)
                        let as_text = self.big_kind(&a.value).is_some() || self.is_enum_value(&a.value);
                        if a.name.is_none() && as_text {
                            full = (self.shown(&a.value, full), P_POSTFIX);
                        }
                        let (text, prec) = (full.0.clone(), full.1);
                        if a.name.is_none() && wants_shown {
                            shown.push(if as_text { text.clone() } else { self.shown(&a.value, full) });
                        }
                        match &a.name {
                            Some(n) => {
                                let name = self.src_name(n);
                                all.push(self.tpl("named_arg", Ctx::new().set("name", &name).set("value", &text), a.span));
                            }
                            None => {
                                all.push(text.clone());
                                rendered.push(text);
                                precs.push(prec);
                            }
                        }
                    }
                    let mut ctx = Ctx::new()
                        .set("args", rendered.join(", "))
                        .set("call_args", all.join(", "))
                        .set("shown", shown.join(", "));
                    for i in 0..rendered.len() {
                        ctx = ctx.set(&format!("arg{i}"), arg_marker(i));
                    }
                    if let Some(h) = self.d.function_helpers.get(&shortcut).cloned() {
                        self.helpers.entry(format!("fn.{shortcut}")).or_insert_with(|| h.render(&Value::Map(BTreeMap::new())));
                    }
                    return fill_args(t.render(&ctx.into_value()), &rendered, &precs);
                }
            }
        }
        // the standard library: `xs.add(x)`, `text.upper()`, `Math.sqrt(x)`, `Regex(r"\d+")`
        if let ExprKind::Member { object, name, optional: false } = &callee.kind
            && let Some(text) = self.library_access(object, name, Some(args), type_args, span)
        {
            return text;
        }
        if let ExprKind::Name(n) = &callee.kind
            && self.lookup_local(n).is_none()
            && !self.is_member(n)
            && !self.decl_names.contains_key(n)
        {
            if library::OBJECTS.contains(&n.as_str()) && library::member_of(n, "new").is_some() {
                if let Some(text) = self.library_static(n, "new", Some(args), type_args, callee.span) {
                    return text;
                }
            } else if let Some((_, fix)) = library::WRONG_FUNCTIONS.iter().find(|(w, _)| w == n)
                && !self.d.functions.contains_key(n)
            {
                self.error(codes::LIBRARY_NAME, callee.span, format!("'{n}(...)' is not Nuclear: use {fix}"));
            }
        }
        let with_site = self.call_site(callee, args, span);
        let args = with_site.as_deref().unwrap_or(args);
        let mut params = self.callee_params(callee);
        // a method of this module called without `this`: named arguments are reordered by position as for any
        // callee declared in Nuclear
        if params.is_none()
            && let ExprKind::Name(n) = &callee.kind
            && self.lookup_local(n).is_none()
            && self.is_member(n)
            && let Some(m) = self.module.as_ref().map(|m| m.name.clone())
        {
            params = self.decl_info(&m).and_then(|i| i.methods.get(n).cloned());
        }
        // a named argument to a function or a method declared in Nuclear must name one of its parameters
        let fn_name = match &callee.kind {
            ExprKind::Name(n) => Some(n),
            ExprKind::Member { name, .. } => Some(&name.name),
            _ => None,
        };
        if let (Some(ps), Some(f)) = (&params, fn_name)
            && !is_pascal(f)
        {
            for a in args {
                let Some(name) = &a.name else { continue };
                if ps.iter().any(|p| p.name.name == name.name) {
                    continue;
                }
                let names: Vec<&str> = ps.iter().map(|p| p.name.name.as_str()).collect();
                let hint = closest(&name.name, names.iter().copied())
                    .map(|c| format!("did you mean '{c}'? "))
                    .unwrap_or_default();
                let msg = format!("{f}(...) has no parameter '{}'; {hint}its parameters: {}", name.name, names.join(", "));
                self.error(codes::UNKNOWN_NAMED_ARG, name.span, msg);
            }
        }
        let construct = match &callee.kind {
            ExprKind::Name(n) => is_pascal(n) && self.lookup_local(n).is_none() && !self.d.not_constructors.contains(n),
            _ => false,
        };
        if construct && let ExprKind::Name(n) = &callee.kind {
            self.check_construct(n, args, callee.span);
        }
        // `prompt(...)` inside `write(prompt: string)` of a module with a method `prompt`: the call reaches the local
        // (the parameter), not the method it hides
        if let ExprKind::Name(n) = &callee.kind
            && self.lookup_local(n).is_some()
            && let Some(m) = self.module.as_ref().map(|m| m.name.clone())
            && self.decl_info(&m).is_some_and(|i| i.methods.contains_key(n))
            && !matches!(self.static_type(callee).map(|t| t.kind), Some(TypeKind::Func { .. }))
        {
            self.error(
                codes::DUPLICATE_DECL,
                callee.span,
                format!("'{n}' here is a local (a parameter or a variable) that hides the method '{n}' of '{m}': give the local another name"),
            );
        }
        // `inject<Undeclared>()`: a type argument names a class too
        for t in type_args {
            if let TypeKind::Named { name, args: targs } = &t.kind
                && targs.is_empty()
                && is_pascal(name)
                && !name.contains('.')
                && !self.type_params.contains(name)
                && !self.generic_names.contains(name)
            {
                self.check_construct(name, &[], t.span);
            }
        }
        // `res.text()`: the callee is a method of the target, not the library's `text` property
        self.callee_member = matches!(callee.kind, ExprKind::Member { .. });
        let c = self.expr(callee);
        self.callee_member = false;
        let mut c = self.wrap(c, P_POSTFIX);
        let mut type_names = Vec::new();
        if !type_args.is_empty() {
            let names: Vec<String> = type_args.iter().map(|t| self.ty(t)).collect();
            let as_args = match &callee.kind {
                ExprKind::Name(n) => self.d.options.type_args_as_args.applies(n),
                _ => self.d.options.type_args_as_args.applies(""),
            };
            // a generic function or module of the program takes its types as types (`Stack<int>()` is
            // `Stack[int]()`), never as values; a generic function's are inferred from its arguments
            let own_generic = matches!(&callee.kind, ExprKind::Name(n)
                if self.decl_info(n).is_some_and(|d| !d.generics.is_empty()));
            if as_args && own_generic {
                if construct {
                    c.push_str(&self.tpl("generics", Ctx::new().set("names", names.join(", ")), span));
                }
            } else if as_args {
                type_names = names;
            } else {
                c.push_str(&self.tpl("generics", Ctx::new().set("names", names.join(", ")), span));
            }
        }
        self.callee_takes_props = self.takes_props(callee);
        // the type parameters this call fixes (`uniqBy(items, (i) => i.name)`: T is Item), for its lambdas
        self.callee_bound = match (&callee.kind, &params) {
            (ExprKind::Name(n), Some(ps)) => match self.decl_info(n) {
                Some(info) if !info.generics.is_empty() => {
                    if type_args.len() == info.generics.len() {
                        info.generics.iter().cloned().zip(type_args.iter().cloned()).collect()
                    } else {
                        self.bind_generics(&info.generics, ps, args)
                    }
                }
                _ => HashMap::new(),
            },
            (ExprKind::Member { object, .. }, Some(_)) => match self.static_type(object) {
                Some(t) => match class_name(&t).and_then(|c| self.decl_info(&c)) {
                    Some(info) => class_generics(info, &t),
                    None => HashMap::new(),
                },
                None => HashMap::new(),
            },
            _ => HashMap::new(),
        };
        // a class of the project built with its fields named: an exact field is the place of its argument's literal
        if construct
            && let ExprKind::Name(n) = &callee.kind
            && let Some(info) = self.decl_info(n)
        {
            self.ctor_exact_fields =
                info.field_types.iter().filter(|(_, t)| holds_exact(t)).map(|(k, t)| (k.clone(), t.clone())).collect();
        }
        if let ExprKind::Name(n) = &callee.kind
            && let Some(info) = self.declared_by_kind(n)
        {
            self.callee_field_lambdas = info.field_types.clone();
        }
        if params.is_none() && self.has("int_to_double") {
            self.callee_doubles = self.def_doubles(callee);
        }
        let mut a = self.args(args, params.as_deref(), span, c.len());
        if !type_names.is_empty() {
            // Python: inject<Repo>() → inject(Repo)
            type_names.extend((!a.is_empty()).then(|| a.clone()));
            a = type_names.join(", ");
        }
        let key = if construct { "construct" } else { "call" };
        let ctx = Ctx::new().set("callee", c).set("args", a.clone());
        let text = match (construct, &callee.kind) {
            // `[kinds.<k>.syntax] construct`: a declaration of that kind is built its own way (a view is a function)
            (true, ExprKind::Name(n)) if self.kind_construct(n).is_some() => {
                self.kind_construct(n).unwrap().render(&ctx.into_value())
            }
            // a kind's `construct` says how *its* declarations are built, not those built inside it (a model made in
            // a view is `new Model(...)`)
            (true, _) if self.d.syntax("construct").is_some() => self.d.syntax("construct").unwrap().render(&ctx.into_value()),
            _ => self.tpl(key, ctx, span),
        };
        close_on_own_line(text, &a)
    }

    /// The parameters that take a `double` of a callee of the type definitions: `SizedBox(...)`, `EdgeInsets.all(...)`
    /// (a constructor) or a function.
    fn def_doubles(&self, callee: &Expr) -> (HashSet<String>, Vec<bool>) {
        let (class, ctor) = match &callee.kind {
            ExprKind::Name(n) => (n, ""),
            ExprKind::Member { object, name, .. } => match &object.kind {
                ExprKind::Name(n) => (n, name.name.as_str()),
                _ => return Default::default(),
            },
            _ => return Default::default(),
        };
        if self.lookup_local(class).is_some() || self.is_member(class) || self.decl_info(class).is_some() {
            return Default::default();
        }
        let Some((_, d)) = self.d.typedefs.get(class) else { return Default::default() };
        let params = match d.constructors.iter().find(|c| c.name == ctor) {
            Some(c) => &c.params,
            None if ctor.is_empty() && d.kind == "function" => &d.params,
            None => return Default::default(),
        };
        let double = |p: &&nuclear_dialect::defs::Param| matches!(p.ty.as_str(), "double" | "double?");
        let named = params.iter().filter(|p| p.named).filter(double).map(|p| p.name.clone()).collect();
        let placed = params.iter().filter(|p| !p.named).map(|p| double(&p)).collect();
        (named, placed)
    }

    /// The declaration whose kind writes the class `name` next to it (`CharactersStateBuilder` → `CharactersState`).
    fn declared_by_kind(&self, name: &str) -> Option<&DeclInfo> {
        self.decls.iter().find_map(|(decl, info)| {
            let DeclKind::Kind(k) = &info.kind else { return None };
            let kd = self.d.kinds.get(k)?;
            kd.value.declares.iter().any(|t| t.render(&Ctx::new().set("name", decl).into_value()) == name).then_some(info)
        })
    }

    /// The `construct` template of the kind of the declaration `name`, when its dialect gives one.
    fn kind_construct(&self, name: &str) -> Option<Template> {
        if let Some(DeclKind::Kind(k)) = self.decl_info(name).map(|i| &i.kind) {
            return self.d.kinds.get(k)?.value.syntax.get("construct").cloned();
        }
        // a class a kind's template writes next to a declaration (`CharactersStateBuilder`) is built as that kind says
        self.decls.iter().find_map(|(decl, info)| {
            let DeclKind::Kind(k) = &info.kind else { return None };
            let kd = self.d.kinds.get(k)?;
            let construct = kd.value.syntax.get("construct")?;
            kd.value
                .declares
                .iter()
                .any(|t| t.render(&Ctx::new().set("name", decl).into_value()) == name)
                .then(|| construct.clone())
        })
    }

    /// `[call_site]`: `Log.d(...)` also receives where it is written, as a named text argument.
    fn call_site(&self, callee: &Expr, args: &[Arg], span: Span) -> Option<Vec<Arg>> {
        let ExprKind::Member { object, .. } = &callee.kind else { return None };
        let ExprKind::Name(m) = &object.kind else { return None };
        let (arg, text) = self.d.call_site.get(m)?;
        if self.lookup_local(m).is_some()
            || self.is_member(m)
            || self.decl_names.contains_key(m)
            || args.iter().any(|a| a.name.as_ref().is_some_and(|n| &n.name == arg))
        {
            return None;
        }
        let line = self.line_starts.partition_point(|&s| s <= span.start);
        let ctx = Ctx::new()
            .set("path", &self.file_path)
            .set("line", line.to_string())
            .set("component", self.component())
            .set("kind", &self.kind_name)
            .set("module", &self.owner)
            .set("method", self.fn_names.last().cloned().unwrap_or_default());
        let value = Expr { span, kind: ExprKind::Str(vec![StrPiece::Text(text.render(&ctx.into_value()))]) };
        let mut out = args.to_vec();
        out.push(Arg { span, name: Some(Ident { name: arg.clone(), span }), value, spread: false, ty: None });
        Some(out)
    }

    /// Arguments. Named arguments to a callee declared in Nuclear are reordered by position; to an
    /// external callee they become one object or native named arguments (options.named_args).
    /// `callee_len` counts toward the line width (plus a margin for the indentation).
    fn args(&mut self, args: &[Arg], params: Option<&[Param]>, span: Span, callee_len: usize) -> String {
        let has_named = args.iter().any(|a| a.name.is_some());
        let bound = std::mem::take(&mut self.callee_bound);
        let props = std::mem::take(&mut self.callee_takes_props);
        let exact_fields = std::mem::take(&mut self.ctor_exact_fields);
        let field_lambdas = std::mem::take(&mut self.callee_field_lambdas);
        let doubles = std::mem::take(&mut self.callee_doubles);
        let double = named_type("double", Vec::new(), span);
        let ordered: Option<Vec<Arg>> = match (has_named, params) {
            (true, Some(ps)) => reorder(args, ps, self.d.options.named_args_native, props),
            _ => None,
        };
        let args = ordered.as_deref().unwrap_or(args);
        let mut rendered = Vec::new();
        let mut starts = Vec::new(); // source offset of each rendered argument
        let mut object_entries = Vec::new();
        for (i, a) in args.iter().enumerate() {
            // an argument for a parameter typed Result is passed as it is
            let param = params.and_then(|ps| match &a.name {
                Some(n) => ps.iter().find(|p| p.name.name == n.name),
                None => ps.get(i),
            });
            let field = if param.is_none() { a.name.as_ref().and_then(|n| exact_fields.get(&n.name)) } else { None };
            if param.and_then(|p| p.ty.as_ref()).is_some_and(|t| self.result_type(t).is_some()) {
                self.keep_next = true;
            }
            if a.spread {
                let v = self.expr(&a.value);
                let v = self.wrap(v, P_POSTFIX);
                rendered.push(self.tpl("spread_arg", Ctx::new().set("expr", v), a.span));
                starts.push(a.span.start);
                continue;
            }
            // `children = [...]` of a UI library: each item keeps its place (`[options] slot_lists`)
            let slot = a.name.as_ref().is_some_and(|n| self.d.options.slot_lists.contains(&n.name))
                && matches!(a.value.kind, ExprKind::List(_));
            self.slot_list = slot;
            // a lambda given for a parameter of a function type takes its parameters' types from it
            if matches!(a.value.kind, ExprKind::Lambda(_))
                && let Some(Type { kind: TypeKind::Func { params: wanted, ret }, .. }) = param.and_then(|p| p.ty.as_ref())
            {
                self.lambda_hints = wanted.iter().filter_map(|w| w.ty.as_ref().map(|t| subst_type(t, &bound))).collect();
                self.lambda_ret = Some(subst_type(ret, &bound));
            } else if param.is_none()
                && matches!(a.value.kind, ExprKind::Lambda(_))
                && let Some(t) = a.name.as_ref().and_then(|n| field_lambdas.get(&n.name))
            {
                self.lambda_hints = vec![t.clone()];
            }
            if matches!(a.value.kind, ExprKind::List(_))
                && let Some(Type { kind: TypeKind::List(item), .. }) = param.and_then(|p| p.ty.as_ref())
                && let TypeKind::Func { params: wanted, .. } = &item.kind
            {
                self.item_hints = wanted.iter().filter_map(|w| w.ty.as_ref().map(|t| subst_type(t, &bound))).collect();
            }
            let def_double = param.is_none()
                && match &a.name {
                    Some(n) => doubles.0.contains(&n.name),
                    None => doubles.1.get(args[..i].iter().filter(|x| x.name.is_none()).count()).copied().unwrap_or(false),
                };
            let want = param.and_then(|p| p.ty.as_ref()).or(field).or(def_double.then_some(&double));
            if let Some(t) = want {
                self.check_big_value(t, &a.value);
            }
            let v = self.expr_as(&a.value, want);
            self.lambda_hints.clear();
            self.lambda_ret = None;
            self.item_hints.clear();
            self.slot_list = false;
            match &a.name {
                None => {
                    rendered.push(v);
                    starts.push(a.span.start);
                }
                Some(n) if self.d.options.named_args_native => {
                    // a parameter of a Nuclear callee is renamed in its signature as a local is (`declare_param`)
                    let name = if param.is_some() { self.escape_value(&n.name) } else { n.name.clone() };
                    rendered.push(self.tpl("named_arg", Ctx::new().set("name", &name).set("value", v), a.span));
                    starts.push(a.span.start);
                }
                Some(n) => {
                    let k = self.tpl("object_key_ident", Ctx::new().set("key", &n.name), n.span);
                    object_entries.push(self.tpl("object_entry", Ctx::new().set("key", k).set("value", v), a.span));
                }
            }
        }
        if !object_entries.is_empty() {
            let joined = self.join_items(&object_entries, 4);
            let text = self.tpl("object", Ctx::new().set("entries", joined.clone()), span);
            rendered.push(close_on_own_line(text, &joined));
            starts.push(span.start);
        }
        self.join_items_at(&rendered, &starts, callee_len + 2 + 8)
    }

    fn lambda(&mut self, l: &Lambda) -> String {
        // a lambda waits on its own and runs later: what its outer function knew does not reach it
        let saved_gap = self.gap.take();
        let saved_proven = std::mem::take(&mut self.proven_locals);
        let is_async = analysis::lambda_awaits(l);
        let result_callback = std::mem::take(&mut self.next_lambda_result);
        let mut ctx = self.fn_ctx_for(l.ret.as_ref(), result_callback);
        // `sumBy(items, (i) => i.count)`: what the parameter asks for, when the lambda does not write its type
        let wanted_ret = self.lambda_ret.take();
        if l.ret.is_none() {
            ctx.num_ret = wanted_ret.filter(wants_double);
        }
        self.fn_ctx.push(ctx);
        let saved_pending = std::mem::take(&mut self.pending);
        let saved_blocked = std::mem::take(&mut self.hoist_blocked);
        // the names of the loops around it, found before its own frame hides them
        let loops = std::mem::take(&mut self.loop_names);
        let bound = self.loop_captures(l, &loops);
        self.frames.push(Frame::default());
        let hints = std::mem::take(&mut self.lambda_hints);
        // a lambda of a list of functions writes its parameters' types: the target cannot infer them there (Dart)
        let typed: Vec<Param> = if std::mem::take(&mut self.typed_hints) {
            let with = |(i, p): (usize, &Param)| Param { ty: p.ty.clone().or_else(|| hints.get(i).cloned()), ..p.clone() };
            l.params.iter().enumerate().map(with).collect()
        } else {
            Vec::new()
        };
        self.body_of_params = Some(l.span);
        let saved_inits = std::mem::take(&mut self.default_inits);
        let mut params = self.params(if typed.is_empty() { &l.params } else { &typed }, false, l.span);
        // the lists and maps its parameters start with, made by its own body
        let inits = std::mem::replace(&mut self.default_inits, saved_inits);
        // an untyped parameter of a library callback has the receiver's element type (`xs.map((x) => x.upper())`)
        for (i, p) in l.params.iter().enumerate() {
            if p.ty.is_none()
                && let Some(h) = hints.get(i)
                && let Some(f) = self.frames.last_mut()
            {
                f.types.insert(p.name.name.clone(), h.clone());
            }
        }
        // a target whose lambda writes only names (Python) writes each default with them: `lambda a, b=2: a + b`
        let mut names = Vec::new();
        for p in &l.params {
            let name = self.escape_value(&p.name.name);
            let value = match &p.default {
                Some(d) if self.has("lambda_default") => {
                    // a list or a map is made by the body (`default_init`): the parameter comes without it
                    let made = matches!(d.kind, ExprKind::List(_) | ExprKind::Object(_)) && self.has("default_init");
                    Some(if made { Expr { span: d.span, kind: ExprKind::Null } } else { d.clone() })
                }
                None if p.optional && self.has("lambda_default") => Some(Expr { span: p.span, kind: ExprKind::Null }),
                _ => None,
            };
            names.push(match value {
                Some(d) => {
                    let value = self.expr_as(&d, p.ty.as_ref());
                    self.tpl("lambda_default", Ctx::new().set("name", name).set("value", value), p.span)
                }
                None => name,
            });
        }
        self.lambda_names = names.join(", ");
        // `fns.add(() => i)` in a loop: each lambda keeps the value of its own turn (`lambda i=i: i`)
        for (out, ty) in &bound {
            let typed = self.tpl("bound_param", Ctx::new().set("name", out).opt("type", ty.clone()), l.span);
            let named = self.tpl("bound_param", Ctx::new().set("name", out), l.span);
            for (list, item) in [(&mut params, typed), (&mut self.lambda_names, named)] {
                if !list.is_empty() {
                    list.push_str(", ");
                }
                list.push_str(&item);
            }
        }
        // a lambda inside the body sets its own names: this one's are put back before it is written
        let names = self.lambda_names.clone();
        let text = match &l.body {
            LambdaBody::Expr(e) => {
                self.pending.extend(inits);
                let x = self.tail_expr(e, &Tail::Return);
                self.lambda_names = names;
                self.expr_lambda(params, x, is_async, e.span, l.span)
            }
            LambdaBody::Block(b) => {
                let returns = l.ret.as_ref().is_none_or(|t| !is_void(t));
                // a block with one expression is written as an expression lambda
                if let [Stmt::Expr(e)] = b.stmts.as_slice()
                    && !matches!(e.kind, ExprKind::Lambda(_))
                {
                    self.pending.extend(inits);
                    let x = if returns { self.tail_expr(e, &Tail::Return) } else { self.expr(e).0 };
                    self.lambda_names = names;
                    self.expr_lambda(params, x, is_async, e.span, l.span)
                } else {
                    // a lambda's body runs later: what it uses is imported in the block that makes it
                    let marking = std::mem::replace(&mut self.lazy.marking, false);
                    self.closures.push(Closure { base: self.frames.len() - 1, ..Closure::default() });
                    let mut body = self.body(&b.stmts, returns);
                    // Python: `nonlocal count` before a block lambda assigns a variable of the function around it
                    let closure = self.closures.pop().unwrap_or_default();
                    for (key, names) in [("global_decl", closure.globals), ("nonlocal_decl", closure.outer)] {
                        if !names.is_empty() && self.has(key) {
                            let line = self.tpl(key, Ctx::new().set("names", names.join(", ")), l.span);
                            body = format!("{line}\n{body}");
                        }
                    }
                    if !inits.is_empty() {
                        body = format!("{}\n{body}", inits.join("\n"));
                    }
                    self.lazy.marking = marking;
                    self.lambda_names = names;
                    self.block_lambda(params, body, is_async, l.span)
                }
            }
        };
        self.frames.pop();
        self.loop_names = loops;
        self.pending = saved_pending;
        self.pending.append(&mut self.hoisted);
        self.hoist_blocked = saved_blocked;
        self.fn_ctx.pop();
        self.gap = saved_gap;
        self.proven_locals = saved_proven;
        text
    }

    /// The names of the loops around a lambda that it reads, as the target names them, with their types: only for a
    /// target that binds a closure late (`bound_param`).
    fn loop_captures(&mut self, l: &Lambda, loops: &[HashSet<String>]) -> Vec<(String, Option<String>)> {
        if loops.is_empty() || !self.has("bound_param") {
            return Vec::new();
        }
        let own: HashSet<&str> = l.params.iter().map(|p| p.name.name.as_str()).collect();
        let mut read: Vec<String> = Vec::new();
        let mut visit = |e: &Expr| {
            if let ExprKind::Name(n) = &e.kind
                && !own.contains(n.as_str())
                && loops.iter().any(|names| names.contains(n))
                && !read.contains(n)
            {
                read.push(n.clone());
            }
        };
        match &l.body {
            LambdaBody::Expr(e) => analysis::walk_expr(e, &mut visit),
            LambdaBody::Block(b) => b.stmts.iter().for_each(|s| analysis::walk_stmt_exprs(s, &mut visit)),
        }
        let mut out = Vec::new();
        for n in read {
            if let Some(name) = self.lookup_local(&n) {
                let ty = self.var_type(&n).map(|t| self.ty(&t));
                out.push((name, ty));
            }
        }
        out
    }

    /// A lambda with a block. A target whose lambdas are one expression (`options.hoist_block_lambdas`) gets
    /// a local function declared before the statement, and the lambda is its name.
    fn block_lambda(&mut self, params: String, body: String, is_async: bool, span: Span) -> String {
        if !self.d.options.hoist_block_lambdas || !self.has("local_function") {
            let ctx = Ctx::new().set("params", params).set("names", &self.lambda_names).set("body", body);
            return self.tpl("lambda", ctx.flag("async", is_async), span);
        }
        self.lambda_count += 1;
        let name = format!("_fn{}", self.lambda_count);
        let ctx = Ctx::new().set("name", &name).set("params", params).set("body", body).flag("async", is_async);
        let def = self.tpl("local_function", ctx, span);
        self.hoisted.push(def);
        name
    }

    /// A module or file path with the target's separator (`options.module_separator`).
    fn sep(&self, p: &str) -> String {
        p.replace('/', &self.d.options.module_separator)
    }

    /// A lambda whose body is one expression; with pending lines (unwrapped Results) it needs a block.
    fn expr_lambda(&mut self, params: String, x: String, is_async: bool, x_span: Span, span: Span) -> String {
        if self.pending.is_empty() {
            let ctx = Ctx::new().set("params", params).set("names", &self.lambda_names).set("expr", x);
            return self.tpl("lambda_expr", ctx.flag("async", is_async), span);
        }
        let mut lines = std::mem::take(&mut self.pending);
        lines.push(self.tpl("return", Ctx::new().set("value", x), x_span));
        self.block_lambda(params, lines.join("\n"), is_async, span)
    }

    /// `if` used as a value: a chain of ternaries.
    fn if_value(&mut self, i: &If) -> (String, u8) {
        let Some(otherwise) = &i.otherwise else {
            self.error(codes::BRANCHING_VALUE, i.span, "an if used as a value needs an else branch");
            return (String::new(), P_PRIMARY);
        };
        i.branches.iter().for_each(|(c, _)| self.check_boolean(c));
        let mut arms: Vec<(Option<Expr>, &Block)> = i.branches.iter().map(|(c, b)| (Some(c.clone()), b)).collect();
        arms.push((None, otherwise));
        self.ternary_chain(&arms, i.span)
    }

    fn match_value(&mut self, m: &Match) -> (String, u8) {
        if let Some(arms) = self.result_arms(m) {
            return self.result_match_value(m, arms);
        }
        let mut arms_owned: Vec<(Option<Expr>, Block)> = Vec::new();
        for arm in &m.arms {
            let cond = self.arm_condition(&m.subject, &arm.patterns);
            let block = match &arm.body {
                ArmBody::Block(b) => b.clone(),
                ArmBody::Expr(e) => Block { span: e.span, stmts: vec![Stmt::Expr(e.clone())] },
            };
            let wildcard = cond.is_none();
            arms_owned.push((cond, block));
            if wildcard {
                break;
            }
        }
        // every item of an enum named: the last arm is the other case
        if self.names_every_item(m) {
            arms_owned.last_mut().unwrap().0 = None;
        }
        if arms_owned.last().is_none_or(|(c, _)| c.is_some()) {
            self.error(codes::BRANCHING_VALUE, m.span, "a match used as a value needs a '_ ->' arm");
            return (String::new(), P_PRIMARY);
        }
        let arms: Vec<(Option<Expr>, &Block)> = arms_owned.iter().map(|(c, b)| (c.clone(), b)).collect();
        self.ternary_chain(&arms, m.span)
    }

    fn ternary_chain(&mut self, arms: &[(Option<Expr>, &Block)], span: Span) -> (String, u8) {
        let mut values = Vec::new();
        // the branches (and every condition but the first) may not run
        self.hoist_blocked += 1;
        for (cond, b) in arms {
            match b.stmts.as_slice() {
                [Stmt::Expr(e)] => {
                    let is = self.narrowing(cond.as_ref());
                    values.push(self.narrowed(is, |s| s.expr(e)))
                }
                _ => {
                    self.error(
                        codes::BRANCHING_VALUE,
                        b.span,
                        "when if/match is used as a value, each branch must be a single expression",
                    );
                    self.hoist_blocked -= 1;
                    return (String::new(), P_PRIMARY);
                }
            }
        }
        // build from the end: c1 ? v1 : (c2 ? v2 : v3)
        let mut acc = values.pop().unwrap();
        let n = arms.len() - 1;
        for (i, ((cond, _), v)) in arms[..n].iter().zip(values).enumerate().rev() {
            self.hoist_blocked -= u32::from(i == 0);
            let c = self.expr(cond.as_ref().unwrap());
            self.hoist_blocked += u32::from(i == 0);
            let c = self.wrap(c, P_TERNARY + 1);
            // a conditional value of an arm keeps its parentheses: in Python's `t if c else o` it would join `o`
            let t = self.wrap(v, P_TERNARY + 1);
            let o = self.wrap(acc, P_TERNARY);
            acc = (self.tpl("ternary", Ctx::new().set("cond", c).set("then", t).set("else", o), span), P_TERNARY);
        }
        self.hoist_blocked -= 1;
        acc
    }

    // ---------- types ----------

    fn ty(&mut self, t: &Type) -> String {
        match &t.kind {
            TypeKind::Named { name, args } => {
                if self.result_type(t).is_some() {
                    self.uses_result = true;
                }
                let root = name.split('.').next().unwrap_or(name);
                // `owner: Ownr`: a type written in the file names a class as a construction does (N0220); a type
                // the type definitions give (`Result<AppError, T>` of a runtime's method) is not the file's
                if !self.in_cast
                    && self.source.get(t.span.start..t.span.start + name.len()) == Some(name.as_str())
                    && !name.contains('.')
                    && !self.type_params.contains(name)
                    && !self.generic_names.contains(name)
                    && !self.diags.iter().any(|d| d.span == t.span && d.code.id == codes::UNKNOWN_CONSTRUCTOR.id)
                {
                    self.check_type_name(name, t.span);
                }
                // a type parameter (`A` of `Pair<A, B>`) is never a class to import (`re.A` in Python)
                let type_param = self.type_params.iter().any(|p| p == root) || self.generic_names.contains(root);
                if !self.decl_names.contains_key(root) && !self.imported.contains(root) && !type_param {
                    self.check_plugin_name(root, t.span);
                    // a type the dialect writes with another class name (`Page` → `PageOf`) is imported by that name
                    let renamed = self.d.types.get(root).map(|e| e.value.render(&Value::Map(BTreeMap::new())));
                    match renamed.filter(|r| is_pascal(r) && r.chars().all(|c| c.is_ascii_alphanumeric())) {
                        Some(r) => self.refs.insert(r),
                        None => self.refs.insert(root.to_string()),
                    };
                }
                // a set compares its elements as objects in some targets: an exact decimal is not one of its elements
                if name == "Set" && args.iter().any(|a| matches!(&a.kind, TypeKind::Named { name, .. } if name == "bigdouble")) {
                    self.error(codes::BIG_UNSUPPORTED, t.span, "a Set of bigdouble is not in the standard library yet: use a list, or a map keyed by toString()");
                }
                // an exact number's runtime (the helper of its literal: TypeScript's decimal) goes with its type
                if (name == "bigint" || name == "bigdouble")
                    && let Some(h) = self.d.syntax_helpers.get(&format!("{name}_literal"))
                {
                    let key = format!("syntax.{name}_literal");
                    self.helpers.entry(key).or_insert_with(|| h.render(&Value::Map(BTreeMap::new())));
                }
                // a declaration of the project keeps its name over the dialect's (`Page` of an app is not `PageOf`)
                let mapped = if self.decl_names.contains_key(root) { None } else { self.d.types.get(name.as_str()) };
                let base = match mapped {
                    Some(e) => e.value.render(&Value::Map(BTreeMap::new())),
                    None => name.clone(),
                };
                if args.is_empty() {
                    return base;
                }
                let rendered: Vec<String> = args.iter().map(|a| self.ty(a)).collect();
                self.type_tpl("generic", Ctx::new().set("name", base).set("args", rendered.join(", ")), t.span)
                    .unwrap_or_default()
            }
            TypeKind::List(item) => {
                let i = self.ty(item);
                // `item_group`: the element in parentheses when it is several types, for a list written after its
                // element (TypeScript's `(number | null)[]`); `List<int?>` and `list[int | None]` take it as it is
                let group = if matches!(item.kind, TypeKind::Union(_) | TypeKind::Func { .. } | TypeKind::Nullable(_)) {
                    format!("({i})")
                } else {
                    i.clone()
                };
                self.type_tpl("list", Ctx::new().set("item", i).set("item_group", group), t.span).unwrap_or_default()
            }
            TypeKind::Map(k, v) => {
                let k = self.ty(k);
                let v = self.ty(v);
                self.type_tpl("map", Ctx::new().set("key", k).set("value", v), t.span).unwrap_or_default()
            }
            TypeKind::Nullable(inner) => {
                let i = self.ty(inner);
                self.type_tpl("nullable", Ctx::new().set("type", i), t.span).unwrap_or_default()
            }
            TypeKind::Union(list) => {
                let mut rendered: Vec<String> = Vec::new();
                for x in list {
                    let r = self.ty(x);
                    if !rendered.contains(&r) {
                        rendered.push(r);
                    }
                }
                if rendered.len() == 1 {
                    return rendered.pop().unwrap();
                }
                let values = Value::List(rendered.into_iter().map(Value::Str).collect());
                self.type_tpl("union", Ctx::new().value("types", values), t.span).unwrap_or_default()
            }
            TypeKind::StrLit(s) => {
                self.type_tpl("string_literal", Ctx::new().set("value", s), t.span).unwrap_or_default()
            }
            TypeKind::NumLit(n) => {
                self.type_tpl("number_literal", Ctx::new().set("value", n), t.span).unwrap_or_default()
            }
            TypeKind::Func { params, ret } => {
                // `(int) => void`: in a function type a parameter without a type is the type (`arg0: int`)
                let params: Vec<Param> = params
                    .iter()
                    .enumerate()
                    .map(|(i, p)| match &p.ty {
                        Some(_) => p.clone(),
                        None => Param {
                            name: Ident { name: format!("arg{i}"), span: p.name.span },
                            ty: Some(named_type(&p.name.name, Vec::new(), p.name.span)),
                            ..p.clone()
                        },
                    })
                    .collect();
                let params = &params;
                self.frames.push(Frame::default());
                let p = self.params(params, false, t.span);
                self.frames.pop();
                let r = self.ty(ret);
                let any = self.d.types.get("any").map(|t| t.value.render(&Ctx::new().into_value())).unwrap_or_default();
                let types: Vec<String> =
                    params.iter().map(|p| p.ty.as_ref().map_or_else(|| any.clone(), |t| self.ty(t))).collect();
                let ctx = Ctx::new().set("params", p).set("types", types.join(", ")).set("ret", r);
                self.type_tpl("function", ctx, t.span).unwrap_or_default()
            }
        }
    }
}

/// Some(true) when every branch is true, Some(false) when every branch is false, None when mixed.
fn combine(all: Vec<Option<bool>>) -> Option<bool> {
    if all.iter().all(|x| *x == Some(true)) {
        Some(true)
    } else if all.iter().all(|x| *x == Some(false)) {
        Some(false)
    } else {
        None
    }
}

/// Named arguments → positions, using the callee's parameters. `None` when it cannot be done.
/// `props`: the callee is a kind whose named parameters are one object (React props); a function or a module whose
/// parameters are written `{ }` takes them by position where the target has no named arguments (TypeScript).
fn reorder(args: &[Arg], params: &[Param], native: bool, props: bool) -> Option<Vec<Arg>> {
    let positional: Vec<&Arg> = args.iter().filter(|a| a.name.is_none() && !a.spread).collect();
    if args.iter().any(|a| a.spread) || positional.len() > params.len() {
        return None;
    }
    // a kind with named parameters in a dialect whose named arguments are one object (React props): as written
    if !native && props && params.iter().any(|p| p.named) {
        return None;
    }
    let mut named: HashMap<&str, &Arg> =
        args.iter().filter_map(|a| a.name.as_ref().map(|n| (n.name.as_str(), a))).collect();
    let mut out: Vec<Arg> = positional.iter().map(|a| (*a).clone()).collect();
    let mut keep_named: Vec<Arg> = Vec::new();
    let last_needed = params
        .iter()
        .enumerate()
        .filter(|(_, p)| named.contains_key(p.name.name.as_str()) && !(native && p.named))
        .map(|(i, _)| i)
        .max();
    for (i, p) in params.iter().enumerate().skip(positional.len()) {
        if native && p.named {
            if let Some(a) = named.remove(p.name.name.as_str()) {
                keep_named.push(a.clone());
            }
            continue;
        }
        if last_needed.is_none_or(|l| i > l) {
            break;
        }
        match named.remove(p.name.name.as_str()) {
            Some(a) => out.push(Arg { name: None, ..a.clone() }),
            None => {
                let default = p
                    .default
                    .clone()
                    .or_else(|| p.optional.then(|| Expr { span: Span::default(), kind: ExprKind::Null }))?;
                out.push(Arg { span: Span::default(), name: None, value: default, spread: false, ty: None });
            }
        }
    }
    if !named.is_empty() {
        return None; // a name that is not a parameter: leave the call as written
    }
    out.extend(keep_named);
    Some(out)
}

/// Comment lines above a piece of code.
// Line map (output line → source line, for debuggers): the code of each statement, member and declaration starts
// with `MARK <source offset> END`; `file` removes the marks once the output is laid out.
/// The marker lines around a block of a function body while lazy imports are placed (`{LAZY_OPEN}3{LAZY_CLOSE}`
/// opens block 3, `{LAZY_OPEN}/3{LAZY_CLOSE}` closes it).
const LAZY_OPEN: char = '\u{E020}';
const LAZY_CLOSE: char = '\u{E021}';

/// What lazy imports need while a file is written.
#[derive(Default)]
struct Lazy {
    on: bool,
    /// Inside a function body (not a lambda's): its blocks are marked.
    marking: bool,
    /// Each marked block's parent block (None: a function body).
    blocks: Vec<Option<usize>>,
    open: Vec<usize>,
    /// The names each function body (its outermost block) declares as locals or parameters (a lambda's included).
    locals: HashMap<usize, HashSet<String>>,
    /// The parameters of the function being written, before its body opens.
    params: Vec<String>,
    /// The blocks that are the body of a loop, and whether the next block is one.
    loops: HashSet<usize>,
    loop_next: bool,
    /// The import lines a block can take: the line, its module when it imports names (`from m import a, b`), and the
    /// names it binds.
    lines: Vec<(String, Option<String>, Vec<String>)>,
}

/// A marker line of lazy imports: its block and whether it closes it.
fn lazy_marker(line: &str) -> Option<(usize, bool)> {
    let inner = line.trim().strip_prefix(LAZY_OPEN)?.strip_suffix(LAZY_CLOSE)?;
    match inner.strip_prefix('/') {
        Some(id) => id.parse().ok().map(|i| (i, true)),
        None => inner.parse().ok().map(|i| (i, false)),
    }
}

const MARK: char = '\u{E000}';
const END: char = '\u{E001}';

fn mark(pos: usize, code: String) -> String {
    format!("{MARK}{pos}{END}{code}")
}

/// The code without marks and, for every output line that has one (1-based), the source offset of its first.
fn unmark(code: &str) -> (String, Vec<(u32, usize)>) {
    let mut out = String::with_capacity(code.len());
    let mut marks = Vec::new();
    for (i, line) in code.split_inclusive('\n').enumerate() {
        let mut rest = line;
        let mut first = true;
        while let Some(at) = rest.find(MARK) {
            out.push_str(&rest[..at]);
            let after = &rest[at + MARK.len_utf8()..];
            let end = after.find(END).unwrap_or(0);
            if first && let Ok(pos) = after[..end].parse() {
                marks.push((i as u32 + 1, pos));
                first = false;
            }
            rest = &after[end + END.len_utf8()..];
        }
        out.push_str(rest);
    }
    (out, marks)
}

fn attach(comments: String, code: String) -> String {
    if comments.is_empty() { code } else { format!("{comments}\n{code}") }
}

/// When items were split one per line, the closing bracket goes alone at the start of the last line.
fn close_on_own_line(text: String, items: &str) -> String {
    if !items.starts_with('\n') {
        return text;
    }
    match text.rfind('\n') {
        Some(p) => format!("{}{}", &text[..=p], text[p + 1..].trim_start()),
        None => text,
    }
}

/// Final cleanup: no trailing spaces, at most `gap` blank lines in a row (options.toplevel_gap), one final newline.
fn tidy(s: &str, gap: usize) -> String {
    let mut out = String::new();
    let mut blank = 0;
    for line in s.lines() {
        let l = line.trim_end();
        if l.is_empty() {
            blank += 1;
            if blank > gap {
                continue;
            }
        } else {
            blank = 0;
        }
        out.push_str(l);
        out.push('\n');
    }
    let trimmed = out.trim_matches('\n');
    format!("{trimmed}\n")
}

/// `name` or `_name`, without `$` (a plain identifier in the target).
fn is_plain_name(s: &str) -> bool {
    let mut c = s.chars();
    c.next().is_some_and(|f| f.is_alphabetic() || f == '_') && c.all(|x| x.is_alphanumeric() || x == '_')
}

/// Every branch of the if is a single expression (it can be written as a ternary).
fn single_expr_if(i: &If) -> bool {
    let one = |b: &Block| matches!(b.stmts.as_slice(), [Stmt::Expr(e)] if single_value(e));
    i.branches.iter().all(|(_, b)| one(b)) && i.otherwise.as_ref().is_none_or(one)
}

fn single_expr_match(m: &Match) -> bool {
    m.arms.iter().all(|arm| match &arm.body {
        ArmBody::Expr(e) => single_value(e),
        ArmBody::Block(b) => matches!(b.stmts.as_slice(), [Stmt::Expr(e)] if single_value(e)),
    })
}

/// What a branch of a value gives: `Ok(Some(value))`, `Ok(None)` when it throws (it gives no value), `Err` when it
/// ends otherwise.
fn block_value(b: &Block) -> Result<Option<&Expr>, ()> {
    match b.stmts.last() {
        Some(Stmt::Expr(x)) => Ok(Some(x)),
        Some(Stmt::Throw { .. }) => Ok(None),
        _ => Err(()),
    }
}

/// A type written as text with no spans, to tell whether two branches give the same one; `None` for a type it does
/// not compare.
fn type_key(t: &Type) -> Option<String> {
    Some(match &t.kind {
        TypeKind::Named { name, args } => {
            let args: Option<Vec<String>> = args.iter().map(type_key).collect();
            format!("{name}<{}>", args?.join(","))
        }
        TypeKind::List(x) => format!("{}[]", type_key(x)?),
        TypeKind::Map(k, v) => format!("<{},{}>", type_key(k)?, type_key(v)?),
        TypeKind::Nullable(x) => format!("{}?", type_key(x)?),
        _ => return None,
    })
}

/// An if or a match written as a value, as the statement the block form parses to.
fn value_stmt(e: &Expr) -> Stmt {
    match &e.kind {
        ExprKind::If(i) => Stmt::If((**i).clone()),
        ExprKind::Match(m) => Stmt::Match((**m).clone()),
        _ => Stmt::Expr(e.clone()),
    }
}

/// A value that is one expression: an if or a match inside it only when each of its branches is one too (a nested
/// match with a `throw` arm makes the whole value statements).
fn single_value(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::If(i) => single_expr_if(i),
        ExprKind::Match(m) => single_expr_match(m),
        _ => true,
    }
}

/// The words of generated code that are code: not the comments, and of a string literal only its
/// interpolations (`${expr}`, `$name`). Imports are decided with them, so a name in a comment or in a
/// text does not import its file.
pub(crate) fn code_words(code: &str) -> HashSet<String> {
    code_word_list(code).into_iter().collect()
}

/// Every word of `code_words`, once per time it is written.
fn code_word_list(code: &str) -> Vec<String> {
    code_text(code)
        .split(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// The code without its comments and the text of its strings (their interpolations stay).
fn code_text(code: &str) -> String {
    let c: Vec<char> = code.chars().collect();
    let mut kept = String::with_capacity(code.len());
    // None = code (with its depth of `{`), Some(quote) = inside a string
    let mut stack: Vec<(Option<char>, usize)> = vec![(None, 0)];
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        let next = c.get(i + 1).copied();
        match stack.last().copied().unwrap_or((None, 0)) {
            (None, depth) => {
                if ch == '/' && next == Some('/') {
                    while i < c.len() && c[i] != '\n' {
                        i += 1;
                    }
                    continue;
                }
                if ch == '/' && next == Some('*') {
                    i += 2;
                    while i < c.len() && !(c[i] == '*' && c.get(i + 1) == Some(&'/')) {
                        i += 1;
                    }
                    i += 2;
                    continue;
                }
                // `# text` (Python comment)
                if ch == '#' && next == Some(' ') {
                    while i < c.len() && c[i] != '\n' {
                        i += 1;
                    }
                    continue;
                }
                match ch {
                    // an f-string (Python) interpolates with `{`: marked with 1
                    '\'' | '"' | '`' => {
                        let f = i > 0 && c[i - 1] == 'f' && (i < 2 || !(c[i - 2].is_alphanumeric() || c[i - 2] == '_'));
                        // a triple quote (a Python docstring) holds single quotes of its own: marked with 2
                        let triple = next == Some(ch) && c.get(i + 2) == Some(&ch);
                        if triple {
                            i += 2;
                        }
                        stack.push((Some(ch), usize::from(f) | if triple { 2 } else { 0 }))
                    }
                    '{' => {
                        if let Some(top) = stack.last_mut() {
                            top.1 += 1;
                        }
                    }
                    '}' if depth == 0 && stack.len() > 1 => {
                        stack.pop();
                    }
                    '}' => {
                        if let Some(top) = stack.last_mut() {
                            top.1 = top.1.saturating_sub(1);
                        }
                    }
                    _ => {
                        kept.push(ch);
                        i += 1;
                        continue;
                    }
                }
                kept.push(' ');
            }
            (Some(q), marks) => {
                let fstring = marks & 1 == 1;
                let triple = marks & 2 == 2;
                if ch == '\\' {
                    i += 2;
                    continue;
                }
                if fstring && ch == '{' && next == Some('{') {
                    i += 2;
                    continue;
                }
                if fstring && ch == '{' {
                    stack.push((None, 0));
                } else if ch == q && triple {
                    if next == Some(q) && c.get(i + 2) == Some(&q) {
                        stack.pop();
                        i += 2;
                    }
                } else if ch == q {
                    stack.pop();
                } else if ch == '$' && next == Some('{') {
                    stack.push((None, 0));
                    i += 1;
                } else if ch == '$' {
                    kept.push(' ');
                    while c.get(i + 1).is_some_and(|n| n.is_alphanumeric() || *n == '_') {
                        i += 1;
                        kept.push(c[i]);
                    }
                }
                kept.push(' ');
            }
        }
        i += 1;
    }
    kept
}

/// A call of a library object (`Math.min(3, 9)`): its type is the one of its arguments in the targets.
fn is_library_call(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Call { callee, .. }
        if matches!(&callee.kind, ExprKind::Member { object, .. }
            if matches!(&object.kind, ExprKind::Name(n) if library::OBJECTS.contains(&n.as_str()))))
}

/// The receiver of a link of a chain (`a.b`, `a.m()`, `a[i]`, `a!`), or None at its start.
fn chain_object(e: &Expr) -> Option<&Expr> {
    match &e.kind {
        ExprKind::Member { object, .. } | ExprKind::Index { object, .. } => Some(object),
        ExprKind::Call { callee, .. } => Some(callee),
        ExprKind::NonNull(x) => Some(x),
        _ => None,
    }
}

fn is_optional_member(e: &Expr) -> bool {
    matches!(e.kind, ExprKind::Member { optional: true, .. })
}

/// Whether a `?.` is somewhere below the last link of a chain (`u?.name.upper()`).
fn has_inner_optional(e: &Expr) -> bool {
    let mut at = chain_object(e);
    while let Some(link) = at {
        if is_optional_member(link) {
            return true;
        }
        at = chain_object(link);
    }
    false
}

/// `find()?.name.upper()` as (`find()`, `v.name.upper()`): the innermost `?.` of a chain whose receiver is more than
/// a path (`paths`: or a path too), its receiver, and the chain reading the receiver's value as the name `v`.
fn once_chain(e: &Expr, v: &str, paths: bool) -> Option<(Expr, Expr)> {
    let at = |kind: ExprKind| Expr { span: e.span, kind };
    Some(match &e.kind {
        ExprKind::Member { object, name, optional } => match once_chain(object, v, paths) {
            Some((receiver, object)) => (receiver, at(ExprKind::Member { object: Box::new(object), name: name.clone(), optional: *optional })),
            None if *optional && (paths || !is_plain_path(object)) => {
                let value = Expr { span: object.span, kind: ExprKind::Name(v.to_string()) };
                (object.as_ref().clone(), at(ExprKind::Member { object: Box::new(value), name: name.clone(), optional: false }))
            }
            None => return None,
        },
        ExprKind::Index { object, index } => {
            let (receiver, object) = once_chain(object, v, paths)?;
            (receiver, at(ExprKind::Index { object: Box::new(object), index: index.clone() }))
        }
        ExprKind::Call { callee, args, type_args } => {
            let (receiver, callee) = once_chain(callee, v, paths)?;
            (receiver, at(ExprKind::Call { callee: Box::new(callee), args: args.clone(), type_args: type_args.clone() }))
        }
        ExprKind::NonNull(x) => {
            let (receiver, x) = once_chain(x, v, paths)?;
            (receiver, at(ExprKind::NonNull(Box::new(x))))
        }
        _ => return None,
    })
}

/// Whether `text` is the name `v` and only the links of a chain after it, the first a member: `v.name`,
/// `v.padStart(9, '*')`, `v.where((x) => x > 1).toList()[0]!`; not `_max(v)`, `v.length === 0`, `v[0]` nor a second `v`.
fn is_chain_of(text: &str, v: &str) -> bool {
    let Some(rest) = text.strip_prefix(v) else { return false };
    if !rest.starts_with('.') || code_word_list(rest).iter().any(|w| w == v) {
        return false;
    }
    let c: Vec<char> = rest.chars().collect();
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '!' => i += 1,
            '.' | '?' => {
                // `.name`, `?.name`, `?.[`
                i += if c[i] == '?' { 2 } else { 1 };
                if c.get(i - 1) != Some(&'.') {
                    return false;
                }
                let start = i;
                while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_' || c[i] == '$') {
                    i += 1;
                }
                if i == start && c.get(i) != Some(&'[') {
                    return false;
                }
            }
            '(' | '[' => {
                // to its closing one, past the texts inside
                let mut depth = 0usize;
                while i < c.len() {
                    match c[i] {
                        '(' | '[' | '{' => depth += 1,
                        ')' | ']' | '}' => depth = depth.saturating_sub(1),
                        q @ ('\'' | '"' | '`') => {
                            i += 1;
                            while i < c.len() && c[i] != q {
                                i += if c[i] == '\\' { 2 } else { 1 };
                            }
                        }
                        _ => {}
                    }
                    i += 1;
                    if depth == 0 {
                        break;
                    }
                }
                if depth != 0 {
                    return false;
                }
            }
            _ => return false,
        }
    }
    true
}

/// The chain with every `?.` made a `.`; `guards` gets the receiver of each, from the start of the chain.
fn strip_optionals(e: &Expr, guards: &mut Vec<Expr>) -> Expr {
    let kind = match &e.kind {
        ExprKind::Member { object, name, optional } => {
            let object = strip_optionals(object, guards);
            if *optional {
                guards.push(object.clone());
            }
            ExprKind::Member { object: Box::new(object), name: name.clone(), optional: false }
        }
        ExprKind::Index { object, index } => {
            ExprKind::Index { object: Box::new(strip_optionals(object, guards)), index: index.clone() }
        }
        ExprKind::Call { callee, args, type_args } => ExprKind::Call {
            callee: Box::new(strip_optionals(callee, guards)),
            args: args.clone(),
            type_args: type_args.clone(),
        },
        ExprKind::NonNull(x) => ExprKind::NonNull(Box::new(strip_optionals(x, guards))),
        other => other.clone(),
    };
    Expr { span: e.span, kind }
}

/// The names of generated code that can be free references: not the members (`platform.machine()`, a cascade's
/// `..add`), which are attributes of their receiver; a spread (`...items`) still reads its name.
pub(crate) fn free_code_words(code: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    // a word of a comment is not a use of a name (`/** The entries ... */` next to `Object.entries(m)`)
    let text = code_text(code);
    let code = text.as_str();
    for w in code_words(code) {
        let mut free = false;
        let mut seen = false;
        for (at, _) in code.match_indices(w.as_str()) {
            let before = &code[..at];
            let bounded = !before.chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_')
                && !code[at + w.len()..].chars().next().is_some_and(|c| c.is_alphanumeric() || c == '_');
            if !bounded {
                continue;
            }
            seen = true;
            let dots = before.chars().rev().take_while(|c| *c == '.').count();
            if dots == 0 || dots >= 3 {
                free = true;
                break;
            }
        }
        if free || !seen {
            out.insert(w);
        }
    }
    out
}

/// The same Nuclear name, also after a dialect wrote it in snake_case (`onDelete` and `on_delete`).
fn same_name(a: &str, b: &str) -> bool {
    a.len().abs_diff(b.len()) <= 4 && a.replace('_', "").eq_ignore_ascii_case(&b.replace('_', ""))
}

/// `field_decor.<decorator>`: the first field with that decorator (`createdAt: '{{field_decor.created}}'`).
fn field_decor(members: &[Member]) -> Value {
    let mut m = BTreeMap::new();
    for member in members {
        if let Member::Field(f) = member {
            for d in &f.decorators {
                m.entry(d.name.clone()).or_insert_with(|| Value::str(&f.name.name));
            }
        }
    }
    Value::Map(m)
}

/// The names a decorator's route text declares: `:id` and `{id}` in `@get("/tasks/:id")` / `@get("/{id}")`.
/// The method with the call to the method it overrides (`super.initState()`, `super.didUpdateWidget(oldWidget)`)
/// written at `at`, when its body has none: first, or last (in a method that returns a value, as that value).
/// `None` when the body already calls it or has no statements to place it among.
fn with_super_call(md: &Decl, at: SuperCall) -> Option<Decl> {
    let name = &md.name.name;
    let calls_it = |e: &Expr| {
        matches!(&e.kind, ExprKind::Call { callee, .. } if matches!(&callee.kind,
            ExprKind::Member { object, name: n, .. } if matches!(object.kind, ExprKind::Super) && &n.name == name))
    };
    let (mut stmts, body_span) = match &md.body {
        Body::Block(b) => (b.stmts.clone(), b.span),
        Body::Expr(e) => (vec![Stmt::Expr(e.clone())], e.span),
        _ => return None,
    };
    let mut found = false;
    analysis::walk_stmts(&stmts, &mut |s| analysis::walk_stmt_exprs(s, &mut |e| found |= calls_it(e)));
    if found {
        return None;
    }
    let span = md.name.span;
    let args = md.params.as_ref().map(|p| p.list.as_slice()).unwrap_or_default().iter().map(|p| Arg {
        span,
        name: p.named.then(|| p.name.clone()),
        value: Expr { span, kind: ExprKind::Name(p.name.name.clone()) },
        spread: false,
        ty: None,
    });
    let callee = ExprKind::Member {
        object: Box::new(Expr { span, kind: ExprKind::Super }),
        name: Ident { name: name.clone(), span },
        optional: false,
    };
    let call = Stmt::Expr(Expr {
        span,
        kind: ExprKind::Call { callee: Box::new(Expr { span, kind: callee }), args: args.collect(), type_args: Vec::new() },
    });
    match at {
        SuperCall::First => stmts.insert(0, call),
        // in a method that returns a value, the overridden method's is the one returned (`return super.close()`)
        SuperCall::Last => stmts.push(call),
    }
    let block = Block { span: body_span, stmts };
    Some(Decl { body: Body::Block(block), ..md.clone() })
}

fn route_params(decorators: &[Decorator]) -> HashSet<String> {
    let mut out = HashSet::new();
    for d in decorators {
        let Some(Arg { value: Expr { kind: ExprKind::Str(pieces), .. }, .. }) = d.args.as_ref().and_then(|a| a.first())
        else {
            continue;
        };
        for p in pieces {
            let StrPiece::Text(t) = p else { continue };
            // `:id`, a whole segment of an HTTP route
            for seg in t.split('/') {
                if let Some(n) = seg.strip_prefix(':').filter(|n| !n.is_empty()) {
                    out.insert(n.to_string());
                }
            }
            // `{...}`, anywhere: a URI template's expression (RFC 6570): `{id}`, `{path*}` (the rest of the route),
            // `{?format,limit}` (its query), `{+path}`, `{name:3}`
            let mut rest = t.as_str();
            while let Some(open) = rest.find('{') {
                let Some(close) = rest[open..].find('}') else { break };
                let inner = &rest[open + 1..open + close];
                let inner = inner.trim_start_matches(['+', '#', '.', '/', ';', '?', '&']);
                for var in inner.split(',') {
                    let var = var.trim().trim_end_matches('*');
                    let var = var.split(':').next().unwrap_or("");
                    if !var.is_empty() {
                        out.insert(var.to_string());
                    }
                }
                rest = &rest[open + close + 1..];
            }
        }
    }
    out
}

/// What the value before a dot is, for the standard library.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Recv {
    /// A base type of Nuclear (`library::BASES`).
    Base(&'static str),
    /// A class of the program or of the type definitions, a Result, a function: not the library's.
    Other,
    /// `any`, `dynamic`: not known.
    Unknown,
}

/// `a page of Result<Error, User[]>` → ``a page of `Result<Error, User[]>` ``: outside a code span, a `<` followed by
/// a letter up to its `>` is written as code, with the name before it and a `[]` or `?` after it.
fn angles_as_code(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut in_code = false;
    let mut i = 0;
    let mut last = 0; // start of what is not written yet
    while i < chars.len() {
        if chars[i] == '`' {
            in_code = !in_code;
        } else if chars[i] == '<' && !in_code && chars.get(i + 1).is_some_and(|c| c.is_alphabetic()) {
            let mut depth = 0;
            let close = (i..chars.len()).take_while(|&j| chars[j] != '`').find(|&j| {
                depth += match chars[j] {
                    '<' => 1,
                    '>' => -1,
                    _ => 0,
                };
                depth == 0
            });
            if let Some(mut end) = close {
                let mut start = i;
                while start > last && (chars[start - 1].is_alphanumeric() || matches!(chars[start - 1], '_' | '.')) {
                    start -= 1;
                }
                while chars.get(end + 1).is_some_and(|c| matches!(c, '[' | ']' | '?')) {
                    end += 1;
                }
                out.extend(&chars[last..start]);
                out.push('`');
                out.extend(&chars[start..=end]);
                out.push('`');
                i = end + 1;
                last = i;
                continue;
            }
        }
        i += 1;
    }
    out.extend(&chars[last..]);
    out
}

/// `entity` → `Entity`: a kind's word as the name of a declaration in a message.
fn pascal_word(word: &str) -> String {
    let mut c = word.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// How many times `word` is written in `src` as a whole word.
fn count_word(src: &str, word: &str) -> usize {
    let is_word = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    src.match_indices(word)
        .filter(|(i, _)| !src[..*i].chars().next_back().is_some_and(is_word) && !src[i + word.len()..].chars().next().is_some_and(is_word))
        .count()
}

/// `double` or `double?`.
fn wants_double(t: &Type) -> bool {
    match &t.kind {
        TypeKind::Nullable(inner) => is_named(inner, "double"),
        _ => is_named(t, "double"),
    }
}

/// A basic type by its name (`int`), with no arguments.
fn is_named(t: &Type, name: &str) -> bool {
    matches!(&t.kind, TypeKind::Named { name: n, args } if n == name && args.is_empty())
}

fn named_type(name: &str, args: Vec<Type>, span: Span) -> Type {
    Type { span, kind: TypeKind::Named { name: name.to_string(), args } }
}

/// The call of a `call()!` that a `~` waits for.
fn awaited_non_null(e: &Expr) -> Option<&Expr> {
    match &e.kind {
        ExprKind::NonNull(x) if matches!(x.kind, ExprKind::Call { .. }) => Some(x),
        _ => None,
    }
}

fn strip_nullable(t: Type) -> Type {
    match t.kind {
        TypeKind::Nullable(inner) => strip_nullable(*inner),
        _ => t,
    }
}

/// The base of the library a type belongs to.
fn receiver_base(t: &Type) -> Recv {
    match &t.kind {
        TypeKind::Nullable(inner) => receiver_base(inner),
        TypeKind::List(_) => Recv::Base("list"),
        TypeKind::Map(..) => Recv::Base("map"),
        TypeKind::StrLit(_) => Recv::Base("string"),
        TypeKind::NumLit(n) => Recv::Base(if n.contains('.') { "double" } else { "int" }),
        TypeKind::Union(items) if items.iter().all(|i| matches!(i.kind, TypeKind::StrLit(_))) => Recv::Base("string"),
        TypeKind::Union(_) | TypeKind::Func { .. } => Recv::Other,
        TypeKind::Named { name, .. } => match name.as_str() {
            "string" | "String" => Recv::Base("string"),
            "int" => Recv::Base("int"),
            "double" | "num" => Recv::Base("double"),
            "bigint" => Recv::Base("bigint"),
            "bigdouble" => Recv::Base("bigdouble"),
            "boolean" | "bool" => Recv::Base("boolean"),
            // `Map<K, V>()` and `List()` are the target's classes (type definitions), not Nuclear's literals
            "List" | "Map" => Recv::Other,
            "Set" => Recv::Base("set"),
            "Bytes" => Recv::Base("bytes"),
            "DateTime" => Recv::Base("datetime"),
            "Duration" => Recv::Base("duration"),
            "Regex" | "RegExp" => Recv::Base("regex"),
            "Match" => Recv::Base("match"),
            "Error" => Recv::Base("error"),
            "any" | "dynamic" | "Object" => Recv::Unknown,
            _ => Recv::Other,
        },
    }
}

/// The element type: of a list or set, the value of a map, the character of a string, the byte of Bytes.
fn elem_of(t: &Type) -> Option<Type> {
    let sp = t.span;
    match &t.kind {
        TypeKind::Nullable(inner) => elem_of(inner),
        TypeKind::List(inner) => Some((**inner).clone()),
        TypeKind::Map(_, v) => Some((**v).clone()),
        TypeKind::Named { name, args } => match (name.as_str(), args.as_slice()) {
            ("List" | "Set", [a]) => Some(a.clone()),
            ("List" | "Set", []) => Some(named_type("dynamic", Vec::new(), sp)),
            ("Map", [_, v]) => Some(v.clone()),
            ("Map", []) => Some(named_type("dynamic", Vec::new(), sp)),
            ("string" | "String", _) => Some(named_type("string", Vec::new(), sp)),
            ("Bytes", _) => Some(named_type("int", Vec::new(), sp)),
            _ => None,
        },
        _ => None,
    }
}

/// The key and value types of a map.
fn map_types(t: &Type) -> Option<(Type, Type)> {
    let sp = t.span;
    match &t.kind {
        TypeKind::Nullable(inner) => map_types(inner),
        TypeKind::Map(k, v) => Some(((**k).clone(), (**v).clone())),
        TypeKind::Named { name, args } if name == "Map" => match args.as_slice() {
            [k, v] => Some((k.clone(), v.clone())),
            _ => Some((named_type("dynamic", Vec::new(), sp), named_type("dynamic", Vec::new(), sp))),
        },
        _ => None,
    }
}

/// The class of the program a type names (`User`, `Task?`), when it is not a base type.
/// The type parameters of a module as a value of it gives them (`Box<string>`: T is `string`).
fn class_generics(info: &DeclInfo, t: &Type) -> HashMap<String, Type> {
    let t = match &t.kind {
        TypeKind::Nullable(inner) => inner,
        _ => t,
    };
    match &t.kind {
        TypeKind::Named { args, .. } if !args.is_empty() && args.len() == info.generics.len() => {
            info.generics.iter().cloned().zip(args.iter().cloned()).collect()
        }
        _ => HashMap::new(),
    }
}

/// `want` with each type parameter replaced by its type.
fn subst_type(want: &Type, bound: &HashMap<String, Type>) -> Type {
    if bound.is_empty() {
        return want.clone();
    }
    let go = |t: &Type| Box::new(subst_type(t, bound));
    let kind = match &want.kind {
        TypeKind::Named { name, args } if args.is_empty() => match bound.get(name) {
            Some(t) => return t.clone(),
            None => want.kind.clone(),
        },
        TypeKind::Named { name, args } => {
            TypeKind::Named { name: name.clone(), args: args.iter().map(|a| subst_type(a, bound)).collect() }
        }
        TypeKind::List(inner) => TypeKind::List(go(inner)),
        TypeKind::Map(k, v) => TypeKind::Map(go(k), go(v)),
        TypeKind::Nullable(inner) => TypeKind::Nullable(go(inner)),
        TypeKind::Union(items) => TypeKind::Union(items.iter().map(|i| subst_type(i, bound)).collect()),
        _ => want.kind.clone(),
    };
    Type { span: want.span, kind }
}

/// Reads the type parameters `want` names from the type `got` given for it.
fn unify_type(want: &Type, got: &Type, generics: &[String], bound: &mut HashMap<String, Type>) {
    match (&want.kind, &got.kind) {
        (TypeKind::Named { name, args }, _) if args.is_empty() && generics.contains(name) => {
            bound.entry(name.clone()).or_insert_with(|| got.clone());
        }
        (TypeKind::Named { name: a, args: xs }, TypeKind::Named { name: b, args: ys }) if a == b => {
            for (x, y) in xs.iter().zip(ys) {
                unify_type(x, y, generics, bound);
            }
        }
        (TypeKind::List(x), TypeKind::List(y)) | (TypeKind::Nullable(x), TypeKind::Nullable(y)) => {
            unify_type(x, y, generics, bound)
        }
        (TypeKind::Nullable(x), _) => unify_type(x, got, generics, bound),
        (TypeKind::Map(k1, v1), TypeKind::Map(k2, v2)) => {
            unify_type(k1, k2, generics, bound);
            unify_type(v1, v2, generics, bound);
        }
        _ => {}
    }
}

/// `any` (or the target's own word for it).
fn is_any(t: &Type) -> bool {
    matches!(&t.kind, TypeKind::Named { name, args } if args.is_empty() && matches!(name.as_str(), "any" | "dynamic"))
}

/// How deep the literals given for a type hold `any`: 2 for `any` itself (the literal too), 1 for a map or a list
/// of `any` (the literals inside it), 0 otherwise.
fn any_level(t: &Type) -> u8 {
    match &t.kind {
        TypeKind::Nullable(inner) => any_level(inner),
        _ if is_any(t) => 2,
        TypeKind::Map(_, v) if is_any(v) => 1,
        TypeKind::List(x) if is_any(x) || any_level(x) == 1 => 1,
        _ => 0,
    }
}

fn class_name(t: &Type) -> Option<String> {
    match &t.kind {
        TypeKind::Nullable(inner) => class_name(inner),
        TypeKind::Named { name, .. } if is_pascal(name) && receiver_base(t) == Recv::Other => Some(name.clone()),
        _ => None,
    }
}

/// A plain text route (`"tasks/{id}"`, `":id"`) with each parameter segment written as `pattern` says
/// (`name` stands for the parameter: `":name"` → `tasks/:id`). An interpolated string is not a route.
fn route_path(pieces: &[StrPiece], pattern: &str) -> Option<String> {
    let mut text = String::new();
    for p in pieces {
        let StrPiece::Text(t) = p else { return None };
        text.push_str(t);
    }
    let segments: Vec<String> = text
        .split('/')
        .map(|seg| {
            let name = seg.strip_prefix(':').or_else(|| seg.strip_prefix('{').and_then(|x| x.strip_suffix('}')));
            match name.filter(|n| !n.is_empty()) {
                Some(n) => pattern.replace("name", n),
                None => seg.to_string(),
            }
        })
        .collect();
    Some(segments.join("/"))
}

/// `generic_list` of templates: one entry (`name`) per type parameter.
fn generic_list(generics: &[Ident]) -> Value {
    Value::List(generics.iter().map(|g| Ctx::new().set("name", &g.name).into_value()).collect())
}

/// A name or a chain of members of names (`a`, `this.a.b`): reading it twice costs nothing and a type checker narrows
/// it (`a if a is not None else b`); a call or an index is not one.
fn is_plain_path(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Name(_) | ExprKind::This => true,
        // `a?.b` is a conditional where `?.` is not native (Python): `??` must not write it twice
        ExprKind::Member { object, optional, .. } => !*optional && is_plain_path(object),
        _ => false,
    }
}

/// Each line that ends with a quote not escaped yet (an even number of backslashes before it) ends with `\"`: in a
/// text closed by `"""` on the same line it would close it.
fn quote_line_ends(text: &str) -> String {
    text.split('\n')
        .map(|l| {
            let Some(body) = l.strip_suffix('"') else { return l.to_string() };
            let slashes = body.chars().rev().take_while(|&c| c == '\\').count();
            if slashes % 2 == 0 { format!("{body}\\\"") } else { l.to_string() }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A type as Nuclear writes it (`User[]`, `<string, int>`, `string?`), for a message.
fn nuc_type(t: &Type) -> String {
    match &t.kind {
        TypeKind::Named { name, args } if args.is_empty() => name.clone(),
        TypeKind::Named { name, args } => format!("{name}<{}>", args.iter().map(nuc_type).collect::<Vec<_>>().join(", ")),
        TypeKind::List(x) => format!("{}[]", nuc_type(x)),
        TypeKind::Map(k, v) => format!("<{}, {}>", nuc_type(k), nuc_type(v)),
        TypeKind::Nullable(x) => format!("{}?", nuc_type(x)),
        TypeKind::Union(xs) => xs.iter().map(nuc_type).collect::<Vec<_>>().join(" | "),
        TypeKind::StrLit(s) => format!("'{s}'"),
        TypeKind::NumLit(n) => n.clone(),
        TypeKind::Func { .. } => "a function".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::code_words;
    use super::free_code_words;

    #[test]
    fn a_word_of_a_comment_is_not_a_free_name() {
        // `entries` in a comment next to `Object.entries(m)` imported a function of another file
        let words = free_code_words("/** The entries of m. */\nfor (const [k, v] of Object.entries(m)) {}\n");
        assert!(!words.contains("entries"), "{words:?}");
        assert!(words.contains("m"));
    }

    #[test]
    fn code_words_skip_comments_and_text() {
        let words = code_words("// LoginScreen\nText('Hi ${user.name} $count Character', a: B()) /* C */ `x${D}`");
        for w in ["Text", "user", "name", "count", "a", "B", "D"] {
            assert!(words.contains(w), "{w}");
        }
        for w in ["LoginScreen", "Hi", "Character", "C", "x"] {
            assert!(!words.contains(w), "{w}");
        }
    }

    #[test]
    fn code_words_skip_docstrings_with_quotes_inside() {
        let words = code_words("def f():\n    \"\"\"The \"team\" of a 'run'.\"\"\"\n    return g(f\"{h}\")");
        for w in ["def", "f", "return", "g", "h"] {
            assert!(words.contains(w), "{w}");
        }
        for w in ["The", "team", "run"] {
            assert!(!words.contains(w), "{w}");
        }
    }
}

