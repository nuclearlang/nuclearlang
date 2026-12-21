//! `nuclear gen docs`: the documents a project's code already says, written from it. A project's README (its
//! commands with their real address, what it serves or shows), the map in `docs/02-architecture/overview.md` and, in
//! a workspace, the workspace's README. Each goes between `<!-- nuclear:<name> -->` markers: what the user wrote
//! around them stays. The texts are templates (`code_generator/context/generated/`).

use std::path::Path;

use nuclear_codegen::context;
use nuclear_transpile::project::Manifest;

use super::{loader, projects, workspace};

/// Writes the sections of the project at `root` and, when it is in a workspace, the workspace's README. `about`:
/// what the project is, in a sentence or two (its AGENTS.md's first line when that is still a TODO).
pub fn command(root: &Path, about: Option<&str>) -> Result<Vec<String>, String> {
    let m = Manifest::read(root).map_err(|e| e.to_string())?;
    let about = about.map(str::trim).filter(|a| !a.is_empty());
    let (summary, values) = project_values(root, &m, about)?;
    let mut written = Vec::new();
    put(root, "README.md", "readme", &context::fill(context::generated("readme"), &values))?;
    written.push("README.md".to_string());
    let overview = "docs/02-architecture/overview.md";
    put(root, overview, "map", &context::fill(context::generated("map"), &[("summary", summary)]))?;
    written.push(overview.to_string());
    if let Some(a) = about {
        let agents = root.join("AGENTS.md");
        let todo = "TODO(user): one or two sentences: what it is, for whom, and the problem it solves.";
        if let Ok(text) = std::fs::read_to_string(&agents)
            && text.contains(todo)
        {
            std::fs::write(&agents, text.replacen(todo, a, 1)).map_err(|e| e.to_string())?;
            written.push("AGENTS.md".into());
        }
    }
    if let Some(ws) = workspace::find(root) {
        let w = workspace::load(&ws)?;
        let mut apps = Vec::new();
        for app in &w.apps {
            let at = ws.join(&app.folder);
            let Ok(m) = Manifest::read(&at) else { continue };
            apps.push(format!("## [{}]({}/README.md) ({})\n\n{}", app.folder, app.folder, app.platform, commands(&at, &m).join("\n")));
        }
        let text = context::fill(context::generated("workspace"), &[("name", w.name.clone()), ("about", w.description.clone()), ("apps", apps.join("\n\n"))]);
        put(&ws, "README.md", "workspace", &text)?;
        written.push(ws.join("README.md").display().to_string());
    }
    Ok(written)
}

