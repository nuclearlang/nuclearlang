//! `nuclear gen` (ADR-codegen-0001): finished code from the data of a resource, never placeholders. The pieces and their
//! templates are the platform's (`[[generators.<what>]]` of `platform.toml`); this file reads the fields (written,
//! from an example JSON answer or from a spec's table), names everything, and writes each piece at its `[layout]`
//! path. A file that exists is kept; a facade (`merge = true`) gets the aliases it lacks.

use crate::scaffold;
use nuclear_dialect::Dialect;
use nuclear_dialect::template::Value;
use serde_json::Value as Json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A field of a model: its Nuclear name (camelCase), type and whether it may be missing.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub name: String,
    pub ty: String,
    pub optional: bool,
    /// The name in the JSON when it is not the field's (`air_date` for `airDate`).
    pub key: Option<String>,
    /// Its rules, as the model writes them without `@` (`minLength(2)`, `email`, `unique`).
    pub rules: Vec<String>,
}

/// A model and its fields (the resource's first, then the nested ones).
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub name: String,
    pub fields: Vec<Field>,
}

/// Where a resource's data comes from: another API (an HTTP repository), the project's database, or the contract
/// of a Synapsis backend the client already has (its models and repository come with it).
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Rest { base: Option<String>, path: String },
    Db,
    Contract(Box<Contract>),
}

/// What the contract of a backend gives a client resource: the names it already declares and the input its routes
/// take (`contracts/<name>/contract.json`, written by `nuclear contracts update`).
#[derive(Debug, Clone, PartialEq)]
pub struct Contract {
    /// The contract's name (`api`): its connection, and its error is `<Name>Error`.
    pub name: String,
    /// The repository of the controller that answers the resource (`UsersRepository`).
    pub repository: String,
    /// What a create or an update takes (`NewUser`), with its rules.
    pub input: Model,
    /// Each action and the repository method that does it (`delete` → `remove`).
    pub methods: Vec<(String, String)>,
    /// What listing takes: its parameter as written (`page: int`) and the value a screen passes (`1`).
    pub list: Option<(String, String, String)>,
}

/// Everything `gen resource` writes from.
#[derive(Debug, Clone)]
pub struct Resource {
    pub name: String,
    pub plural: String,
    pub component: String,
    pub models: Vec<Model>,
    /// The API answers a list in pages: the page model (`CharacterPage`: `info` + `results`) and the field of the items.
    pub page: Option<(Model, String)>,
    pub source: Source,
    pub actions: Vec<String>,
    pub screen: Option<String>,
}

pub const ACTIONS: &[&str] = &["list", "get", "search", "create", "update", "delete"];

/// `character` → `characters`, `category` → `categories`, `box` → `boxes` (English; `--plural` overrides).
pub fn plural(word: &str) -> String {
    let lower = word.to_lowercase();
    if lower.ends_with('y') && !lower.ends_with("ay") && !lower.ends_with("ey") && !lower.ends_with("oy") && !lower.ends_with("uy") {
        format!("{}ies", &word[..word.len() - 1])
    } else if ["s", "x", "z", "ch", "sh"].iter().any(|e| lower.ends_with(e)) {
        format!("{word}es")
    } else {
        format!("{word}s")
    }
}

fn camel(name: &str) -> String {
    let p = scaffold::pascal(&scaffold::snake(name));
    p[..1].to_lowercase() + &p[1..]
}

/// `id:int name:string origin:Origin species:string?` → fields (a trailing `?` is optional, after the type or, as a
/// Nuclear declaration writes it, after the name: `species?:string`). Rules follow the type, without spaces or commas:
/// `email:string@email@maxLength(255)`, `name:string@minLength(2)`, `code:string@unique`.
pub fn parse_fields(text: &str) -> Result<Vec<Field>, String> {
    text.split([' ', ',']).filter(|s| !s.is_empty()).map(|f| {
        let (name, ty) = f.split_once(':').ok_or_else(|| format!("'{f}' is not name:type (id:int, name:string, tags:string[], origin:Origin?)"))?;
        let mut parts = ty.split('@');
        let ty = parts.next().unwrap_or("");
        let rules: Vec<String> = parts.filter(|r| !r.is_empty()).map(str::to_string).collect();
        if ty.trim_end_matches('?').is_empty() {
            return Err(format!("'{f}' has no type (name:string, email:string@email)"));
        }
        let optional = ty.ends_with('?') || name.ends_with('?');
        Ok(Field { name: camel(name.trim_end_matches('?')), ty: ty.trim_end_matches('?').to_string(), optional, key: None, rules })
    }).collect()
}

/// The models an example JSON answer implies: `name` for the item; a nested object is a model named after its key
/// (`origin` → `Origin`, or `<Name><Key>` when two would clash); a list under `results` / `items` / `data` next to other
/// fields is a paged answer.
/// The models of an answer, and its page model with the field that holds the items when it is paged.
pub type Answer = (Vec<Model>, Option<(Model, String)>);

pub fn from_json(json: &Json, name: &str) -> Result<Answer, String> {
    let mut models = Vec::new();
    let (item, page) = match json {
        Json::Array(items) => (items.first().cloned().ok_or("the example is an empty list: give one with an item")?, None),
        Json::Object(map) => {
            match list_key(map) {
                Some(key) => {
                    let first = map[&key].as_array().and_then(|a| a.first()).cloned().unwrap_or(Json::Null);
                    let mut wrapper = Json::Object(map.clone());
                    if let Json::Object(w) = &mut wrapper {
                        w.remove(&key);
                    }
                    (first, Some((wrapper, key)))
                }
                None => (json.clone(), None),
            }
        }
        _ => return Err("the example is not a JSON object or list".into()),
    };
    let main = object_model(&item, name, name, &mut models)?;
    models.insert(0, main);
    let page = match page {
        Some((wrapper, key)) => {
            let page_name = format!("{name}Page");
            let mut m = object_model(&wrapper, &page_name, &page_name, &mut models)?;
            m.fields.push(Field { name: camel(&key), ty: format!("{name}[]"), optional: false, key: json_key(&key), rules: Vec::new() });
            Some((m, camel(&key)))
        }
        None => None,
    };
    Ok((models, page))
}

/// The words of a page's other fields (lower case, without `_`): `total`, `page`, `next`, `info`...
const PAGING: &[&str] = &[
    "total", "count", "page", "pages", "limit", "offset", "next", "prev", "previous", "perpage", "pagesize", "size",
    "totalpages", "totalcount", "totalitems", "totalresults", "cursor", "nextcursor", "hasmore", "info", "meta",
    "pagination", "links",
];

