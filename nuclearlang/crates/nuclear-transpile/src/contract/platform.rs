//! The contract of a project read without a dialect: for what runs Nuclear itself, which has the platform and no
//! target. It is a version of its own: `contract` (the transpiler's, with its dialect) is not changed by it, and
//! both say the same of a project, but for the dialect's name (tests/projects.rs).
use std::collections::BTreeMap;
use std::path::Path;

use nuclear_diag::Diagnostic;
use nuclear_syntax::ast::Item;
use serde_json::{Map, Value, json};

use super::{
    Lines, api, call_args, callee, config_lists, env_uses, guard, has_verbs, mcp_server, model, named_or_first,
    published,
};
use crate::project;

/// What a platform says of a project, with no dialect: its name, its kinds, and where a file's kind comes from.
pub struct Platform<'a> {
    /// `backend`, `web`, `mobile`.
    pub name: &'a str,
    /// The words that are kinds of the platform (`controller`, `model`).
    pub kinds: &'a [&'a str],
    /// The kind of a file by its folder (`components/store/domain/models/x` is a `model`), when it has one.
    pub folder_kind: &'a dyn Fn(&str) -> Option<String>,
    /// The folders and files, from the project's root, that are not its sources (`build`, `config.nuc`).
    pub skip: &'a [&'a str],
}

/// The contract of the project in `root`, as `contract` makes it, with no dialect (`"dialect": null`).
pub fn of_platform(root: &Path, app: &str, version: &str, platform: &Platform) -> Value {
    let mut models = Map::new();
    let mut controllers = Map::new();
    let mut repositories = Map::new();
    let mut events = Map::new();
    let mut mcp = Map::new();
    let mut web_socket = Value::Null;
    let mut guards = Vec::new();
    let mut env: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
    let backend = platform.name == "backend";
    let client = matches!(platform.name, "web" | "mobile");
    let skipped = |rel: &Path| platform.skip.iter().any(|s| rel.starts_with(s));
    // the first of `skip` is the folder of what was built: its files are not listed at all
    let built = root.join(platform.skip.first().copied().unwrap_or("build"));
    for rel in project::sources(root, &built) {
        if skipped(&rel) {
            continue;
        }
        let Ok(source) = std::fs::read_to_string(root.join(&rel)) else { continue };
        let parsed = nuclear_syntax::parse(&source);
        if parsed.diagnostics.iter().any(Diagnostic::is_error) {
            continue;
        }
        let path = rel.with_extension("").to_string_lossy().replace('\\', "/");
        let component = path.strip_prefix("components/").and_then(|r| r.split('/').next()).unwrap_or("").to_string();
        let default_kind = (platform.folder_kind)(&path);
        let lines = Lines::new(&source, &parsed.file.comments);
        let file = rel.to_string_lossy().replace('\\', "/");
        for u in env_uses(&parsed.file).0 {
            let v = env.entry(u.name.clone()).or_insert_with(|| {
                let mut m = Map::new();
                m.insert("name".into(), u.name.clone().into());
                m.insert("required".into(), false.into());
                m.insert("client".into(), client.into());
                m.insert("uses".into(), Value::Array(Vec::new()));
                m
            });
            match u.default {
                Some(d) if !v.contains_key("default") => {
                    v.insert("default".into(), d.into());
                }
                None => {
                    v.insert("required".into(), true.into());
                }
                _ => {}
            }
            if let Some(Value::Array(uses)) = v.get_mut("uses") {
                uses.push(json!({ "file": file, "line": lines.line(u.span.start) }));
            }
        }
        for item in &parsed.file.items {
            let Item::Decl(d) = item else { continue };
            let kind = d.words.iter().find(|w| platform.kinds.contains(&w.name.as_str())).map(|w| w.name.clone());
            let kind = kind.or_else(|| default_kind.clone()).unwrap_or_default();
            if backend {
                published(d, &component, &mut events);
            }
            match kind.as_str() {
                "model" | "entity" | "event" => {
                    models.insert(d.name.name.clone(), model(d, &lines));
                }
                "controller" => {
                    controllers.insert(d.name.name.clone(), api(d, &lines, &component, true));
                }
                "mcp" if backend => {
                    mcp.insert(d.name.name.clone(), mcp_server(d, &lines, &component));
                }
                "appConfig" if backend => {
                    for (field, value) in config_lists(d) {
                        match field.as_str() {
                            "guards" => guards = value.iter().map(guard).collect(),
                            "connections" => {
                                if let Some(ws) = value.iter().find(|c| callee(c) == Some("WebSocketServer")) {
                                    let path = call_args(ws)
                                        .and_then(|a| named_or_first(Some(a), "path"))
                                        .unwrap_or_else(|| "ws".into());
                                    web_socket = format!("/{}", path.trim_matches('/')).into();
                                }
                            }
                            _ => {}
                        }
                    }
                }
                "repository" if !backend && has_verbs(d) => {
                    repositories.insert(d.name.name.clone(), api(d, &lines, &component, false));
                }
                _ => {}
            }
        }
    }
    let several = mcp.len() > 1;
    for m in mcp.values_mut() {
        if let Value::Object(m) = m {
            let path = if several { format!("/mcp/{}", m["name"].as_str().unwrap_or_default()) } else { "/mcp".into() };
            m.insert("path".into(), path.into());
        }
    }
    let transports: Value = if web_socket.is_null() { json!(["http"]) } else { json!(["http", "websocket"]) };
    for c in controllers.values_mut() {
        if let Value::Object(m) = c {
            m.insert("transports".into(), transports.clone());
        }
    }
    let mut out = json!({
        "app": app,
        "version": version,
        "platform": platform.name,
        "dialect": Value::Null,
        "models": models,
        "controllers": controllers,
        "repositories": repositories,
    });
    out["env"] = env
        .into_values()
        .map(|mut v| {
            if v.contains_key("default") {
                v.insert("required".into(), false.into());
            }
            Value::Object(v)
        })
        .collect();
    if backend {
        out["webSocket"] = web_socket;
        out["guards"] = Value::Array(guards);
        out["events"] = Value::Object(events);
        out["mcp"] = Value::Object(mcp);
    }
    out
}