/// A template's values: `{{key}}` → its text.
type Values = Vec<(&'static str, String)>;

/// The summary of what the code has and the values of the README.
fn project_values(root: &Path, m: &Manifest, about: Option<&str>) -> Result<(String, Values), String> {
    let d = loader().load(&m.dialect).0.ok_or_else(|| format!("dialect '{}' could not be loaded", m.dialect))?;
    let platform = m.platform.clone().unwrap_or_default();
    let mut parts = Vec::new();
    if platform == "backend" {
        let c = nuclear_transpile::contract::contract(root, m, &d);
        let mut rows = vec!["| Verb | Path | Answers | Name |".to_string(), "|---|---|---|---|".into()];
        for (_, ctl) in c["controllers"].as_object().into_iter().flatten() {
            let base = ctl["path"].as_str().unwrap_or("").trim_matches('/');
            for r in ctl["routes"].as_array().into_iter().flatten() {
                let path = r["path"].as_str().unwrap_or("").trim_matches('/');
                let full = [base, path].iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join("/");
                rows.push(format!("| {} | `/{full}` | `{}` | {} |", r["verb"].as_str().unwrap_or("").to_uppercase(), r["returns"].as_str().unwrap_or(""), r["name"].as_str().unwrap_or("")));
            }
        }
        if rows.len() > 2 {
            parts.push(format!("### Endpoints\n\n{}\n\nThe whole API: `GET /openapi.json`.", rows.join("\n")));
        }
    }
    let all = nuclear_transpile::map::inventory(root, m, &d);
    let mut screens = vec!["| Route | Screen | Component |".to_string(), "|---|---|---|".into()];
    for x in all.iter().filter(|x| ["stateless", "stateful", "page"].contains(&x.kind.as_str())) {
        let text = std::fs::read_to_string(root.join(&x.file)).unwrap_or_default();
        if let Some(route) = text.split("route = \"").nth(1).and_then(|r| r.split('"').next()) {
            screens.push(format!("| `{route}` | {} | {} |", x.name, x.component));
        }
    }
    if screens.len() > 2 {
        parts.push(format!("### Screens\n\n{}", screens.join("\n")));
    }
    let mut components: std::collections::BTreeMap<&str, std::collections::BTreeMap<&str, Vec<&str>>> = Default::default();
    for x in all.iter().filter(|x| !x.component.is_empty()) {
        components.entry(&x.component).or_default().entry(&x.kind).or_default().push(&x.name);
    }
    if !components.is_empty() {
        let lines: Vec<String> = components
            .iter()
            .map(|(c, kinds)| format!("- `{c}`: {}", kinds.iter().map(|(k, names)| format!("{k} {}", names.join(", "))).collect::<Vec<_>>().join("; ")))
            .collect();
        parts.push(format!("### Components\n\n{}", lines.join("\n")));
    }
    let backends = nuclear_transpile::contract::declared(root, &d);
    if !backends.is_empty() {
        let lines: Vec<String> = backends.iter().map(|(n, s)| format!("- `{n}`: `{s}` (its models and repositories in `contracts/{n}/`; the connection `{n}`)")).collect();
        parts.push(format!("### Backends\n\n{}", lines.join("\n")));
    }
    // the test classes, not their helpers
    let tests: Vec<String> = all
        .iter()
        .filter(|x| (x.file.starts_with("test/") || x.file.starts_with("integration_test/")) && x.name.starts_with(|c: char| c.is_uppercase()))
        .map(|x| format!("- `{}`: {}", x.file, x.name))
        .collect();
    if !tests.is_empty() {
        parts.push(format!("### Tests\n\n{}", tests.join("\n")));
    }
    let summary = parts.join("\n\n");
    let stack = d.chain.join(" → ");
    let values = vec![
        ("name", m.name.clone()),
        ("about", about.map(str::to_string).unwrap_or_default()),
        ("platform", platform),
        ("dialect", m.dialect.clone()),
        ("stack", stack),
        ("commands", commands(root, m).join("\n")),
        ("summary", summary.clone()),
    ];
    Ok((summary, values))
}

/// The commands that run and test the project, with its real address.
fn commands(root: &Path, m: &Manifest) -> Vec<String> {
    let url = projects::here(root).and_then(|e| e["url"].as_str().map(str::to_string));
    match m.platform.as_deref() {
        Some("backend") => {
            let at = url.map(|u| format!(" (it answers at {u}; its API: {u}/openapi.json)")).unwrap_or_default();
            vec![
                "- Install: `nuclear install`".into(),
                format!("- Run: `nuclear run`{at}"),
                "- Tests: `nuclear test`".into(),
                "- Check: `nuclear check`".into(),
            ]
        }
        Some("mobile") => {
            let mut out = vec![
                "- Run on a device or an emulator: `nuclear run` (`nuclear devices` lists them)".to_string(),
                "- Tests: `nuclear test`".into(),
            ];
            if root.join("integration_test").is_dir() {
                out.push("- Integration tests, with the backend running: `nuclear test --integration -- -d linux`".into());
            }
            if root.join("contracts").is_dir() {
                out.push("- The backend's address: `nuclear env set API_URL http://<address>:<port>/`, or the app's settings".into());
            }
            out.extend([
                "- Check and analyze: `nuclear check`, `nuclear analyze`".into(),
                "- Release APK: `nuclear build apk` (`build/app/build/app/outputs/flutter-apk/app-release.apk`)".into(),
            ]);
            out
        }
        _ => {
            let at = url.map(|u| format!(" (at {u})")).unwrap_or_default();
            vec!["- Install: `nuclear install`".into(), format!("- Run: `nuclear run`{at}"), "- Tests: `nuclear test`".into(), "- Check: `nuclear check`".into()]
        }
    }
}

/// Puts `text` between the file's `<!-- nuclear:<marker> -->` markers: replaced when they are there, added at the
/// end when they are not, the whole file when there is none.
fn put(root: &Path, file: &str, marker: &str, text: &str) -> Result<(), String> {
    let path = root.join(file);
    let (start, end) = (format!("<!-- nuclear:{marker} -->"), format!("<!-- /nuclear:{marker} -->"));
    let section = format!("{start}\n{}\n{end}\n", text.trim_end());
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let new = match (old.find(&start), old.find(&end)) {
        (Some(a), Some(b)) if a < b => format!("{}{section}{}", &old[..a], old[b + end.len()..].trim_start_matches('\n')),
        _ if old.trim().is_empty() => section,
        _ => format!("{}\n\n{section}", old.trim_end()),
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, new).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_section_is_replaced_between_its_markers_and_the_rest_stays() {
        let dir = std::env::temp_dir().join(format!("nuclear-docs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        super::put(&dir, "README.md", "readme", "first").unwrap();
        let mine = format!("{}\nMine.\n", std::fs::read_to_string(dir.join("README.md")).unwrap());
        std::fs::write(dir.join("README.md"), &mine).unwrap();
        super::put(&dir, "README.md", "readme", "second").unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("README.md")).unwrap(), "<!-- nuclear:readme -->\nsecond\n<!-- /nuclear:readme -->\nMine.\n");
        std::fs::write(dir.join("other.md"), "# Mine\n").unwrap();
        super::put(&dir, "other.md", "map", "x").unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("other.md")).unwrap(), "# Mine\n\n<!-- nuclear:map -->\nx\n<!-- /nuclear:map -->\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