/// The field that holds the items of a paged answer: `results`, `items`, `data` or `content` holding objects; else
/// the one list of objects whose neighbours are a page's (`total`, `page`, `next`...) and that has no key of its own
/// (`{docs: [...], total, page}` is a page; `{id, episodes: [...]}` is one item).
fn list_key(map: &serde_json::Map<String, Json>) -> Option<String> {
    let objects = |v: &Json| v.as_array().is_some_and(|a| a.first().is_some_and(Json::is_object));
    if let Some(key) = ["results", "items", "data", "content"].into_iter().find(|k| map.get(*k).is_some_and(objects)) {
        return Some(key.to_string());
    }
    let lists: Vec<&String> = map.iter().filter(|(_, v)| objects(v)).map(|(k, _)| k).collect();
    let [key] = lists[..] else { return None };
    let own_key = map.keys().any(|k| camel(k) == "id");
    let paging = map.keys().any(|k| k != key && PAGING.contains(&k.replace('_', "").to_lowercase().as_str()));
    (paging && !own_key).then(|| key.clone())
}

/// The JSON name of a field, when Nuclear's camelCase name is another (`air_date` → `airDate`).
fn json_key(key: &str) -> Option<String> {
    (camel(key) != key).then(|| key.to_string())
}

fn object_model(value: &Json, name: &str, owner: &str, models: &mut Vec<Model>) -> Result<Model, String> {
    let Json::Object(map) = value else { return Err(format!("{name}: an object was expected")) };
    let mut fields = Vec::new();
    // the key first, then the others in alphabetical order (the JSON reader keeps the keys sorted)
    let mut entries: Vec<(&String, &Json)> = map.iter().collect();
    entries.sort_by_key(|(k, _)| camel(k) != "id");
    for (key, v) in entries {
        let field = camel(key);
        let (ty, optional) = match v {
            Json::Null => ("string".to_string(), true),
            Json::Bool(_) => ("boolean".into(), false),
            Json::Number(n) => (if n.is_i64() || n.is_u64() { "int" } else { "double" }.into(), false),
            Json::String(_) => ("string".into(), false),
            Json::Array(items) => match items.first() {
                Some(Json::Object(_)) => (format!("{}[]", nested(&items[0], key, owner, models)?), false),
                Some(Json::Number(n)) => (format!("{}[]", if n.is_i64() { "int" } else { "double" }), false),
                Some(Json::Bool(_)) => ("boolean[]".into(), false),
                _ => ("string[]".into(), false),
            },
            Json::Object(_) => (nested(v, key, owner, models)?, false),
        };
        fields.push(Field { name: field, ty, optional, key: json_key(key), rules: Vec::new() });
    }
    Ok(Model { name: name.to_string(), fields })
}

fn nested(v: &Json, key: &str, owner: &str, models: &mut Vec<Model>) -> Result<String, String> {
    // named after its owner (`CharacterOrigin`): a project's names are global, two resources may nest an `origin`
    let name = format!("{owner}{}", scaffold::pascal(&scaffold::snake(key)));
    if models.iter().any(|m| m.name == name) {
        return Ok(name);
    }
    let m = object_model(v, &name, owner, models)?;
    models.push(m);
    Ok(name)
}

/// The fields of a spec's table (`Key | Type | Description`, or the same separated by tabs): `int`, `string`,
/// `string (url)`, `array`/`array (urls)` (a list of texts), `boolean`, `number`; an `object` needs its fields, which a
/// table does not give: an error that says to pass the API's example answer (`--from-json`).
/// The example answer a spec shows: the first block that starts with `{` or `[` at the start of a line and ends with
/// its closing line; `// ...` lines and the commas they leave before `]` or `}` are dropped.
pub fn spec_json(text: &str) -> Option<Json> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.iter().position(|l| *l == "{" || *l == "[")?;
    let close = if lines[start] == "{" { "}" } else { "]" };
    let end = start + lines[start..].iter().position(|l| *l == close)?;
    let kept: Vec<&str> = lines[start..=end].iter().filter(|l| !l.trim_start().starts_with("//")).copied().collect();
    // a comma left before a closing `]` or `}` (the next kept line) is dropped
    let mut json = String::new();
    for (i, line) in kept.iter().enumerate() {
        let next = kept.get(i + 1).map(|l| l.trim_start()).unwrap_or("");
        let line = if next.starts_with(']') || next.starts_with('}') { line.trim_end().trim_end_matches(',') } else { line };
        json.push_str(line);
        json.push('\n');
    }
    serde_json::from_str(&json).ok()
}

/// The resource's address a spec gives: `GET https://...` on a line of its own.
pub fn spec_url(text: &str) -> Option<String> {
    text.lines().find_map(|l| l.trim().strip_prefix("GET ").map(str::trim).filter(|u| u.starts_with("http")).map(str::to_string))
}

pub fn from_spec(text: &str, name: &str) -> Result<Model, String> {
    let mut fields = Vec::new();
    let mut objects = Vec::new();
    for line in text.lines() {
        let cells: Vec<&str> = if line.contains('|') { line.split('|').map(str::trim).filter(|c| !c.is_empty()).collect() } else { line.split('\t').map(str::trim).collect() };
        if cells.len() < 2 || cells[0].eq_ignore_ascii_case("key") || cells[0].starts_with('-') || cells[0].contains(' ') {
            continue;
        }
        let ty = cells[1].to_lowercase();
        let nuclear = match ty.split_whitespace().next().unwrap_or("") {
            "int" | "integer" => "int",
            "string" | "text" | "date" => "string",
            "number" | "float" | "double" => "double",
            "boolean" | "bool" => "boolean",
            "array" | "list" => "string[]",
            "object" => {
                objects.push(cells[0].to_string());
                continue;
            }
            _ => continue,
        };
        fields.push(Field { name: camel(cells[0]), ty: nuclear.into(), optional: false, key: json_key(cells[0]), rules: Vec::new() });
    }
    if fields.is_empty() {
        return Err("the spec has no Key | Type table".into());
    }
    if !objects.is_empty() {
        return Err(format!(
            "{} {} an object in the spec's table, whose fields the table does not give: pass an example answer of the API too (--from-json <file or url>)",
            objects.join(", "),
            if objects.len() == 1 { "is" } else { "are" }
        ));
    }
    Ok(Model { name: name.to_string(), fields })
}

