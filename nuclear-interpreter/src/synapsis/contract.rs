//! The contract of the project the interpreter runs and its OpenAPI document: what the app serves at
//! `/.nuclear/contract.json`, `/.nuclear/openapi.json` and `/openapi.json`. They are made by the language's own
//! crate from the platform alone (`contract::of_platform`): the interpreter has no dialect.
#![cfg(not(target_family = "wasm"))]

use nuclear_transpile::contract::{Platform, of_platform, openapi};
use nuclear_transpile::project::{self, Manifest};
use std::path::Path;

/// The kinds of the backend platform, from its contract.
fn kinds() -> Vec<String> {
    let contract = include_str!("../../../nuclear-synapsis-framework/platforms/backend/platform.toml");
    let table: toml::Table = contract.parse().unwrap_or_default();
    match table.get("platform").and_then(|platform| platform.get("kinds")) {
        Some(toml::Value::Array(kinds)) => kinds.iter().filter_map(|k| k.as_str().map(str::to_string)).collect(),
        _ => Vec::new(),
    }
}

/// The contract of the project in `root`.
pub fn of(root: &Path) -> serde_json::Value {
    // the app's name and version: `app(name = ..., version = ...)` of config.nuc, or the folder's name
    let mut manifest = Manifest::infer(root, "", "");
    if let Ok(text) = std::fs::read_to_string(root.join(project::CONFIG_FILE)) {
        let (config, _) = project::read_config(&text, &[project::APP_SECTION.to_string()]);
        for (name, value) in config.get(project::APP_SECTION).into_iter().flatten() {
            match name.as_str() {
                "name" => manifest.name = value.clone(),
                "version" => manifest.version = value.clone(),
                _ => {}
            }
        }
    }
    let kinds = kinds();
    let kinds: Vec<&str> = kinds.iter().map(String::as_str).collect();
    let folder_kind = |path: &str| Some(super::folder_kind(path)).filter(|kind| !kind.is_empty()).map(str::to_string);
    let platform =
        Platform { name: "backend", kinds: &kinds, folder_kind: &folder_kind, skip: &["build", project::CONFIG_FILE] };
    of_platform(root, &manifest.name, &manifest.version, &platform)
}

/// The contract and the OpenAPI document of the project, as the texts the app serves.
pub fn documents(root: &Path) -> (String, String) {
    let contract = of(root);
    (contract.to_string(), openapi(&contract).to_string())
}