/// A resource of a backend's contract (`contracts/<name>/contract.json`): the model `name` (its fields; the rules of
/// the input's fields of the same name, for valid samples), the repository of the controller that answers it, the
/// input a create or an update takes, and the method of each action.
pub fn from_contract(contract: &Json, contract_name: &str, name: &str) -> Result<(Model, Contract), String> {
    let models = contract["models"].as_object().ok_or("the contract has no models: run `nuclear contracts update`")?;
    let model = |n: &str| -> Option<Model> {
        let m = models.get(n)?;
        let fields = m["fields"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|f| Field {
                name: f["name"].as_str().unwrap_or("").to_string(),
                ty: f["type"].as_str().unwrap_or("any").to_string(),
                optional: f["optional"].as_bool().unwrap_or(false),
                key: None,
                rules: f["rules"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(k, v)| match v {
                        Json::Bool(true) => k.clone(),
                        other => format!("{k}({other})"),
                    })
                    .collect(),
            })
            .collect();
        Some(Model { name: n.to_string(), fields })
    };
    let mut main = model(name).ok_or_else(|| format!("the contract {contract_name} has no model {name} (it has: {})", models.keys().cloned().collect::<Vec<_>>().join(", ")))?;
    let list_of = format!("{name}[]");
    let (cname, routes) = contract["controllers"]
        .as_object()
        .into_iter()
        .flatten()
        .find_map(|(cname, c)| {
            let routes = c["routes"].as_array()?;
            routes.iter().any(|r| r["returns"] == name || r["returns"] == list_of.as_str()).then(|| (cname.clone(), routes.clone()))
        })
        .ok_or_else(|| format!("no route of the contract {contract_name} answers {name} or {list_of}"))?;
    let repository = format!("{}Repository", cname.strip_suffix("Controller").unwrap_or(&cname));
    let mut methods = Vec::new();
    let mut input = None;
    let mut list = None;
    for r in &routes {
        let verb = r["verb"].as_str().unwrap_or("");
        let returns = r["returns"].as_str().unwrap_or("");
        let keyed = r["path"].as_str().unwrap_or("").contains('{');
        let action = match verb {
            "get" if returns == list_of => "list",
            "get" if returns == name && keyed => "get",
            "post" => "create",
            "put" | "patch" => "update",
            "delete" => "delete",
            _ => continue,
        };
        if methods.iter().any(|(a, _): &(String, String)| a == action) {
            continue;
        }
        methods.push((action.to_string(), r["name"].as_str().unwrap_or(action).to_string()));
        let params = r["params"].as_array().cloned().unwrap_or_default();
        if matches!(action, "create" | "update") && input.is_none() {
            input = params.iter().find(|p| p["in"] == "body").and_then(|p| p["type"].as_str()).and_then(model);
        }
        if action == "list" {
            // what a screen passes to list: the first parameter's default (a page: 1), else a sample of its type
            list = params.first().map(|p| {
                let (n, ty) = (p["name"].as_str().unwrap_or("page"), p["type"].as_str().unwrap_or("int"));
                let value = p.get("default").filter(|d| !d.is_null()).map(|d| d.to_string()).unwrap_or_else(|| sample(ty, n));
                (format!("{n}: {ty}"), n.to_string(), value)
            });
        }
    }
    let input = match input {
        Some(i) => i,
        None if methods.iter().any(|(a, _)| a == "create" || a == "update") => return Err(format!("the create and update routes of {cname} take no model as their body")),
        None => Model { name: name.to_string(), fields: Vec::new() },
    };
    for f in &mut main.fields {
        if let Some(i) = input.fields.iter().find(|i| i.name == f.name) {
            f.rules = i.rules.clone();
        }
    }
    Ok((main, Contract { name: contract_name.to_string(), repository, input, methods, list }))
}

/// What `gen connection` writes from: the component, the contract's connection and error, and the route that tests
/// the connection (the first GET of the contract that needs no value and answers a list or a basic value: its
/// parameters' defaults are passed).
pub fn connection_context(contract: &Json, contract_name: &str, component: &str) -> Result<Value, String> {
    let probe = contract["controllers"].as_object().into_iter().flatten().find_map(|(cname, c)| {
        c["routes"].as_array()?.iter().find_map(|r| {
            let params = r["params"].as_array().cloned().unwrap_or_default();
            let returns = r["returns"].as_str().unwrap_or("");
            // what a test's mock answers for it
            let answer = if returns.ends_with("[]") {
                "[]".to_string()
            } else if ["int", "double", "string", "boolean"].contains(&returns) {
                sample(returns, "value")
            } else {
                return None;
            };
            let free = r["verb"] == "get" && !r["path"].as_str().unwrap_or("").contains('{') && params.iter().all(|p| p.get("default").is_some_and(|d| !d.is_null()));
            free.then(|| {
                let args = params.iter().map(|p| p["default"].to_string()).collect::<Vec<_>>().join(", ");
                (format!("{}Repository", cname.strip_suffix("Controller").unwrap_or(cname)), r["name"].as_str().unwrap_or("").to_string(), args, answer)
            })
        })
    });
    let (repository, method, args, answer) = probe.ok_or_else(|| format!("the contract {contract_name} has no GET route that needs no value and answers a list or a basic value, to test the connection with"))?;
    Ok(Value::Map(BTreeMap::from([
        ("component".into(), s(component)),
        ("Component".into(), s(scaffold::pascal(component))),
        ("connection".into(), s(contract_name)),
        ("Error".into(), s(format!("{}Error", scaffold::pascal(contract_name)))),
        ("Repository".into(), s(repository)),
        ("method".into(), s(method)),
        ("args".into(), s(args)),
        ("answer".into(), s(answer)),
        ("screen".into(), s(component)),
    ])))
}

fn s(v: impl Into<String>) -> Value {
    Value::Str(v.into())
}

fn fields_value(fields: &[Field]) -> Value {
    let n = fields.len();
    Value::List(
        fields
            .iter()
            .enumerate()
            .map(|(i, f)| {
                Value::Map(BTreeMap::from([
                    ("name".into(), s(&f.name)),
                    ("type".into(), s(&f.ty)),
                    ("optional".into(), Value::Bool(f.optional)),
                    ("last".into(), Value::Bool(i + 1 == n)),
                    ("id".into(), Value::Bool(f.name == "id")),
                    ("key".into(), f.key.clone().map(Value::Str).unwrap_or(Value::Bool(false))),
                    // a value of the type for the tests that keeps the field's rules (`1`, `"ana@example.com"`, `[]`;
                    // a nested model is left out: optional), and another one
                    ("sample".into(), s(field_sample(f, 0))),
                    ("sample2".into(), s(field_sample(f, 1))),
                    // the same values as the JSON of a request carries them: an exact number is its text
                    ("json".into(), s(json_sample(f, 0))),
                    ("json2".into(), s(json_sample(f, 1))),
                    // a value its rules refuse (`"not-an-email"`), for the test of a 400; none: false
                    ("invalid".into(), invalid_sample(f).map(Value::Str).unwrap_or(Value::Bool(false))),
                    ("text".into(), Value::Bool(f.ty == "string")),
                    // a form draws it as a checkbox, and `false` is a value of it: no `@required`
                    ("checkbox".into(), Value::Bool(f.ty == "boolean")),
                    ("mustFill".into(), Value::Bool(!f.optional && f.ty != "boolean")),
                    // its rules as a model writes them (`@email`), apart from `unique`, which is the table's
                    ("rules".into(), Value::List(f.rules.iter().filter(|r| *r != "unique").map(|r| s(format!("@{r}"))).collect())),
                    ("unique".into(), Value::Bool(f.rules.iter().any(|r| r == "unique"))),
                    // what a table's column takes from the rules: `length = 255, unique = true` (none: false)
                    ("column".into(), column(f)),
                    ("required".into(), Value::Bool(!f.optional)),
                    // what a form shows: its label (`firstName` → `First name`) and the keyboard it opens
                    ("label".into(), s(title(&f.name))),
                    ("keyboard".into(), s(keyboard(f))),
                ]))
            })
            .collect(),
    )
}

/// The fields without the key; the first with a value its rules refuse is marked `bad` (the one a 400's test breaks).
fn data_value(fields: &[Field]) -> Value {
    let mut v = fields_value(fields);
    if let (Value::List(items), Some(i)) = (&mut v, fields.iter().position(|f| invalid_sample(f).is_some()))
        && let Value::Map(m) = &mut items[i]
    {
        m.insert("bad".into(), Value::Bool(true));
    }
    v
}

/// A value of a model for the tests: `Character(id = 1, name = "name", origin = CharacterOrigin(...), episode = [])`;
/// an optional field is left out.
pub fn sample_of(model: &str, models: &[&Model], depth: usize) -> String {
    let Some(m) = models.iter().find(|m| m.name == model) else { return String::new() };
    let args: Vec<String> = m
        .fields
        .iter()
        .filter(|f| !f.optional)
        .map(|f| {
            let v = field_sample(f, 0);
            let v = if v.is_empty() && depth < 4 { sample_of(&f.ty, models, depth + 1) } else { v };
            format!("{} = {v}", f.name)
        })
        .collect();
    format!("{model}({})", args.join(", "))
}

/// The types a field can name without a model: `gen` checks every other one is declared.
pub const BASIC: [&str; 8] = ["int", "double", "bigint", "bigdouble", "boolean", "string", "any", "DateTime"];

/// A value of a field for the tests that keeps its rules: an email for `@email`, a text as long as `@minLength`
/// asks and no longer than `@maxLength`; `variant` gives another one (0, 1...).
/// A text a field's rules refuse, as Nuclear writes it: a bad email or url, one shorter than its `minLength` or longer
/// than its `maxLength`; `None` when its rules accept every text.
fn invalid_sample(f: &Field) -> Option<String> {
    if f.ty != "string" {
        return None;
    }
    let arg = |rule: &str| f.rules.iter().find_map(|r| r.strip_prefix(&format!("{rule}(")).and_then(|x| x.strip_suffix(')')).and_then(|x| x.trim().parse::<usize>().ok()));
    let has = |rule: &str| f.rules.iter().any(|r| r == rule);
    let text = if has("email") {
        "not-an-email".to_string()
    } else if has("url") {
        "not a url".to_string()
    } else if let Some(min) = arg("minLength").filter(|n| *n > 0) {
        "x".repeat(min - 1)
    } else {
        "x".repeat(arg("maxLength")? + 1)
    };
    Some(format!("\"{text}\""))
}

fn json_sample(f: &Field, variant: usize) -> String {
    let v = field_sample(f, variant);
    if ["bigint", "bigdouble"].contains(&f.ty.as_str()) { format!("\"{v}\"") } else { v }
}

fn field_sample(f: &Field, variant: usize) -> String {
    if f.ty != "string" {
        return sample(&f.ty, &f.name);
    }
    format!("\"{}\"", valid_text(&f.name, &f.rules, variant))
}

/// What a person types in a form's text field for a field: a text that keeps its rules, a number, a date and time;
/// `None` for what a text field does not take (a checkbox, a list, a model).
fn typed(f: &Field, variant: usize) -> Option<String> {
    match f.ty.as_str() {
        "string" => Some(valid_text(&f.name, &f.rules, variant)),
        "int" | "bigint" => Some("1".into()),
        "double" | "bigdouble" => Some("1.5".into()),
        "DateTime" => Some("2026-01-15 09:30".into()),
        _ => None,
    }
}

/// A text that keeps the rules of a field (`email`, `url`, `minLength(n)`, `maxLength(n)`).
pub fn valid_text(name: &str, rules: &[String], variant: usize) -> String {
    const PEOPLE: [&str; 4] = ["Ana Lee", "Ben Cole", "Cleo Diaz", "Dan Ford"];
    let arg = |rule: &str| rules.iter().find_map(|r| r.strip_prefix(&format!("{rule}(")).and_then(|x| x.strip_suffix(')')).and_then(|x| x.trim().parse::<usize>().ok()));
    let has = |rule: &str| rules.iter().any(|r| r == rule);
    let person = PEOPLE[variant % PEOPLE.len()];
    let first = person.split(' ').next().unwrap_or(person).to_lowercase();
    let mut text = if has("email") {
        format!("{first}@example.com")
    } else if has("url") {
        format!("https://{first}.example.com/")
    } else if name.to_lowercase().contains("phone") {
        format!("60012345{variant}")
    } else if name.to_lowercase().contains("name") || name == "title" || name == "label" {
        person.to_string()
    } else {
        format!("{} {}", title(name), variant + 1)
    };
    if let Some(min) = arg("minLength") {
        while text.chars().count() < min {
            text.push('x');
        }
    }
    if let Some(max) = arg("maxLength") {
        text = text.chars().take(max).collect();
    }
    text
}

/// The arguments of a field's `@column` from its rules (`maxLength(255)` → `length = 255`, `unique`), or false.
fn column(f: &Field) -> Value {
    let mut args = Vec::new();
    if let Some(n) = f.rules.iter().find_map(|r| r.strip_prefix("maxLength(").and_then(|x| x.strip_suffix(')'))) {
        args.push(format!("length = {n}"));
    }
    if f.rules.iter().any(|r| r == "unique") {
        args.push("unique = true".into());
    }
    if args.is_empty() { Value::Bool(false) } else { s(args.join(", ")) }
}

/// `firstName` → `First name`: what a form shows of a field.
pub fn title(name: &str) -> String {
    let words = scaffold::snake(name).replace('_', " ");
    let mut c = words.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// The keyboard a form's text field opens for a field: `emailAddress`, `number`, `url`, or none.
fn keyboard(f: &Field) -> &'static str {
    if f.rules.iter().any(|r| r == "email") {
        "emailAddress"
    } else if f.rules.iter().any(|r| r == "url") {
        "url"
    } else if ["int", "double", "bigint", "bigdouble"].contains(&f.ty.as_str()) {
        "number"
    } else if f.ty == "DateTime" {
        "datetime"
    } else {
        ""
    }
}

fn sample(ty: &str, name: &str) -> String {
    match ty {
        "int" | "bigint" => "1".into(),
        "double" | "bigdouble" => "1.5".into(),
        "boolean" => "true".into(),
        "string" | "any" => format!("\"{name}\""),
        "DateTime" => "DateTime.utc(2026, 1, 15, 9, 30)".into(),
        t if t.ends_with("[]") => "[]".into(),
        _ => String::new(),
    }
}

/// The values every template of `gen resource` reads (nuclearlang/docs/07-reference/dialects.md §7, `nuclear help gen`).
pub fn context(r: &Resource) -> Value {
    let name = &r.name;
    let plural = &r.plural;
    let main = &r.models[0];
    let id = main.fields.iter().find(|f| f.name == "id").map(|f| f.ty.clone()).unwrap_or_else(|| "int".into());
    let mut m = BTreeMap::from([
        ("Name".into(), s(name)),
        ("name".into(), s(camel(name))),
        ("Names".into(), s(plural)),
        ("names".into(), s(camel(plural))),
        ("component".into(), s(&r.component)),
        ("Component".into(), s(scaffold::pascal(&r.component))),
        ("idType".into(), s(id)),
        ("fields".into(), fields_value(&main.fields)),
        // the fields without the key: what a new one takes
        ("data".into(), data_value(&main.fields.iter().filter(|f| f.name != "id").cloned().collect::<Vec<_>>())),
        // the field the test of a 400 sends with a value its rules refuse (none: false)
        ("invalidField".into(), main.fields.iter().filter(|f| f.name != "id").find(|f| invalid_sample(f).is_some()).map(|f| s(&f.name)).unwrap_or(Value::Bool(false))),
        ("uniqueField".into(), main.fields.iter().find(|f| f.rules.iter().any(|r| r == "unique")).map(|f| s(&f.name)).unwrap_or(Value::Bool(false))),
        ("rest".into(), Value::Bool(matches!(r.source, Source::Rest { .. }))),
        ("db".into(), Value::Bool(r.source == Source::Db)),
        ("contract".into(), Value::Bool(matches!(r.source, Source::Contract(_)))),
        // one condition per piece: a screen or a list test of a REST resource, a screen of a contract's
        ("restScreen".into(), Value::Bool(matches!(r.source, Source::Rest { .. }) && r.screen.is_some())),
        ("restList".into(), Value::Bool(matches!(r.source, Source::Rest { .. }) && r.actions.iter().any(|a| a == "list"))),
        ("contractScreen".into(), Value::Bool(matches!(r.source, Source::Contract(_)) && r.screen.is_some())),
        ("paged".into(), Value::Bool(r.page.is_some())),
        // what listing takes: a page, unless the API answers the whole list at once
        ("listParam".into(), s(if r.page.is_some() || r.source == Source::Db { "page: int = 1" } else { "" })),
        ("listArg".into(), s(if r.page.is_some() || r.source == Source::Db { "page" } else { "" })),
    ]);
    if let Source::Rest { base, path } = &r.source {
        m.insert("path".into(), s(path));
        if let Some(b) = base {
            m.insert("baseUrl".into(), s(b));
        }
    }
    if let Some((page, items)) = &r.page {
        m.insert("Page".into(), s(&page.name));
        m.insert("items".into(), s(items));
    }
    let mut models: Vec<&Model> = r.models.iter().collect();
    if let Some((page, _)) = &r.page {
        models.push(page);
    }
    // what a list shows of each item: its `name`, else its first text, else its key
    let label = main.fields.iter().find(|f| f.name == "name").or_else(|| main.fields.iter().find(|f| f.ty == "string" && !f.optional)).map(|f| f.name.clone()).unwrap_or_else(|| "id".into());
    let text = main.fields.iter().any(|f| f.name == label && f.ty == "string" && !f.optional);
    // a view writes a text label as it is, anything else inside a text
    m.insert("labelText".into(), Value::Bool(text));
    m.insert("label".into(), s(label));
    let sample = sample_of(name, &models, 0);
    m.insert("sample".into(), s(&sample));
    if let Some((page, _)) = &r.page {
        // an empty page: what a test's mock answers
        m.insert("pageSample".into(), s(sample_of(&page.name, &models, 0)));
    }
    m.insert(
        "models".into(),
        Value::List(
            models
                .iter()
                .enumerate()
                .map(|(i, md)| Value::Map(BTreeMap::from([("Model".into(), s(&md.name)), ("fields".into(), fields_value(&md.fields)), ("main".into(), Value::Bool(i == 0))])))
                .collect(),
        ),
    );
    if let Source::Contract(c) = &r.source {
        contract_values(&mut m, r, c);
    }
    let mut acts = BTreeMap::new();
    let mut list = Vec::new();
    for a in &r.actions {
        acts.insert(a.clone(), Value::Bool(true));
        let usecase = match a.as_str() {
            "list" => format!("List{plural}"),
            "get" => format!("Get{name}"),
            "search" => format!("Search{plural}"),
            "create" => format!("Create{name}"),
            "update" => format!("Update{name}"),
            _ => format!("Delete{name}"),
        };
        let alias = camel(&usecase);
        // the repository method that does it: the contract's own name (`delete` → `remove`)
        let method = match &r.source {
            Source::Contract(c) => c.methods.iter().find(|(x, _)| x == a).map(|(_, m)| m.clone()).unwrap_or_else(|| a.clone()),
            _ => a.clone(),
        };
        list.push(Value::Map(BTreeMap::from([
            ("method".into(), s(method)),
            ("action".into(), s(a)),
            ("UseCase".into(), s(&usecase)),
            ("alias".into(), s(alias)),
            ("is".into(), Value::Map(BTreeMap::from([(a.clone(), Value::Bool(true))]))),
        ])));
    }
    m.insert("actions".into(), Value::Map(acts));
    m.insert("each_action".into(), Value::List(list));
    if let Some(screen) = &r.screen {
        m.insert("screen".into(), s(screen));
        m.insert("Screen".into(), s(scaffold::pascal(screen)));
    }
    Value::Map(m)
}

/// The values of a contract's resource (`--source contract:<name>`): what the contract already declares, the input's
/// fields for a form, and samples that keep their rules.
fn contract_values(m: &mut BTreeMap<String, Value>, r: &Resource, c: &Contract) {
    let main = &r.models[0];
    m.insert("Repository".into(), s(&c.repository));
    m.insert("Error".into(), s(format!("{}Error", scaffold::pascal(&c.name))));
    m.insert("Input".into(), s(&c.input.name));
    m.insert("connection".into(), s(&c.name));
    m.insert("inputFields".into(), fields_value(&c.input.fields));
    // the fields the form fills from the item it changes
    let shared: Vec<Field> = c.input.fields.iter().filter(|f| main.fields.iter().any(|x| x.name == f.name)).cloned().collect();
    m.insert("formFields".into(), fields_value(&shared));
    let (param, arg, call) = c.list.clone().unwrap_or_default();
    m.insert("listParam".into(), s(param));
    m.insert("listArg".into(), s(arg));
    m.insert("listCall".into(), s(call));
    // what a list shows under each item: the next text after its label
    let label = match m.get("label") {
        Some(Value::Str(l)) => l.clone(),
        _ => String::new(),
    };
    if let Some(sub) = main.fields.iter().find(|f| f.ty == "string" && !f.optional && f.name != label) {
        m.insert("subtitle".into(), s(&sub.name));
    }
    // a value of the input and of the item with the same texts, so a test's mock answers what it was given; the
    // second and third are what an integration test writes and changes
    let values = |variant: usize| -> Vec<(String, String)> { c.input.fields.iter().filter(|f| !f.optional).map(|f| (f.name.clone(), field_sample(f, variant))).collect() };
    let call = |ty: &str, vals: &[(String, String)]| format!("{ty}({})", vals.iter().map(|(n, v)| format!("{n} = {v}")).collect::<Vec<_>>().join(", "));
    let first = values(0);
    m.insert("inputSample".into(), s(call(&c.input.name, &first)));
    m.insert("formSample".into(), s(call(&format!("{}Form", r.name), &first)));
    let item: Vec<(String, String)> = main
        .fields
        .iter()
        .filter(|f| !f.optional)
        .map(|f| (f.name.clone(), first.iter().find(|(n, _)| *n == f.name).map(|(_, v)| v.clone()).unwrap_or_else(|| field_sample(f, 0))))
        .collect();
    m.insert("itemSample".into(), s(call(&r.name, &item)));
    let entries = |variant: usize| -> Value {
        Value::List(
            c.input.fields.iter().filter(|f| !f.optional).filter_map(|f| Some(Value::Map(BTreeMap::from([("label".into(), s(title(&f.name))), ("text".into(), s(typed(f, variant)?))])))).collect(),
        )
    };
    m.insert("created".into(), entries(2));
    let label_field = c.input.fields.iter().find(|f| f.name == label);
    let text = |variant: usize| label_field.map(|f| valid_text(&f.name, &f.rules, variant)).unwrap_or_default();
    m.insert("createdLabel".into(), s(text(2)));
    m.insert("changedLabel".into(), s(text(3)));
    m.insert("labelTitle".into(), s(title(&label)));
}

/// Everything `gen usecase` writes from: a use case the project declares, or one that only calls a repository method.
#[derive(Debug, Clone)]
pub struct UseCase {
    pub name: String,
    pub component: String,
    /// The parameters of `exec` as written (`id: int, input: Order`) and their names.
    pub params: String,
    pub args: Vec<String>,
    /// The two types of its `Result<error, value>`.
    pub error: String,
    pub value: String,
    /// `exec` is asynchronous (it uses `~`): what calls it writes `~` too.
    pub awaits: bool,
    /// The repository method it calls, when `gen` writes the use case: (repository, method, it answers a `Result`).
    pub calls: Option<(String, String, bool)>,
    pub route: Option<Route>,
}

/// A route: `POST orders/{id}/cancel` is the verb, the controller's prefix and the path under it.
#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    pub verb: String,
    pub prefix: String,
    pub path: String,
    /// The controller's name for the facade it calls (`app`, or the one an existing controller writes).
    pub app: String,
}

impl Route {
    /// The controller of the route's prefix: `order-items` → `OrderItemsController`.
    pub fn controller(&self) -> String {
        format!("{}Controller", scaffold::pascal(&scaffold::snake(&self.prefix)))
    }
}

pub const VERBS: &[&str] = &["get", "post", "put", "patch", "delete"];

/// `Result<Error, <string, int>>` → (`Error`, `<string, int>`).
pub fn result_parts(ty: &str) -> Option<(String, String)> {
    let inner = ty.strip_prefix("Result<")?.strip_suffix('>')?;
    let mut depth = 0;
    for (i, c) in inner.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            ',' if depth == 0 => return Some((inner[..i].trim().to_string(), inner[i + 1..].trim().to_string())),
            _ => {}
        }
    }
    None
}

/// `POST orders/{id}/cancel` → the route; every `{name}` of its path must be a parameter of the use case.
pub fn parse_route(text: &str, args: &[String]) -> Result<Route, String> {
    let form = "--route \"<GET|POST|PUT|PATCH|DELETE> <prefix>[/<path>]\" (\"POST orders/{id}/cancel\")";
    let (verb, path) = text.trim().split_once(' ').ok_or(form)?;
    let verb = verb.to_lowercase();
    if !VERBS.contains(&verb.as_str()) {
        return Err(format!("'{verb}' is not a verb: {form}"));
    }
    let path = path.trim().trim_matches('/');
    let (prefix, rest) = path.split_once('/').unwrap_or((path, ""));
    if prefix.is_empty() || prefix.contains('{') {
        return Err(format!("the first segment of a route is its controller's prefix: {form}"));
    }
    for name in rest.split('{').skip(1).filter_map(|s| s.split('}').next()) {
        if !args.iter().any(|a| a == name) {
            let takes = if args.is_empty() { "nothing".to_string() } else { args.join(", ") };
            return Err(format!("the route names {{{name}}}, which the use case does not take (it takes: {takes})"));
        }
    }
    Ok(Route { verb, prefix: prefix.to_string(), path: rest.to_string(), app: "app".into() })
}

/// The values every template of `gen usecase` reads (the backend platform's platform.toml lists them).
pub fn usecase_context(u: &UseCase) -> Value {
    let mut m = BTreeMap::from([
        ("UseCase".into(), s(&u.name)),
        ("alias".into(), s(camel(&u.name))),
        ("component".into(), s(&u.component)),
        ("Component".into(), s(scaffold::pascal(&u.component))),
        ("params".into(), s(&u.params)),
        ("args".into(), s(u.args.join(", "))),
        ("error".into(), s(&u.error)),
        ("value".into(), s(&u.value)),
        ("async".into(), Value::Bool(u.awaits)),
    ]);
    if let Some((repository, method, result)) = &u.calls {
        m.insert("Repository".into(), s(repository));
        m.insert("method".into(), s(method));
        // which use case is written: the method's own Result, a Stream passed on (ADR-synapsis-0008), or its plain
        // answer inside an Ok
        let which = if *result {
            "result"
        } else if u.value.starts_with("Stream<") {
            "stream"
        } else {
            "plain"
        };
        m.insert(which.into(), Value::Bool(true));
    }
    if let Some(r) = &u.route {
        m.insert("route".into(), Value::Bool(true));
        m.insert("verb".into(), s(&r.verb));
        m.insert("prefix".into(), s(&r.prefix));
        m.insert("path".into(), s(&r.path));
        m.insert("Controller".into(), s(r.controller()));
        m.insert("app".into(), s(&r.app));
    }
    Value::Map(m)
}

/// The value at a dotted path of the context (`actions.list`).
fn lookup<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(v, |cur, key| match cur {
        Value::Map(m) => m.get(key),
        _ => None,
    })
}

fn merged(base: &Value, item: &Value) -> Value {
    match (base, item) {
        (Value::Map(a), Value::Map(b)) => {
            let mut m = a.clone();
            m.extend(b.clone());
            Value::Map(m)
        }
        _ => base.clone(),
    }
}

/// The files the platform's `[[generators.<what>]]` write for this context: (path, text, merge).
pub fn plan(d: &Dialect, what: &str, ctx: &Value) -> Result<Vec<(PathBuf, String, bool)>, String> {
    let pieces = d.generators.get(what).ok_or_else(|| format!("the {} platform has no `gen {what}` ([[generators.{what}]] in its platform.toml)", d.platform.as_deref().unwrap_or("?")))?;
    let mut out = Vec::new();
    for p in pieces {
        if let Some(w) = &p.when
            && !lookup(ctx, w).is_some_and(Value::truthy)
        {
            continue;
        }
        let items: Vec<Value> = match &p.each {
            Some(list) => match lookup(ctx, list) {
                Some(Value::List(items)) => items.iter().map(|i| merged(ctx, i)).collect(),
                _ => Vec::new(),
            },
            None => vec![ctx.clone()],
        };
        for item in items {
            let name = p.name.render(&item).trim().to_string();
            let place = d.layout.get(&p.kind).ok_or_else(|| format!("no [layout] place for '{}'", p.kind))?;
            let screen = lookup(&item, "screen").map(|v| match v { Value::Str(s) => s.clone(), _ => String::new() }).unwrap_or_else(|| "widgets".into());
            let component = lookup(&item, "component").map(|v| match v { Value::Str(s) => s.clone(), _ => String::new() }).unwrap_or_default();
            let rel = place.replace("{component}", &component).replace("{screen}", &screen).replace("{file}", &scaffold::snake(&name));
            // the canonical layout of `nuclear fmt` (a template's sections leave blank lines behind)
            let text = p.template.render(&item);
            let text = nuclear_syntax::fmt::format(&text).unwrap_or(text);
            out.push((PathBuf::from(rel), text, p.merge));
        }
    }
    Ok(out)
}

/// What a file declares, without bodies: each declaration's head and its members' heads (a field, a method, a
/// state model's line), so an agent knows what it can call without reading the file. A test file gives its class.
pub fn outline(text: &str) -> Vec<String> {
    let test = text.lines().any(|l| l.trim_start().starts_with("@test(") || l.trim_start().starts_with("@widget(") || l.trim_start().starts_with("@states("));
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with("//") && !l.trim_start().starts_with('@') && !l.starts_with("use "))
        .filter(|l| !l.starts_with(' ') || (!test && l.starts_with("  ") && !l.starts_with("   ")))
        .map(|l| l.trim_end().trim_end_matches(" =").to_string())
        .collect()
}

/// The members of a generated file: each one is its decorators, its head line and its body.
fn members(text: &str) -> Vec<Vec<&str>> {
    let mut out: Vec<Vec<&str>> = Vec::new();
    // the open member already has its head: the next line at the members' indent opens another
    let mut headed = true;
    for l in text.lines().filter(|l| l.starts_with("  ") && !l.trim().is_empty()) {
        let at_member = !l.starts_with("   ");
        if at_member && headed {
            out.push(Vec::new());
            headed = false;
        }
        headed |= at_member && !l.trim_start().starts_with('@');
        if let Some(m) = out.last_mut() {
            m.push(l);
        }
    }
    out
}

/// Writes the planned files: a new file as it is; an existing one is kept, except a `merge` one (a facade, a
/// controller) that gets the members it does not have yet (an alias; a route with its decorator and its body), told
/// by their head line. Returns what happened to each file.
pub fn write(root: &Path, files: &[(PathBuf, String, bool)]) -> std::io::Result<Vec<(String, &'static str)>> {
    files.iter().try_for_each(|(rel, _, _)| scaffold::inside(rel))?;
    let mut report = Vec::new();
    for (rel, text, merge) in files {
        let p = root.join(rel);
        let shown = rel.to_string_lossy().replace('\\', "/");
        if p.exists() {
            if !merge {
                report.push((shown, "kept"));
                continue;
            }
            let mut have = std::fs::read_to_string(&p)?;
            let head = |m: &Vec<&str>| m.iter().find(|l| !l.trim_start().starts_with('@')).unwrap_or(&m[0]).trim().to_string();
            let missing: Vec<Vec<&str>> = members(text).into_iter().filter(|m| !have.contains(&head(m))).collect();
            if missing.is_empty() {
                report.push((shown, "kept"));
                continue;
            }
            if !have.ends_with('\n') {
                have.push('\n');
            }
            for m in missing {
                // a member of several lines stands apart, an alias follows the others
                if m.len() > 1 {
                    have.push('\n');
                }
                for l in m {
                    have.push_str(l);
                    have.push('\n');
                }
            }
            std::fs::write(&p, have)?;
            report.push((shown, "added to"));
            continue;
        }
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&p, text)?;
        report.push((shown, "created"));
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spec_gives_its_example_answer_and_its_url() {
        let spec = "The model:\n\nGET https://example.com/api/character\n\n{\n  \"results\": [\n    {\n      \"id\": 1,\n      \"episode\": [\n        \"a\",\n        // ...\n      ]\n    },\n    // ...\n  ]\n}\n";
        assert_eq!(spec_url(spec).as_deref(), Some("https://example.com/api/character"));
        let json = spec_json(spec).expect("the example parses");
        assert_eq!(json["results"][0]["episode"][0], "a");
    }


    #[test]
    fn an_outline_is_the_heads_without_bodies() {
        let text = "// A use case.\nusecase A(r: R)\n  @state(X.y)\n  exec(id: int) Result<E, X>\n    ~r.f(id)\n";
        assert_eq!(outline(text), ["usecase A(r: R)", "  exec(id: int) Result<E, X>"]);
        assert_eq!(outline("T\n  @test(\"a\")\n  a()\n    expect(1)\n"), ["T"]);
    }

    #[test]
    fn rules_follow_the_type_and_samples_keep_them() {
        let f = parse_fields("email:string@email@maxLength(255)@unique code?:string@minLength(8) name:string@maxLength(3)").unwrap();
        assert_eq!((f[0].ty.as_str(), f[0].rules.clone()), ("string", vec!["email".to_string(), "maxLength(255)".into(), "unique".into()]));
        assert!(f[1].optional && f[1].name == "code");
        assert!(parse_fields("email:@email").is_err());
        assert_eq!(valid_text("email", &f[0].rules, 1), "ben@example.com");
        assert_eq!(valid_text("code", &f[1].rules, 0).len(), 8);
        assert_eq!(valid_text("name", &f[2].rules, 0), "Ana");
        // every basic type has a value for a test, and what a person types of it in a form (a checkbox: nothing)
        let d = parse_fields("at:DateTime done:boolean note:any count:int").unwrap();
        assert_eq!(field_sample(&d[0], 0), "DateTime.utc(2026, 1, 15, 9, 30)");
        assert_eq!(field_sample(&d[2], 0), "\"note\"");
        assert!(BASIC.iter().all(|t| !sample(t, "x").is_empty()));
        assert_eq!(json_sample(&parse_fields("price:bigdouble").unwrap()[0], 0), "\"1.5\"");
        assert_eq!(d.iter().map(|f| typed(f, 0)).collect::<Vec<_>>(), [Some("2026-01-15 09:30".into()), None, None, Some("1".into())]);
    }

    #[test]
    fn plurals_and_fields() {
        assert_eq!(plural("Character"), "Characters");
        assert_eq!(plural("Category"), "Categories");
        assert_eq!(plural("Box"), "Boxes");
        let f = parse_fields("id:int air_date:string origin:Origin? tags:string[]").unwrap();
        assert_eq!(f[1].name, "airDate");
        assert!(f[2].optional && f[2].ty == "Origin");
        assert!(parse_fields("id").is_err());
        let named = parse_fields("phone?:string").unwrap();
        assert_eq!((named[0].name.as_str(), named[0].ty.as_str(), named[0].optional), ("phone", "string", true));
    }

    #[test]
    fn an_example_answer_gives_the_models_and_the_page() {
        let json: Json = serde_json::from_str(r#"{"info":{"count":826,"pages":42,"next":"x","prev":null},"results":[{"id":1,"name":"Rick","origin":{"name":"Earth","url":""},"location":{"name":"Citadel","url":""},"episode":["a"],"air_date":"x"}]}"#).unwrap();
        let (models, page) = from_json(&json, "Character").unwrap();
        assert_eq!(models[0].name, "Character");
        let names: Vec<&str> = models.iter().map(|m| m.name.as_str()).collect();
        assert!(names.contains(&"CharacterOrigin") && names.contains(&"CharacterLocation"), "{names:?}");
        assert!(models[0].fields.iter().any(|f| f.name == "airDate" && f.ty == "string"));
        assert!(models[0].fields.iter().any(|f| f.name == "episode" && f.ty == "string[]"));
        let (page, key) = page.unwrap();
        assert_eq!((page.name.as_str(), key.as_str()), ("CharacterPage", "results"));
        assert!(page.fields.iter().any(|f| f.name == "info" && f.ty == "CharacterPageInfo"));
        assert!(page.fields.iter().any(|f| f.name == "results" && f.ty == "Character[]"));
    }

    /// A page under another key (The One API's `docs`) is still a page; an item with a list of objects is not.
    #[test]
    fn a_page_is_told_by_its_neighbours_not_by_the_name_of_its_list() {
        let json: Json = serde_json::from_str(r#"{"docs":[{"_id":"5cf5805fb53e011a64671582","name":"The Fellowship Of The Ring"}],"total":3,"limit":1000,"offset":0,"page":1,"pages":1}"#).unwrap();
        let (models, page) = from_json(&json, "Book").unwrap();
        assert_eq!(models[0].name, "Book");
        assert_eq!(models[0].fields[0].name, "id");
        assert_eq!((models[0].fields[0].ty.as_str(), models[0].fields[0].key.as_deref()), ("string", Some("_id")));
        let (page, key) = page.unwrap();
        assert_eq!((page.name.as_str(), key.as_str()), ("BookPage", "docs"));
        assert!(page.fields.iter().any(|f| f.name == "docs" && f.ty == "Book[]"));
        assert!(page.fields.iter().any(|f| f.name == "pages" && f.ty == "int"));
        let item: Json = serde_json::from_str(r#"{"id":1,"name":"Rick","count":2,"episodes":[{"id":1,"name":"Pilot"}]}"#).unwrap();
        let (models, page) = from_json(&item, "Character").unwrap();
        assert!(page.is_none());
        assert!(models[0].fields.iter().any(|f| f.name == "episodes" && f.ty == "CharacterEpisodes[]"));
    }

    #[test]
    fn a_route_is_a_verb_a_prefix_and_a_path_of_the_parameters() {
        let args = vec!["id".to_string(), "input".to_string()];
        let r = parse_route("POST /orders/{id}/cancel", &args).unwrap();
        assert_eq!((r.verb.as_str(), r.prefix.as_str(), r.path.as_str()), ("post", "orders", "{id}/cancel"));
        assert_eq!(parse_route("get orders", &[]).unwrap().path, "");
        assert!(parse_route("POST orders/{order}", &args).unwrap_err().contains("{order}"));
        assert!(parse_route("FETCH orders", &args).is_err());
        assert!(parse_route("GET {id}", &args).is_err());
        assert_eq!(result_parts("Result<Error, <string, int>>"), Some(("Error".into(), "<string, int>".into())));
        assert_eq!(result_parts("Page<Order>"), None);
    }

    /// A merge adds a whole member, told by its head: a route whose bare `@get` the file already writes keeps its own.
    #[test]
    fn a_merge_adds_whole_members() {
        let root = std::env::temp_dir().join(format!("synapsis-merge-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let file = PathBuf::from("orders_controller.nuc");
        std::fs::write(root.join(&file), "controller OrdersController(app: OrdersAppComponent)\n  @get\n  list() Result<Error, Order[]>\n    ~app.listOrders()\n").unwrap();
        let new = "controller OrdersController(app: OrdersAppComponent)\n  @get\n  list() Result<Error, Order[]>\n    ~app.listOrders()\n\n  @get\n  countOrders() Result<Error, int>\n    ~app.countOrders()\n";
        let report = write(&root, &[(file.clone(), new.into(), true)]).unwrap();
        assert_eq!(report[0].1, "added to");
        let have = std::fs::read_to_string(root.join(&file)).unwrap();
        assert!(have.ends_with("    ~app.listOrders()\n\n  @get\n  countOrders() Result<Error, int>\n    ~app.countOrders()\n"), "{have}");
        assert_eq!(write(&root, &[(file, new.into(), true)]).unwrap()[0].1, "kept");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_spec_table_gives_the_fields_or_says_what_is_missing() {
        let spec = "Key\tType\tDescription\nid\tint\tThe id.\nname\tstring\tThe name.\nepisode\tarray (urls)\tEpisodes.\n";
        let m = from_spec(spec, "Character").unwrap();
        assert_eq!(m.fields.len(), 3);
        assert_eq!(m.fields[2].ty, "string[]");
        let with_object = format!("{spec}origin\tobject\tName and link.\n");
        assert!(from_spec(&with_object, "Character").unwrap_err().contains("--from-json"));
    }
}
