//! Projects: several `.nuc` files transpiled together (nuclearlang/docs/07-reference/projects.md).

use nuclear_dialect::Loader;
use nuclear_transpile::project::{self, Manifest};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
fn loader(extra: Option<&Path>) -> Loader {
    Loader::of(extra.into_iter().map(Path::to_path_buf).collect(), &[nuclear_dialect::Home::tree()])
}

/// `rel` (a file or folder) in the folder of the working tree that has it: the language's, a dialect's, a platform's.
fn tree(rel: &str) -> PathBuf {
    let roots = std::iter::once(PathBuf::from(ROOT)).chain(nuclear_dialect::Home::tree().roots());
    roots.map(|r| r.join(rel)).find(|p| p.exists()).unwrap_or_else(|| panic!("{rel} is not in the working tree"))
}

/// The golden output of an example: `examples/expected/<name>` of the same source root.
fn expected_of(project: &Path) -> PathBuf {
    project.parent().unwrap().parent().unwrap().join("expected").join(project.file_name().unwrap())
}

/// Every project of examples/projects/<name>/ and the Synapsis example against examples/expected/<name>/.
/// A Synapsis project has only .nuc files: without nuclear.toml it is a flutter project named like its folder.
#[test]
fn projects_match_expected_output() {
    let update = std::env::var("UPDATE_GOLDEN").is_ok();
    let mut failures = Vec::new();
    let dir = PathBuf::from(ROOT).join("examples/projects");
    let mut roots: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("nuclear.toml").is_file())
        .collect();
    for example in [
        "examples-flutter-dialect/clean-flutter-project",
        "examples-flutter-dialect/genkit-assistant",
        "examples-flutter-dialect/notifications_app",
        "examples-fastapi/rick_api",
        "examples-fastapi/mcp_tools",
        "examples-backend/tasks_api",
        // one project on real databases, with every backend dialect (checks/database-check)
        "examples-backend/store_api",
        "examples-web/characters",
        "examples-web/tasks_live",
        // the apps of the onboardings: made only by the tools (the website runs their commands again)
        "onboarding/todos_app",
        "onboarding/todos_api",
        "onboarding/todos_web",
        // the apps the lessons of Nuclear University leave (docs/05-standards/tutorials.md)
        "university/todos_app_lessons",
        "university/todos_api_lessons",
        "university/todos_web_lessons",
    ] {
        roots.push(tree(&format!("examples/{example}")));
    }
    roots.sort();
    // projects are found as the editor finds them: nuclear.toml, or the `[project] marker` of a dialect
    let dialects: Vec<_> = ["dart", "flutter", "react"].iter().map(|n| loader(None).load(n).0.unwrap()).collect();
    for root in roots {
        let (found, manifest) = Manifest::find(&root.join("main.nuc"), &dialects).unwrap();
        assert_eq!(found, root);
        let manifest = manifest.unwrap();
        // config.nuc names the platform and the dialect (ADR-synapsis-0002); the output is the dialect's
        match manifest.platform.as_deref() {
            Some("mobile") => assert_eq!((manifest.dialect.as_str(), manifest.out.as_str()), ("flutter", "build/app")),
            Some("backend") => assert!(["fastapi", "nestjs"].contains(&manifest.dialect.as_str()), "{}", root.display()),
            Some("web") => assert_eq!((manifest.dialect.as_str(), manifest.out.as_str()), ("react", "build/app")),
            None => assert!(root.join("nuclear.toml").is_file(), "{}", root.display()),
            other => panic!("{}: platform {other:?}", root.display()),
        }
        let (d, report) = loader(None).load(&manifest.dialect);
        let d = d.unwrap_or_else(|| panic!("{}: {:#?}", root.display(), report.diags));
        let out = project::build(&root, &manifest, &d);
        for f in &out.files {
            let errors: Vec<_> = f.diagnostics.iter().filter(|x| x.is_error()).collect();
            assert!(errors.is_empty(), "{}: {errors:#?}", f.source_path.display());
        }
        let expected = expected_of(&root);
        let all: Vec<(String, String)> = out
            .files
            .iter()
            .filter(|f| !f.out_path.is_empty())
            .map(|f| (f.out_path.clone(), f.code.clone()))
            .chain(out.generated.clone())
            .collect();
        // an expected file the build no longer produces is a failure too (a dialect key that stopped working)
        if !update {
            let produced: HashSet<String> =
                all.iter().map(|(r, _)| r.clone()).chain(out.copies.iter().map(|(r, _)| r.clone())).collect();
            let mut pending = vec![expected.clone()];
            while let Some(d) = pending.pop() {
                for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        pending.push(p);
                    } else {
                        let rel = p.strip_prefix(&expected).unwrap().to_string_lossy().replace('\\', "/");
                        if !produced.contains(&rel) {
                            failures.push(format!("{rel} is expected but no longer generated"));
                        }
                    }
                }
            }
        }
        for (rel, code) in all {
            let path = expected.join(&rel);
            if update {
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(&path, &code).unwrap();
                continue;
            }
            let want = std::fs::read_to_string(&path).unwrap_or_default();
            if want != code {
                failures.push(format!("{} differs from {}:\n--- got ---\n{code}", rel, path.display()));
            }
        }
        // binary assets (images) are copied as they are
        for (rel, source) in &out.copies {
            let path = expected.join(rel);
            if update {
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::copy(source, &path).unwrap();
            } else if std::fs::read(&path).ok() != std::fs::read(source).ok() {
                failures.push(format!("{rel} is not copied to {}", path.display()));
            }
        }
    }
    assert!(failures.is_empty(), "{}\n(run UPDATE_GOLDEN=1 cargo test to accept)", failures.join("\n\n"));
}

/// ADR-synapsis-0002: the backend example is the platform's Nuclear, so the same files build with every backend dialect
/// (`tools/fastapi-check/check.sh` and `tools/nestjs-check/check.sh` then run each output's checks).
#[test]
fn backend_example_builds_with_every_backend_dialect() {
    let example = tree("examples/examples-backend/tasks_api");
    assert_eq!(Manifest::read(&example).unwrap().platform.as_deref(), Some("backend"));
    for dialect in ["nestjs", "fastapi"] {
        // the same files, with `config.nuc` naming this dialect (the manifest check wants them to agree)
        let root = std::env::temp_dir().join(format!("nuclear-conformance-{}-{dialect}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        copy_tree(&example, &root);
        let config = std::fs::read_to_string(root.join("config.nuc")).unwrap();
        std::fs::write(root.join("config.nuc"), config.replace("dialect = \"nestjs\"", &format!("dialect = \"{dialect}\""))).unwrap();
        let manifest = Manifest::read(&root).unwrap();
        assert_eq!(manifest.dialect, dialect);
        let (d, report) = loader(None).load(dialect);
        let d = d.unwrap_or_else(|| panic!("{dialect}: {:#?}", report.diags));
        let out = project::build(&root, &manifest, &d);
        for f in &out.files {
            let errors: Vec<_> = f.diagnostics.iter().filter(|x| x.is_error()).collect();
            assert!(errors.is_empty(), "{dialect}: {}: {errors:#?}", f.source_path.display());
        }
        let main = if dialect == "fastapi" { "app/main.py" } else { "src/main.ts" };
        assert!(out.generated.iter().any(|(p, _)| p == main), "{dialect}: no {main}");
        // the project card: what the editors read to know the platform, dialect and kinds of the project
        project::write_metadata(&root, &manifest, &d).unwrap();
        let card: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(root.join(project::METADATA_FILE)).unwrap()).unwrap();
        assert_eq!(card["platform"], "backend");
        assert_eq!(card["dialect"], dialect);
        assert_eq!(card["kinds"]["controller"], "platform:backend");
        assert!(card["plugins"].as_array().unwrap().iter().any(|p| p == "sqlite"), "{card}");
    }
}

/// ADR-synapsis-0006: a backend's build writes its contract; a client that declares it gets the models and repositories
/// generated, and a change in the backend breaks the client's build with the field's name.
#[test]
fn a_client_builds_from_the_backend_contract_and_sees_drift() {
    let tmp = std::env::temp_dir().join(format!("nuclear-contracts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let api = tmp.join("tasks_api");
    let app = tmp.join("tasks_app");
    let (api_src, app_src) = (tree("examples/examples-backend/tasks_api"), tree("examples/examples-flutter-dialect/tasks_app"));
    copy_tree(&api_src, &api);
    copy_tree(&app_src, &app);
    let _ = std::fs::remove_dir_all(app.join("contracts"));
    // a route that takes simple parameters beside its model
    let controller = api.join("components/tasks/api/projects_controller.nuc");
    let mut routes = std::fs::read_to_string(&controller).unwrap();
    routes.push_str("\n  @post(\"{id}/copy\")\n  copy(id: int, session: string, input: NewProject, times: int = 1) Result<Error, Project>\n    ~tasks.addProject(input)\n");
    std::fs::write(&controller, routes).unwrap();
    std::fs::write(
        app.join("config.nuc"),
        // the copy's contract is the copied backend next to it, wherever the example points to
        std::fs::read_to_string(app.join("config.nuc"))
            .unwrap()
            .lines()
            .map(|l| if l.starts_with("contracts(") { "contracts(tasks_api = \"../tasks_api\")" } else { l })
            .collect::<Vec<_>>()
            .join("\n"),
    )
    .unwrap();
    // the backend: build + card writes .nuclear/contract.json and openapi.json
    let (nest, _) = loader(None).load("nestjs");
    let nest = nest.unwrap();
    let api_manifest = Manifest::read(&api).unwrap();
    project::write_metadata(&api, &api_manifest, &nest).unwrap();
    let contract: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(api.join(".nuclear/contract.json")).unwrap()).unwrap();
    assert_eq!(contract["models"]["Task"]["key"], "id");
    let routes = contract["controllers"]["TasksController"]["routes"].as_array().unwrap();
    let one = routes.iter().find(|r| r["name"] == "one").unwrap();
    assert_eq!(one["params"][0]["in"], "path");
    // ADR-synapsis-0007/0008: the transports, the guards (never a token's value) and the events it publishes
    assert_eq!(contract["webSocket"], "/ws");
    assert_eq!(contract["controllers"]["TasksController"]["transports"], serde_json::json!(["http", "websocket"]));
    assert_eq!(contract["guards"], serde_json::json!([{ "guard": "noOrigin" }, { "guard": "token", "header": "X-Tasks-Token" }]));
    assert_eq!(contract["controllers"]["ProjectsController"]["guards"], serde_json::json!([{ "guard": "token", "header": "Authorization" }]));
    assert_eq!(
        contract["events"]["tasks.created"],
        serde_json::json!({ "component": "tasks", "payload": "<string, any>", "fields": ["id", "title"] })
    );
    let openapi: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(api.join(".nuclear/openapi.json")).unwrap()).unwrap();
    assert!(openapi["paths"]["/tasks/{id}"]["get"].is_object(), "{openapi}");
    // the same contract whatever the backend dialect
    let (fast, _) = loader(None).load("fastapi");
    let mut with_fastapi = nuclear_transpile::contract::contract(&api, &api_manifest, &fast.unwrap());
    let mut with_nest = contract.clone();
    for c in [&mut with_fastapi, &mut with_nest] {
        c.as_object_mut().unwrap().remove("dialect");
    }
    assert_eq!(with_fastapi, with_nest);
    // the client: the build generates contracts/tasks_api/ and compiles against it
    let (flutter, _) = loader(None).load("flutter");
    let flutter = flutter.unwrap();
    let app_manifest = Manifest::read(&app).unwrap();
    let out = project::build(&app, &app_manifest, &flutter);
    let errors: Vec<_> = out.files.iter().flat_map(|f| f.diagnostics.iter().filter(|d| d.is_error())).collect();
    assert!(errors.is_empty(), "{errors:#?}");
    assert!(app.join("contracts/tasks_api/models/task.nuc").is_file());
    assert!(app.join("contracts/tasks_api/tasks_repository.nuc").is_file());
    // a route's model parameter is the request's body itself, never a field named like the parameter
    let repo = std::fs::read_to_string(app.join("contracts/tasks_api/tasks_repository.nuc")).unwrap();
    assert!(repo.contains("create(@body input: NewTask)"), "{repo}");
    // its simple parameters go where the route reads them, the URL, whatever the method
    let copy = contract["controllers"]["ProjectsController"]["routes"].as_array().unwrap().iter().find(|r| r["name"] == "copy").unwrap();
    let places: Vec<&str> = copy["params"].as_array().unwrap().iter().map(|p| p["in"].as_str().unwrap()).collect();
    assert_eq!(places, ["path", "query", "body", "query"]);
    let repo = std::fs::read_to_string(app.join("contracts/tasks_api/projects_repository.nuc")).unwrap();
    assert!(repo.contains("copy(id: int, @query session: string, @body input: NewProject, @query times: int = 1)"), "{repo}");
    // drift: the backend renames a field, the client's use of it fails at build time
    let entity = api.join("components/tasks/data/entities/task.nuc");
    std::fs::write(&entity, std::fs::read_to_string(&entity).unwrap().replace("  done: boolean = false", "  completed: boolean = false")).unwrap();
    project::write_metadata(&api, &api_manifest, &nest).unwrap();
    let usecase = app.join("components/tasks/domain/usecases/add_task_usecase.nuc");
    std::fs::write(
        &usecase,
        "usecase AddTaskUseCase\n  (tasks: TasksRepository)\n\n  exec(title: string) Result<TasksApiError, Task>\n    saved = ~tasks.create(input = NewTask(title = title))\n    Log.d(\"created\", data = {\"done\": saved.done})\n    Ok(saved)\n",
    )
    .unwrap();
    let out = project::build(&app, &app_manifest, &flutter);
    let messages: Vec<String> = out.files.iter().flat_map(|f| f.diagnostics.iter().filter(|d| d.is_error()).map(|d| d.message.clone())).collect();
    assert!(messages.iter().any(|m| m.contains("done")), "{messages:#?}");
    let _ = std::fs::remove_dir_all(&tmp);
}

/// ADR-backend-0001: the rules of the relation decorators (`[decorators.fields]` of the backend platform) are N0308, the same
/// in both backend dialects, also when the dialect writes names in snake_case (fastapi).
#[test]
fn relation_decorators_have_rules() {
    let example = tree("examples/examples-backend/tasks_api");
    for dialect in ["nestjs", "fastapi"] {
        let tmp = std::env::temp_dir().join(format!("nuclear-relations-{dialect}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        copy_tree(&example, &tmp);
        let (d, _) = loader(None).load(dialect);
        let d = d.unwrap();
        let errors = |root: &std::path::Path| -> Vec<String> {
            let out = project::build(root, &Manifest::read(root).unwrap(), &d);
            out.files
                .iter()
                .flat_map(|f| f.diagnostics.iter().filter(|x| x.code.id == "N0308").map(|x| x.message.clone()))
                .collect()
        };
        assert!(errors(&tmp).is_empty(), "{dialect}: {:#?}", errors(&tmp));
        let task = tmp.join("components/tasks/data/entities/task.nuc");
        let src = std::fs::read_to_string(&task).unwrap();
        let broken = src
            .replace("  project?: Project\n  projectId?: int\n", "  project: Project\n")
            .replace("@manyToMany(inverse = \"tasks\")\n  @joinTable()", "@manyToMany(inverse = \"items\")");
        std::fs::write(&task, broken).unwrap();
        let found = errors(&tmp);
        for want in ["the field is optional", "add the field `projectId`", "names no field of Tag", "@joinTable"] {
            assert!(found.iter().any(|m| m.contains(want)), "{dialect}: no '{want}' in {found:#?}");
        }
        // N0309: a removed decorator is an error that says what replaces it, never silently dropped
        let tag = tmp.join("components/tasks/data/entities/tag.nuc");
        std::fs::write(&tag, std::fs::read_to_string(&tag).unwrap().replace("@primary(generated = true)", "@generated()")).unwrap();
        let out = project::build(&tmp, &Manifest::read(&tmp).unwrap(), &d);
        let n0309: Vec<String> =
            out.files.iter().flat_map(|f| f.diagnostics.iter().filter(|x| x.code.id == "N0309").map(|x| x.message.clone())).collect();
        assert!(n0309.iter().any(|m| m.contains("@primary(generated = true)")), "{dialect}: {n0309:#?}");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

/// N0230: a repository works on an entity the project declares (its name without `Repository`, or the argument of
/// `@repository`); one of another API (`@repository(path = ...)`) works on none. In both backend dialects.
#[test]
fn a_repository_works_on_an_entity_of_the_project() {
    let example = tree("examples/examples-backend/tasks_api");
    for dialect in ["nestjs", "fastapi"] {
        let tmp = std::env::temp_dir().join(format!("nuclear-works-on-{dialect}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        copy_tree(&example, &tmp);
        let (d, _) = loader(None).load(dialect);
        let d = d.unwrap();
        let errors = |root: &std::path::Path| -> Vec<String> {
            let out = project::build(root, &Manifest::read(root).unwrap(), &d);
            out.files
                .iter()
                .flat_map(|f| f.diagnostics.iter().filter(|x| x.code.id == "N0230").map(|x| x.message.clone()))
                .collect()
        };
        assert!(errors(&tmp).is_empty(), "{dialect}: {:#?}", errors(&tmp));
        let folder = tmp.join("components/tasks/data/repositories");
        std::fs::write(folder.join("archive.nuc"), "@repository(Task)\nrepository Archive\n").unwrap();
        assert!(errors(&tmp).is_empty(), "{dialect}: {:#?}", errors(&tmp));
        std::fs::write(folder.join("invoicerepository.nuc"), "repository Invoicerepository\n").unwrap();
        std::fs::write(folder.join("archive.nuc"), "@repository(Tsk)\nrepository Archive\n").unwrap();
        let found = errors(&tmp);
        assert_eq!(found.len(), 2, "{dialect}: {found:#?}");
        assert!(found.iter().any(|m| m.contains("works on 'Invoicerepository', which is no entity")), "{dialect}: {found:#?}");
        assert!(found.iter().any(|m| m.contains("works on 'Tsk'") && m.contains("did you mean 'Task'?")), "{dialect}: {found:#?}");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

/// ADR-lang-0015 on the backend: an exact field is an exact column (`@column(precision, scale)` only on a `bigdouble`, a
/// key is never one), its validation bounds take its type, and the OpenAPI document gives it as a text with a pattern.
#[test]
fn exact_fields_are_exact_columns_and_texts_in_json() {
    let example = tree("examples/examples-backend/tasks_api");
    for dialect in ["nestjs", "fastapi"] {
        let tmp = std::env::temp_dir().join(format!("nuclear-exact-{dialect}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        copy_tree(&example, &tmp);
        let entity = tmp.join("components/tasks/data/entities/price.nuc");
        let model = tmp.join("components/tasks/domain/models/new_price.nuc");
        let config = tmp.join("config.nuc");
        std::fs::write(&config, std::fs::read_to_string(&config).unwrap().replace("dialect = \"nestjs\"", &format!("dialect = \"{dialect}\""))).unwrap();
        std::fs::write(&entity, "@entity(\"prices\")\nPrice()\n  @primary(generated = true)\n  id: int\n  code: bigint = 5\n  @column(precision = 20, scale = 4)\n  amount: bigdouble\n").unwrap();
        std::fs::write(&model, "NewPrice\n  @max(12345678901234567890123)\n  code: bigint\n  @min(0.1)\n  amount: bigdouble\n").unwrap();
        let (d, _) = loader(None).load(dialect);
        let d = d.unwrap();
        let manifest = Manifest::read(&tmp).unwrap();
        let out = project::build(&tmp, &manifest, &d);
        let errors: Vec<String> = out.files.iter().flat_map(|f| f.diagnostics.iter().filter(|x| x.is_error()).map(|x| x.message.clone())).collect();
        assert!(errors.is_empty(), "{dialect}: {errors:#?}");
        let code = |name: &str| out.files.iter().find(|f| f.out_path.ends_with(name)).map(|f| f.code.clone()).unwrap();
        let ext = if dialect == "nestjs" { "ts" } else { "py" };
        let (price, new_price) = (code(&format!("/price.{ext}")), code(&format!("/new_price.{ext}")));
        let wants: &[(&str, &str)] = if dialect == "nestjs" {
            &[
                (&price, "DataType.DECIMAL(20, 4), allowNull: false, ...exactColumn('amount', 20, 4)"),
                (&price, "DataType.BIGINT, allowNull: false, defaultValue: exactText(5n), ...exactColumn('code')"),
                (&new_price, "@MaxExact(12345678901234567890123n)"),
                (&new_price, "@MinExact(BigDouble.of('0.1'))"),
            ]
        } else {
            &[
                (&price, "amount: Mapped[BigDouble] = column(precision=20, scale=4)"),
                (&price, "code: Mapped[BigInt] = column(default=5)"),
                (&new_price, "code: Annotated[BigInt, Le(12345678901234567890123)]"),
                (&new_price, "amount: Annotated[BigDouble, Ge(Decimal(\"0.1\"))]"),
            ]
        };
        for (text, want) in wants {
            assert!(text.contains(want), "{dialect}: no {want} in\n{text}");
        }
        // the OpenAPI document: a text with the pattern of its type, its default its text
        project::write_metadata(&tmp, &manifest, &d).unwrap();
        let openapi: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(tmp.join(".nuclear/openapi.json")).unwrap()).unwrap();
        let schemas = &openapi["components"]["schemas"];
        assert_eq!(schemas["Price"]["properties"]["code"], serde_json::json!({ "type": "string", "pattern": "^[+-]?[0-9]+$", "default": "5" }), "{schemas}");
        assert_eq!(schemas["NewPrice"]["properties"]["amount"]["pattern"], "^[+-]?[0-9]+(\\.[0-9]+)?([eE][+-]?[0-9]+)?$");
        assert!(schemas["NewPrice"]["properties"]["amount"].get("minimum").is_none(), "{schemas}");
        // N0308: precision and scale are a bigdouble's; a key is a whole number or a text
        std::fs::write(&entity, "@entity(\"prices\")\nPrice()\n  @primary(generated = true)\n  id: bigint\n  @column(scale = 2)\n  name: string\n").unwrap();
        let out = project::build(&tmp, &manifest, &d);
        let found: Vec<String> = out.files.iter().flat_map(|f| f.diagnostics.iter().filter(|x| x.code.id == "N0308").map(|x| x.message.clone())).collect();
        for want in ["`scale` is for a field of type bigdouble", "the field's type is one of int, string"] {
            assert!(found.iter().any(|m| m.contains(want)), "{dialect}: no '{want}' in {found:#?}");
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

/// ADR-lang-0015 on the clients: a contract with exact fields gives a mobile and a web client models whose fields are
/// `bigint` / `bigdouble` (never `string`), their bounds and defaults literals of that type; their JSON is a text both
/// ways, read with the language's rule.
#[test]
fn a_client_of_a_contract_with_exact_fields_gets_exact_fields() {
    let tmp = std::env::temp_dir().join(format!("nuclear-exact-client-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let api = tmp.join("store_api");
    copy_tree(&tree("examples/examples-backend/store_api"), &api);
    std::fs::write(
        api.join("components/store/domain/models/new_balance.nuc"),
        "NewBalance\n  @max(12345678901234567890123)\n  serial: bigint\n  @min(0.1)\n  amount: bigdouble\n  rate: bigdouble = 1.5\n",
    )
    .unwrap();
    let (nest, _) = loader(None).load("nestjs");
    project::write_metadata(&api, &Manifest::read(&api).unwrap(), &nest.unwrap()).unwrap();
    let contract: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(api.join(".nuclear/contract.json")).unwrap()).unwrap();
    for (dialect, app_src, ext) in
        [("flutter", "examples/examples-flutter-dialect/tasks_app", "dart"), ("react", "examples/examples-web/tasks_live", "ts")]
    {
        let (d, _) = loader(None).load(dialect);
        let d = d.unwrap();
        let files = nuclear_transpile::contract::generate("store_api", &contract, &d);
        let text = |name: &str| files.iter().find(|(p, _)| p.ends_with(name)).map(|(_, t)| t.clone()).unwrap();
        let new_balance = text("models/new_balance.nuc");
        assert!(new_balance.contains("  serial: bigint\n") && new_balance.contains("  rate: bigdouble = 1.5\n"), "{new_balance}");
        if d.consumed_decorators.contains("min") {
            assert!(new_balance.contains("  @max(12345678901234567890123)\n  serial") && new_balance.contains("  @min(0.1)\n"), "{new_balance}");
        }
        assert!(text("models/balance.nuc").contains("  amount: bigdouble\n"));
        assert!(text("balances_repository.nuc").contains("balancesAtLeast(amount: bigdouble) Result<StoreApiError, Balance[]>"));
        // the client builds with it: the models read and write the texts
        let app = tmp.join(dialect);
        copy_tree(&tree(app_src), &app);
        let config = std::fs::read_to_string(app.join("config.nuc")).unwrap();
        let config: Vec<String> = config
            .lines()
            .map(|l| if l.starts_with("contracts(") { "contracts(store_api = \"../store_api\")".to_string() } else { l.to_string() })
            .collect();
        std::fs::write(app.join("config.nuc"), config.join("\n") + "\n").unwrap();
        let _ = std::fs::remove_dir_all(app.join("contracts"));
        nuclear_transpile::contract::install(&app, "store_api", &contract, &d).unwrap();
        let out = project::build(&app, &Manifest::read(&app).unwrap(), &d);
        let errors: Vec<String> = out
            .files
            .iter()
            // the models (a web client has no `Page` yet: a paged route of the contract is the roadmap's)
            .filter(|f| f.out_path.contains("store_api") && f.out_path.contains("models"))
            .flat_map(|f| f.diagnostics.iter().filter(|x| x.is_error()).map(|x| x.message.clone()))
            .collect();
        assert!(errors.is_empty(), "{dialect}: {errors:#?}");
        let model = out.files.iter().find(|f| f.out_path.ends_with(&format!("/balance.{ext}"))).map(|f| f.code.clone()).unwrap();
        let wants: &[&str] = if dialect == "flutter" {
            &["  @BigIntJson()\n  final BigInt serial;", "  @BigDoubleJson()\n  final Decimal amount;"]
        } else {
            &["serial: BigInt(exactText(json['serial'], 'bigint'))", "amount: BigDouble.of(exactText(json['amount'], 'bigdouble'))", "serial: String(this.serial)"]
        };
        for want in wants {
            assert!(model.contains(want), "{dialect}: no {want} in\n{model}");
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
}

/// Root rule 16 for the exact numbers: a lambda given to a state builder for one of its states takes that state's type,
/// so a `bigdouble` it shows is written with the language's text (`2.0`), never the target's own (`2`), also when the
/// state model is in another file.
#[test]
fn a_state_builder_lambda_takes_its_state_type() {
    let tmp = std::env::temp_dir().join(format!("nuclear-builder-lambda-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let api = tmp.join("tasks_api");
    let app = tmp.join("tasks_app");
    copy_tree(&tree("examples/examples-backend/tasks_api"), &api);
    copy_tree(&tree("examples/examples-flutter-dialect/tasks_app"), &app);
    let (nest, _) = loader(None).load("nestjs");
    project::write_metadata(&api, &Manifest::read(&api).unwrap(), &nest.unwrap()).unwrap();
    let config = std::fs::read_to_string(app.join("config.nuc")).unwrap();
    let config: Vec<&str> = config.lines().map(|l| if l.starts_with("contracts(") { "contracts(tasks_api = \"../tasks_api\")" } else { l }).collect();
    std::fs::write(app.join("config.nuc"), config.join("\n") + "\n").unwrap();
    let dir = app.join("components/tasks/presentation/prices");
    std::fs::create_dir_all(dir.join("managers")).unwrap();
    std::fs::create_dir_all(dir.join("state_models")).unwrap();
    std::fs::create_dir_all(app.join("components/tasks/domain/models")).unwrap();
    std::fs::write(app.join("components/tasks/domain/models/price.nuc"), "Price\n  amount: bigdouble\n").unwrap();
    std::fs::write(dir.join("state_models/prices_state.nuc"), "PricesState\n  (full: Price[], loading: boolean)\n").unwrap();
    std::fs::write(
        dir.join("managers/prices_manager.nuc"),
        "@stateModel(PricesState)\nstatemanager PricesManager\n  @state(PricesState.full)\n  load() Price[]\n    [Price(amount = 2.0)]\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("prices_screen.nuc"),
        "@screen(route = \"/prices\", providers = [PricesManager])\nstateless PricesScreen\n  build(context: BuildContext) Widget\n    PricesStateBuilder<PricesManager>(\n      loading = () => Text(\"...\"),\n      full = (items) => ListView(children = items.map((p) => Text(\"price ${p.amount}\"))),\n    )\n",
    )
    .unwrap();
    let (d, _) = loader(None).load("flutter");
    let d = d.unwrap();
    let out = project::build(&app, &Manifest::read(&app).unwrap(), &d);
    let errors: Vec<String> = out.files.iter().flat_map(|f| f.diagnostics.iter().filter(|x| x.is_error()).map(|x| x.message.clone())).collect();
    assert!(errors.is_empty(), "{errors:#?}");
    let screen = out.files.iter().find(|f| f.out_path.ends_with("/prices_screen.dart")).map(|f| f.code.clone()).unwrap();
    assert!(screen.contains("Text('price ${_decText(p.amount)}')"), "{screen}");
    let _ = std::fs::remove_dir_all(&tmp);
}

/// `state_value` (N0216): a method with `@state(Model.field)` gives what the field holds, and nothing for a boolean
/// field; the boolean state is set by a method without body, called once the Result is handled.
#[test]
fn a_state_method_gives_what_its_state_holds() {
    let tmp = std::env::temp_dir().join(format!("nuclear-state-value-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let api = tmp.join("tasks_api");
    let app = tmp.join("tasks_app");
    copy_tree(&tree("examples/examples-backend/tasks_api"), &api);
    copy_tree(&tree("examples/examples-flutter-dialect/tasks_app"), &app);
    let (nest, _) = loader(None).load("nestjs");
    project::write_metadata(&api, &Manifest::read(&api).unwrap(), &nest.unwrap()).unwrap();
    let config = std::fs::read_to_string(app.join("config.nuc")).unwrap();
    let config: Vec<&str> = config.lines().map(|l| if l.starts_with("contracts(") { "contracts(tasks_api = \"../tasks_api\")" } else { l }).collect();
    std::fs::write(app.join("config.nuc"), config.join("\n") + "\n").unwrap();
    let dir = app.join("components/tasks/presentation/probe");
    std::fs::create_dir_all(dir.join("managers")).unwrap();
    std::fs::create_dir_all(dir.join("state_models")).unwrap();
    std::fs::write(dir.join("state_models/probe_state.nuc"), "ProbeState\n  (full: string[], ok: boolean, loading: boolean)\n").unwrap();
    let (d, _) = loader(None).load("flutter");
    let d = d.unwrap();
    let errors = |manager: &str| -> Vec<String> {
        std::fs::write(dir.join("managers/probe_manager.nuc"), format!("@stateModel(ProbeState)\nstatemanager ProbeManager\n{manager}")).unwrap();
        let out = project::build(&app, &Manifest::read(&app).unwrap(), &d);
        out.files.iter().flat_map(|f| f.diagnostics.iter().filter(|x| x.is_error()).map(|x| format!("{} {}", x.code.id, x.message))).collect()
    };
    let wrong = errors("  @state(ProbeState.ok)\n  probe() string[]\n    [\"x\"]\n");
    assert!(wrong.len() == 1 && wrong[0].starts_with("N0216") && wrong[0].contains("state without data"), "{wrong:#?}");
    let wrong = errors("  @state(ProbeState.full)\n  load() int\n    1\n");
    assert!(wrong.len() == 1 && wrong[0].contains("holds string[]") && wrong[0].contains("gives int"), "{wrong:#?}");
    let right = errors("  @state(ProbeState.full)\n  load() string[]\n    [\"x\"]\n\n  @state(ProbeState.ok)\n  connected()\n\n  probe() void\n    connected()\n");
    assert!(right.is_empty(), "{right:#?}");
    let _ = std::fs::remove_dir_all(&tmp);
}

/// What the analyzer of the target would warn, said by check on the .nuc: a `!` on a local the `if` above proved not
/// null (N0121), and the screen's context reached after a `~` of its method (N0229), not after a check of `mounted`.
#[test]
fn a_needless_bang_and_the_context_after_a_wait() {
    let tmp = std::env::temp_dir().join(format!("nuclear-context-gap-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let api = tmp.join("tasks_api");
    let app = tmp.join("tasks_app");
    copy_tree(&tree("examples/examples-backend/tasks_api"), &api);
    copy_tree(&tree("examples/examples-flutter-dialect/tasks_app"), &app);
    let (nest, _) = loader(None).load("nestjs");
    project::write_metadata(&api, &Manifest::read(&api).unwrap(), &nest.unwrap()).unwrap();
    let config = std::fs::read_to_string(app.join("config.nuc")).unwrap();
    let config: Vec<&str> = config.lines().map(|l| if l.starts_with("contracts(") { "contracts(tasks_api = \"../tasks_api\")" } else { l }).collect();
    std::fs::write(app.join("config.nuc"), config.join("\n") + "\n").unwrap();
    let dir = app.join("components/tasks/presentation/probe");
    std::fs::create_dir_all(dir.join("managers")).unwrap();
    std::fs::create_dir_all(dir.join("state_models")).unwrap();
    std::fs::write(dir.join("state_models/probe_state.nuc"), "ProbeState\n  (full: string[], loading: boolean)\n").unwrap();
    std::fs::write(dir.join("managers/probe_manager.nuc"), "@stateModel(ProbeState)\nstatemanager ProbeManager\n  @state(ProbeState.full)\n  load() string[]\n    [\"x\"]\n").unwrap();
    let screen = "@screen(route = \"/probe\", providers = [ProbeManager])\nstateless ProbeScreen\n  build(context: BuildContext) Widget\n    Text(\"x\")\n\n  \
        named(context: BuildContext, name: string?) string\n    if name != null\n      return name!.trim()\n    \"\"\n\n  \
        waits(context: BuildContext) void\n    ok = ~Popups.confirm(context, \"a\", \"b\")\n    if ok\n      ProbeManager.load()\n\n  \
        checks(context: BuildContext) void\n    ok = ~Popups.confirm(context, \"a\", \"b\")\n    if not context.mounted\n      return\n    if ok\n      ProbeManager.load()\n\n  \
        bare() void\n    ProbeManager.load()\n";
    std::fs::write(dir.join("probe_screen.nuc"), screen).unwrap();
    // a stateful screen's methods have the `context` of its State: `initState` reaches the screen's manager
    let stateful = "@screen(route = \"/probe/:id\", providers = [ProbeManager])\nstateful ProbeDetailScreen(id: string)\n  initState() void\n    ProbeManager.load()\n\n  \
        build(context: BuildContext) Widget\n    Text(id)\n";
    std::fs::write(dir.join("probe_detail_screen.nuc"), stateful).unwrap();
    let (d, _) = loader(None).load("flutter");
    let out = project::build(&app, &Manifest::read(&app).unwrap(), &d.unwrap());
    let said: Vec<String> = out.files.iter().flat_map(|f| f.diagnostics.iter().map(|x| format!("{} {}", x.code.id, x.message))).collect();
    let of = |code: &str| said.iter().filter(|x| x.starts_with(code)).cloned().collect::<Vec<_>>();
    assert!(of("N0121").len() == 1 && of("N0121")[0].contains("write `name`"), "{said:#?}");
    assert!(of("N0229").len() == 1 && of("N0229")[0].contains("`ProbeManager` (through `context`)"), "{said:#?}");
    assert!(of("N0228").len() == 1 && of("N0228")[0].contains("which this method does not have"), "{said:#?}");
    let detail = out.files.iter().find(|f| f.source_path.ends_with("probe_detail_screen.nuc")).map(|f| f.code.clone()).unwrap_or_default();
    assert!(detail.contains("context.read<ProbeManager>().load()"), "{detail}");
    let _ = std::fs::remove_dir_all(&tmp);
}

/// A form's field with a default is no required parameter; a function of a test file named like a word of the
/// generated tests (`start`, as `SynapsisTest.start`) never makes them import the test file (it is not in lib/); a
/// route that answers or takes a map, or answers `any`, gets a sample of it in its test.
#[test]
fn a_form_default_and_a_test_helper() {
    let tmp = std::env::temp_dir().join(format!("nuclear-form-default-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let api = tmp.join("tasks_api");
    let app = tmp.join("tasks_app");
    copy_tree(&tree("examples/examples-backend/tasks_api"), &api);
    copy_tree(&tree("examples/examples-flutter-dialect/tasks_app"), &app);
    let (nest, _) = loader(None).load("nestjs");
    project::write_metadata(&api, &Manifest::read(&api).unwrap(), &nest.unwrap()).unwrap();
    let config = std::fs::read_to_string(app.join("config.nuc")).unwrap();
    let config: Vec<&str> = config.lines().map(|l| if l.starts_with("contracts(") { "contracts(tasks_api = \"../tasks_api\")" } else { l }).collect();
    std::fs::write(app.join("config.nuc"), config.join("\n") + "\n").unwrap();
    let forms = app.join("components/tasks/presentation/list/forms");
    std::fs::create_dir_all(&forms).unwrap();
    std::fs::write(forms.join("task_form.nuc"), "TaskForm\n  id: int = 0\n  @minLength(1)\n  title: string\n").unwrap();
    std::fs::write(app.join("test/helpers_test.nuc"), "start() string = \"x\"\n").unwrap();
    // a route that answers a map, and one that takes a map and answers `any`: their tests get a sample of each
    let repos = app.join("components/tasks/data/repositories");
    std::fs::create_dir_all(&repos).unwrap();
    std::fs::write(
        repos.join("stats_repository.nuc"),
        "@repository(path = \"stats\", connection = \"tasks_api\")\nrepository StatsRepository\n  @get\n  totals() Result<TasksApiError, <string, any>>\n\n  @post\n  record(@body values: <string, any>) Result<TasksApiError, any>\n",
    )
    .unwrap();
    let (d, _) = loader(None).load("flutter");
    let out = project::build(&app, &Manifest::read(&app).unwrap(), &d.unwrap());
    let form = out.files.iter().find(|f| f.out_path.ends_with("/task_form.dart")).map(|f| f.code.clone()).unwrap();
    assert!(form.contains("this.id = 0") && !form.contains("required this.id"), "{form}");
    let tests = out.generated.iter().find(|(p, _)| p.ends_with("synapsis_generated_test.dart")).map(|(_, t)| t.clone()).unwrap();
    assert!(tests.contains("SynapsisTest.start") && !tests.contains("helpers_test"), "{tests}");
    assert!(tests.contains("respondWith(<String, Object?>{});") && tests.contains("record(const {})"), "{tests}");
    assert!(!tests.contains("respondWith()") && !tests.contains("': }"), "a sample left empty: {tests}");
    let _ = std::fs::remove_dir_all(&tmp);
}

/// Copies a project's sources (not its `build/`).
/// Generated code has no warning of its target: an app with no component yet registers nothing, and
/// `flutter analyze` called its injector an unused variable.
#[test]
fn an_app_with_no_component_has_no_unused_injector() {
    let root = std::env::temp_dir().join(format!("nuclear-project-test-{}-empty-app", std::process::id())).join("mobile");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("config")).unwrap();
    std::fs::write(root.join("config.nuc"), "synapsis(platform = \"mobile\", dialect = \"flutter\")\n\napp(name = \"mobile\")\n").unwrap();
    std::fs::write(root.join("main.nuc"), "main() void\n  ~startSynapsis()\n").unwrap();
    std::fs::write(root.join("config/project_config.nuc"), "appConfig ProjectConfig\n  connections: Connection[] = []\n").unwrap();
    let dialects: Vec<_> = ["flutter"].iter().map(|n| loader(None).load(n).0.unwrap()).collect();
    let (_, manifest) = Manifest::find(&root.join("main.nuc"), &dialects).unwrap();
    let out = project::build(&root, &manifest.unwrap(), &dialects[0]);
    let (_, registry) = out.generated.iter().find(|(path, _)| path == "lib/synapsis.g.dart").unwrap();
    assert!(registry.contains("  // ignore: unused_local_variable\n  final di = Synapsis.di;\n}"), "{registry}");
}

/// A project's class named like a class of the target is hidden from the imports that bring that class, and only
/// from them: `Summary` is foundation.dart's, and `hide Summary` on material.dart was a warning of `flutter analyze`
/// in every file of the app.
#[test]
fn a_project_class_is_hidden_only_from_the_libraries_that_export_its_name() {
    let root = std::env::temp_dir().join(format!("nuclear-project-test-{}-hide", std::process::id())).join("mobile");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("components/home/domain/models")).unwrap();
    std::fs::write(root.join("config.nuc"), "synapsis(platform = \"mobile\", dialect = \"flutter\")\n\napp(name = \"mobile\")\n").unwrap();
    std::fs::write(
        root.join("main.nuc"),
        "main() void\n  ~startSynapsis()\n  runApp(App())\n\nstateless App\n  build(context: BuildContext) Widget\n    Text(\"hi\")\n\nnote(text: string) Summary = Summary(text)\n\nfirst() Page = Page(1)\n\nbits() BitField<int>? = null\n",
    )
    .unwrap();
    // `Summary` is a name of foundation.dart alone; `Page` one of widgets.dart
    std::fs::write(root.join("components/home/domain/models/summary.nuc"), "Summary\n  text: string\n").unwrap();
    std::fs::write(root.join("components/home/domain/models/page.nuc"), "Page\n  number: int\n").unwrap();
    let dialects: Vec<_> = ["flutter"].iter().map(|n| loader(None).load(n).0.unwrap()).collect();
    let (_, manifest) = Manifest::find(&root.join("main.nuc"), &dialects).unwrap();
    let out = project::build(&root, &manifest.unwrap(), &dialects[0]);
    let main = out.files.iter().find(|f| f.out_path == "lib/main.dart").unwrap();
    assert!(main.code.contains("import 'package:flutter/widgets.dart' hide Page;"), "{}", main.code);
    // the definitions say every library that exports a name: `Page` is not foundation.dart's
    assert!(main.code.contains("import 'package:flutter/foundation.dart' hide Summary;"), "{}", main.code);
}

fn copy_tree(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let path = entry.path();
        let target = to.join(entry.file_name());
        if path.is_dir() {
            if entry.file_name() != "build" {
                copy_tree(&path, &target);
            }
        } else {
            std::fs::copy(&path, &target).unwrap();
        }
    }
}

/// A temporary project: `files` is (relative path, content); a dialect `arch` extends dart with
/// `dialect_extra`.
fn tmp_project(test: &str, dialect_extra: &str, files: &[(&str, &str)]) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("nuclear-project-test-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dialects = dir.join("dialects");
    std::fs::create_dir_all(dialects.join("arch")).unwrap();
    std::fs::write(
        dialects.join("arch/dialect.toml"),
        format!("[dialect]\nname = \"arch\"\nextends = \"dart\"\n\n{dialect_extra}"),
    )
    .unwrap();
    let root = dir.join("app");
    for (path, content) in
        files.iter().chain([("nuclear.toml", "[project]\nname = \"app\"\ndialect = \"arch\"\n")].iter())
    {
        let p = root.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, content).unwrap();
    }
    (root, dialects)
}

fn build_codes(root: &Path, dialects: &Path) -> Vec<(String, &'static str)> {
    let manifest = Manifest::read(root).unwrap();
    let (d, report) = loader(Some(dialects)).load(&manifest.dialect);
    let d = d.unwrap_or_else(|| panic!("{:#?}", report.diags));
    let out = project::build(root, &manifest, &d);
    out.files
        .iter()
        .flat_map(|f| f.diagnostics.iter().map(move |x| (f.source_path.display().to_string(), x.code.id)))
        .collect()
}

const ARCH: &str = r#"
[names]
globals = ["inject"]

[kinds.usecase]
template = "class {{name}} {\n  {{members}}\n}"
methods = ["exec"]
returns = "Result"

[kinds.appcomponent]
template = "class {{name}} {\n  {{members}}\n}"
alias_via = "inject"

[architecture]
scope = "components"
public = ["appcomponent"]

[architecture.callers]
usecase = ["appcomponent"]
"#;

#[test]
fn a_usecase_is_only_used_from_its_appcomponent() {
    let (root, dialects) = tmp_project(
        "callers",
        ARCH,
        &[
            (
                "components/users/domain/usecases/find_user.nuc",
                "usecase FindUser\n  exec(id: int) Result<int, string>\n    Ok(id)\n",
            ),
            ("components/users/users_component.nuc", "appcomponent UsersComponent\n  find() = FindUser.exec\n"),
            ("components/users/presentation/screen.nuc", "show(id: int) void\n  print(FindUser())\n"),
        ],
    );
    let codes = build_codes(&root, &dialects);
    assert_eq!(codes, [("components/users/presentation/screen.nuc".to_string(), "N0301")], "{codes:?}");
}

#[test]
fn other_components_only_see_the_appcomponent() {
    let (root, dialects) = tmp_project(
        "private",
        ARCH,
        &[
            (
                "components/users/domain/usecases/find_user.nuc",
                "usecase FindUser\n  exec(id: int) Result<int, string>\n    Ok(id)\n",
            ),
            ("components/users/users_component.nuc", "appcomponent UsersComponent\n  find() = FindUser.exec\n"),
            (
                "components/sales/sale.nuc",
                "sell() void\n  print(UsersComponent())\n\nsteal() void\n  print(FindUser())\n",
            ),
        ],
    );
    let codes = build_codes(&root, &dialects);
    assert_eq!(codes, [("components/sales/sale.nuc".to_string(), "N0302")], "{codes:?}");
}

/// A local or a field named like a declaration private to another component is the file's own: no N0302.
#[test]
fn a_local_named_like_a_private_declaration_is_not_a_use_of_it() {
    let (root, dialects) = tmp_project(
        "private-local",
        ARCH,
        &[
            ("components/users/domain/services/texts.nuc", "cut(text: string) string = text.trim()\n"),
            ("components/users/users_component.nuc", "appcomponent UsersComponent\n"),
            (
                "components/sales/sale.nuc",
                "Line(cut: int)\n\nfirst(line: string) int\n  cut = line.indexOf(\":\")\n  cut\n\nof(l: Line) int = l.cut\n",
            ),
            ("components/sales/steal.nuc", "steal() string = cut(\" a \")\n"),
        ],
    );
    let codes = build_codes(&root, &dialects);
    assert_eq!(codes, [("components/sales/steal.nuc".to_string(), "N0302")], "{codes:?}");
}

#[test]
fn kinds_can_limit_methods_and_return_types() {
    let (root, dialects) = tmp_project(
        "kind-rules",
        ARCH,
        &[(
            "components/users/domain/usecases/find_user.nuc",
            "usecase FindUser\n  exec(id: int) int\n    id\n  other() void\n    print(1)\n",
        )],
    );
    let mut codes: Vec<&str> = build_codes(&root, &dialects).into_iter().map(|(_, c)| c).collect();
    codes.sort();
    assert_eq!(codes, ["N0215", "N0216", "N0216"]);
}

#[test]
fn folders_give_a_kind_and_files_are_generated() {
    let extra = r#"
[kinds.model]
template = "class {{name}} {}"
file_header = "// {{file}} of {{project}}"

[project]
sources = "lib"

[project.kinds]
"components/*/models" = "model"

[project.files."lib/registry.dart"]
names = ["registry"]
template = """
{{#files}}
import '{{import}}';
{{/files}}

// {{#kinds.model}}{{name}} {{/kinds.model}}in a comment does not import its file
final registry = [{{#kinds.model}}{{name}}, {{/kinds.model}}];
"""
"#;
    let (root, dialects) = tmp_project(
        "folders",
        extra,
        &[
            ("components/users/models/user.nuc", "User\n  name: string\n"),
            ("main.nuc", "main() void\n  print(registry)\n"),
        ],
    );
    let manifest = Manifest::read(&root).unwrap();
    let (d, _) = loader(Some(&dialects)).load("arch");
    let out = project::build(&root, &manifest, &d.unwrap());
    let user = out.files.iter().find(|f| f.out_path == "lib/components/users/models/user.dart").unwrap();
    assert_eq!(user.code, "// user of app\n\nclass User {}\n");
    let main = out.files.iter().find(|f| f.out_path == "lib/main.dart").unwrap();
    assert!(main.code.starts_with("import 'package:app/registry.dart';"), "{}", main.code);
    let (path, registry) = &out.generated[0];
    assert_eq!(path, "lib/registry.dart");
    assert!(registry.contains("import 'package:app/components/users/models/user.dart';"), "{registry}");
    assert!(registry.contains("final registry = [User, ];"), "{registry}");
}

#[test]
fn a_name_declared_in_two_files_is_an_error() {
    let (root, dialects) =
        tmp_project("dup", "", &[("a.nuc", "User\n  (name: string)\n"), ("b.nuc", "User\n  (age: int)\n")]);
    let codes = build_codes(&root, &dialects);
    assert_eq!(codes, [("b.nuc".to_string(), "N0303")]);
    // two constants of the same name in two files too: each file exports its own
    let (root, dialects) = tmp_project("dupvalue", "", &[("a.nuc", "LIMIT = 1\n"), ("b.nuc", "\nLIMIT = 2\n")]);
    let manifest = Manifest::read(&root).unwrap();
    let (d, _) = loader(Some(&dialects)).load(&manifest.dialect);
    let out = project::build(&root, &manifest, &d.unwrap());
    let found: Vec<_> = out.files.iter().flat_map(|f| f.diagnostics.iter().map(|x| (x.code.id, x.span))).collect();
    assert!(found.iter().any(|(c, sp)| *c == "N0303" && sp.start > 0), "{found:?}");
}

/// Another file's `machine()` is imported where it is called, not where `machine` is a local or a member.
#[test]
fn a_local_or_a_member_does_not_import_another_file() {
    let a = "Box(machine: int)\n\nlocal() string\n  machine = 'x'\n  machine\n\nfield(b: Box) int = b.machine\n";
    let files = [("a.nuc", a), ("b.nuc", "machine() int = 1\n"), ("c.nuc", "uses() int = machine()\n")];
    let (root, dialects) = tmp_project("locals", "", &files);
    let manifest = Manifest::read(&root).unwrap();
    let (d, report) = loader(Some(&dialects)).load(&manifest.dialect);
    let d = d.unwrap_or_else(|| panic!("{:#?}", report.diags));
    let out = project::build(&root, &manifest, &d);
    let code = |name: &str| out.files.iter().find(|f| f.source_path.ends_with(name)).map(|f| f.code.clone()).unwrap();
    assert!(!code("a.nuc").contains("b.dart"), "{}", code("a.nuc"));
    assert!(code("c.nuc").contains("b.dart"), "{}", code("c.nuc"));
}

/// A constant at the top of a file is seen by the other files, as a function is: they import it, and it stays
/// top-level (Dart writes the loose statements of a file in `main`).
#[test]
fn a_constant_of_a_file_is_imported_by_the_others() {
    let files = [
        ("setup.nuc", "PORTS = { 'graph': 7878 }\nNAMES: string[] = ['a']\n"),
        ("cli.nuc", "port() int = PORTS['graph'] ?? 0\nshort() int = NAMES.count((n) => n.length < 3)\n"),
    ];
    let (root, dialects) = tmp_project("values", "", &files);
    let manifest = Manifest::read(&root).unwrap();
    let (d, report) = loader(Some(&dialects)).load(&manifest.dialect);
    let d = d.unwrap_or_else(|| panic!("{:#?}", report.diags));
    let out = project::build(&root, &manifest, &d);
    let code = |name: &str| out.files.iter().find(|f| f.source_path.ends_with(name)).map(|f| f.code.clone()).unwrap();
    assert!(code("cli.nuc").contains("setup.dart"), "{}", code("cli.nuc"));
    // its type comes with it: the library's members of a list are the dialect's
    assert!(!code("cli.nuc").contains("NAMES.count("), "{}", code("cli.nuc"));
    assert!(code("setup.nuc").contains("final PORTS = {'graph': 7878};") && !code("setup.nuc").contains("main()"), "{}", code("setup.nuc"));
}

/// A type argument names a class too: `inject<Missing>()` is N0220 (it compiled and failed at run time); a declared
/// class or a generic parameter is not reported.
#[test]
fn a_type_argument_must_name_a_class() {
    let src = "Finder\n  (n: int)\n\nwire() void\n  f = inject<Finder>()\n  m = inject<Missing>()\n\npick<T>() T\n  inject<T>()\n";
    let (root, dialects) = tmp_project("typearg", ARCH, &[("a.nuc", src)]);
    let codes = build_codes(&root, &dialects);
    assert_eq!(codes.iter().filter(|(_, c)| *c == "N0220").count(), 1, "{codes:?}");
}

/// A type written in the file names a class too: a field's `owner: Ownr` and `tags: Tagg[]` are N0220; a declared
/// class, a generic parameter and a basic type are not reported.
#[test]
fn a_declared_type_must_name_a_class() {
    let src = "Finder\n  (n: int)\n\nSkill\n  name: string\n  finder: Finder\n  owner: Ownr\n  tags: Tagg[]\n\npick<T>(xs: T[]) T?\n  found: T? = null\n  found\n";
    let (root, dialects) = tmp_project("declaredtype", ARCH, &[("a.nuc", src)]);
    let codes = build_codes(&root, &dialects);
    assert_eq!(codes.iter().filter(|(_, c)| *c == "N0220").count(), 2, "{codes:?}");
}

/// A folder that is a repository of its own (a knowledge base kept inside the project, with copies of other projects'
/// files) is not part of the project: its `.nuc` files are not compiled.
#[test]
fn a_nested_repository_is_not_part_of_the_project() {
    let (root, dialects) = tmp_project("nested", "", &[("a.nuc", "User\n  (name: string)\n"), ("data/copy/b.nuc", "User\n  (age: int)\n")]);
    std::fs::create_dir_all(root.join("data/.git")).unwrap();
    assert_eq!(build_codes(&root, &dialects), []);
}

/// The flutter dialect's reference (`flutter.md`) shows the real output of the Synapsis example: each of its ```dart blocks with a
/// project caption is part of a file of the example's expected folder.
#[test]
fn synapsis_spec_shows_the_real_output() {
    let (spec, expected) = (tree("docs/07-reference/flutter.md"), tree("examples/expected/clean-flutter-project"));
    let spec = std::fs::read_to_string(spec).unwrap();
    let mut files = Vec::new();
    let mut pending = vec![expected];
    while let Some(d) = pending.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            if e.path().is_dir() {
                pending.push(e.path());
            } else if let Ok(text) = std::fs::read_to_string(e.path()) {
                files.push(text); // images are not shown in the spec
            }
        }
    }
    // the blocks of the project are captioned "Output (`lib/...`" or "Generated (`lib/...`"
    let blocks: Vec<&str> = spec
        .split("```dart\n")
        .collect::<Vec<_>>()
        .windows(2)
        .filter(|w| {
            let before = w[0].rsplit("```").next().unwrap_or("");
            before.contains("Output (`") || before.contains("Generated (`")
        })
        .map(|w| w[1].split("```").next().unwrap().trim())
        .collect();
    assert!(blocks.len() >= 10);
    for b in blocks {
        assert!(
            files.iter().any(|f| f.contains(b)),
            "flutter.md shows code that the example does not generate:\n{b}"
        );
    }
}

const SCREENS: &str = r#"
[decorators]
consumed = ["screen"]

[decorators.args]
screen = ["route", "loggedIn", "loggedIn.forward!", "providers"]

[decorators.provide]
"screen.providers" = "read<{{name}}>()"

[kinds.screen]
template = "class {{name}} {\n  // {{decor.screen.route}} {{decor.screen.loggedIn.forward}}{{#decor.screen.providers.items}} {{.}}{{/decor.screen.providers.items}}\n  {{members}}\n}"

[kinds.manager]
template = "class {{name}} {\n  {{members}}\n}"

[architecture]
scope = "components"
public = ["@screen"]

[architecture.names]
Context = ["screen"]

[types]
Context = "BuildContext"
"#;

#[test]
fn decorator_arguments_follow_the_dialect() {
    let (root, dialects) = tmp_project(
        "decorator-args",
        SCREENS,
        &[(
            "components/a/views.nuc",
            "@screen(route = \"/\", loggedIn = { })\nscreen Home\n  x() void\n    print(1)\n\n\
             @screen(rute = \"/x\", loggedIn = { forward: Home, to: Home })\nscreen Other\n  x() void\n    print(1)\n\n\
             @screen(loggedIn = Home)\nscreen Third\n  x() void\n    print(1)\n",
        )],
    );
    let codes: Vec<&str> = build_codes(&root, &dialects).into_iter().map(|(_, c)| c).collect();
    // missing forward; unknown rute; unknown field to; loggedIn is not an object
    assert_eq!(codes, ["N0217", "N0217", "N0217", "N0217"], "{codes:?}");
}

#[test]
fn objects_and_lists_of_decorators_reach_templates_and_provide() {
    let (root, dialects) = tmp_project(
        "decorator-values",
        SCREENS,
        &[
            ("components/a/manager.nuc", "manager Counter\n  add() void\n    print(1)\n"),
            (
                "components/a/home.nuc",
                "@screen(route = \"/\", loggedIn = { forward: Login }, providers = [Counter])\nscreen Home\n  tap() void\n    Counter.add()\n",
            ),
            (
                "components/b/login.nuc",
                "@screen(route = \"/login\", loggedIn = { forward: Login })\nscreen Login\n  x() void\n    print(1)\n",
            ),
        ],
    );
    let manifest = Manifest::read(&root).unwrap();
    let (d, _) = loader(Some(&dialects)).load("arch");
    let out = project::build(&root, &manifest, &d.unwrap());
    let home = out.files.iter().find(|f| f.out_path.ends_with("home.dart")).unwrap();
    // a screen of another component is public (@screen); the decorator alone does not import it
    assert!(home.diagnostics.is_empty(), "{:?}", home.diagnostics);
    assert!(home.code.contains("// '/' Login Counter"), "{}", home.code);
    assert!(home.code.contains("read<Counter>().add();"), "{}", home.code);
    assert!(!home.code.contains("login.dart"), "{}", home.code);
}

#[test]
fn some_names_are_only_for_some_kinds() {
    let (root, dialects) = tmp_project(
        "names",
        SCREENS,
        &[
            ("components/a/home.nuc", "screen Home\n  show(c: Context) void\n    print(c)\n"),
            ("components/a/manager.nuc", "manager Counter\n  add(c: Context) void\n    print(c)\n"),
        ],
    );
    let codes = build_codes(&root, &dialects);
    assert_eq!(codes, [("components/a/manager.nuc".to_string(), "N0301")], "{codes:?}");
}

/// config.nuc: the project's manifest in Nuclear is read (sections → named values), checked, and never
/// transpiled.
#[test]
fn the_nuclear_manifest_is_read_and_not_transpiled() {
    let sections: Vec<String> = ["app", "dependencies"].map(String::from).to_vec();
    let src = "app(\n  name = \"shop\",\n  usesMaterialDesign = true,\n)\n\ndependencies(\n  hive = \"^2.2.3\",\n)\n";
    let (config, diags) = project::read_config(src, &sections);
    assert!(diags.is_empty(), "{diags:#?}");
    assert_eq!(config["app"], vec![("name".into(), "shop".into()), ("usesMaterialDesign".into(), "true".into())]);
    assert_eq!(config["dependencies"], vec![("hive".into(), "^2.2.3".into())]);

    let (_, diags) = project::read_config("other(a = 1)\napp(name = x)\n", &sections);
    let messages: Vec<&str> = diags.iter().map(|d| d.message.as_str()).collect();
    assert!(messages.iter().any(|m| m.contains("'other' is not a section")), "{messages:?}");
    assert!(messages.iter().any(|m| m.contains("a text, a number or a boolean")), "{messages:?}");

    let (root, dialects) = tmp_project(
        "manifest",
        "[project.manifest]\nfile = \"config.nuc\"\nsections = [\"app\"]\n",
        &[("config.nuc", "app(name = \"shop\")\n"), ("main.nuc", "main() void\n  print(1)\n")],
    );
    let (d, report) = loader(Some(&dialects)).load("arch");
    let d = d.unwrap_or_else(|| panic!("{:#?}", report.diags));
    let out = project::build(&root, &Manifest::read(&root).unwrap(), &d);
    let config = out.files.iter().find(|f| f.source_path == Path::new("config.nuc")).expect("config.nuc is checked");
    assert!(config.out_path.is_empty() && config.code.is_empty() && config.diagnostics.is_empty());

    // only third-party packages: not the dialect's (its defs, like dart) nor the framework's (reserved)
    let (root, dialects) = tmp_project(
        "manifest_reserved",
        "[project.manifest]\nfile = \"config.nuc\"\nsections = [\"dependencies\"]\npackages = [\"dependencies\"]\nreserved = [\"fpdart\"]\n",
        &[("config.nuc", "dependencies(\n  fpdart = \"^1.0.0\",\n  dart = \"1\",\n  hive = \"^2.2.3\",\n)\n")],
    );
    let (d, report) = loader(Some(&dialects)).load("arch");
    let d = d.unwrap_or_else(|| panic!("{:#?}", report.diags));
    let out = project::build(&root, &Manifest::read(&root).unwrap(), &d);
    let config = out.files.iter().find(|f| f.source_path == Path::new("config.nuc")).unwrap();
    let flagged: Vec<&str> = config.diagnostics.iter().map(|x| &config.source[x.span.start..x.span.end]).collect();
    assert_eq!(flagged, ["fpdart", "dart"], "{:#?}", config.diagnostics);
}

/// `app(id = ...)` is a reverse domain both Android and iOS take, and `background(...)` has its own words (N0303).
#[test]
fn the_app_identifier_and_the_background_modes_are_checked() {
    let (d, _) = loader(None).load("flutter");
    let d = d.unwrap();
    let messages = |rest: &str| -> Vec<String> {
        let source = format!("synapsis(platform = \"mobile\", dialect = \"flutter\")\n{rest}\n");
        let (_, diags) = project::check_config(&source, &d);
        assert!(diags.iter().all(|x| x.code.id == "N0303"), "{diags:#?}");
        diags.into_iter().map(|x| x.message).collect()
    };
    for ok in ["com.citofony.residents", "com.citofony.reception", "in.shop.App2", "io.app"] {
        assert!(messages(&format!("app(name = \"a\", id = \"{ok}\")")).is_empty(), "{ok}");
    }
    for (bad, why) in [
        ("", "two parts"),
        ("residents", "two parts"),
        ("com.my_shop.app", "not 'my_shop'"),
        ("com.my-shop.app", "not 'my-shop'"),
        ("com.2shop.app", "not '2shop'"),
        ("com..app", "not ''"),
        ("com.shop.app.", "not ''"),
        ("com.shop.niño", "not 'niño'"),
        ("com.shop.new", "'new' is a reserved word"),
    ] {
        let found = messages(&format!("app(id = \"{bad}\")"));
        assert!(found.len() == 1 && found[0].contains(why), "{bad}: {found:?}");
    }
    assert!(messages("background(voip = true, audio = false, remoteNotification = true)").is_empty());
    assert!(messages("background(fetch = true)")[0].contains("settings: audio, remoteNotification, voip"));
    assert!(messages("background(voip = \"yes\")")[0].contains("background(voip = true) or false"));

    let root = std::env::temp_dir().join(format!("nuclear-app-id-config-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("config.nuc"), "app(name = \"a\")\n").unwrap();
    assert_eq!(project::app_id(&root, &d), None);
    std::fs::write(root.join("config.nuc"), "app(name = \"a\", id = \"com.shop.app\")\n").unwrap();
    assert_eq!(project::app_id(&root, &d).as_deref(), Some("com.shop.app"));
    let _ = std::fs::remove_dir_all(&root);
}

/// ADR-synapsis-0004: a project enables a kind package in config.nuc; it builds with a dialect the package implements and
/// reports N0306 with one it does not.
#[test]
fn kind_package_builds_with_its_dialects_only() {
    let root = std::env::temp_dir().join(format!("nuclear-kind-package-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let files = [
        ("config.nuc", "synapsis(platform = \"backend\", dialect = \"fastapi\")\napp(name = \"demo\")\nplugins(jobs = true)\n"),
        ("config/project_config.nuc", "appConfig ProjectConfig\n  connections: Connection[] = []\n"),
        ("components/cleanup/jobs/purge_job.nuc", "job PurgeJob\n  run() int\n    0\n"),
        ("kinds/jobs/kind.toml", "[package]\nname = \"jobs\"\nversion = \"0.1.0\"\nplatform = \"backend\"\n"),
        ("kinds/jobs/fastapi/kind.toml", "[kinds.job]\ndescription = \"job Name + run()\"\nrequires = [\"run\"]\ntemplate = \"class {{name}}:\\n    {{members}}\"\n"),
    ];
    for (rel, text) in files {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let mut l = loader(None);
    l.packages.push(root.join("kinds"));
    for (dialect, ok) in [("fastapi", true), ("nestjs", false)] {
        let config = std::fs::read_to_string(root.join("config.nuc")).unwrap();
        std::fs::write(root.join("config.nuc"), config.replace("dialect = \"fastapi\"", &format!("dialect = \"{dialect}\"")).replace("dialect = \"nestjs\"", &format!("dialect = \"{dialect}\""))).unwrap();
        let manifest = Manifest::read(&root).unwrap();
        let d = l.load(dialect).0.unwrap();
        let out = project::build(&root, &manifest, &d);
        let errors: Vec<String> = out.files.iter().flat_map(|f| f.diagnostics.iter().filter(|x| x.is_error()).map(|x| format!("{}: {}", x.code.id, x.message))).collect();
        if ok {
            assert!(errors.is_empty(), "{dialect}: {errors:?}");
            let job = out.files.iter().find(|f| f.source_path.ends_with("purge_job.nuc")).unwrap();
            assert!(job.code.contains("class PurgeJob:"), "{}", job.code);
        } else {
            assert!(errors.iter().any(|e| e.starts_with("N0306:") && e.contains("it has: fastapi")), "{dialect}: {errors:?}");
        }
    }
}

/// ADR-backend-0004, ADR-platform-0017: a database is a plugin package with Nuclear source; a project that enables it
/// builds the source with its own files (its template reads the package's `values`), and what the plugin refuses
/// (`@refuses`) is N0313 in the project's decorators, only while the plugin is enabled.
#[test]
fn a_database_plugin_is_built_with_the_project_and_refuses_what_its_database_cannot_do() {
    let root = std::env::temp_dir().join(format!("nuclear-database-plugin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let task = "@entity(\"tasks\")\nentity Task()\n  @primary(generated = true)\n  id: int\n  @manyToOne(inverse = \"tasks\", onDelete = \"cascade\")\n  list?: TaskList\n  listId: int\n";
    let files = [
        ("config.nuc", "synapsis(platform = \"backend\", dialect = \"fastapi\")\napp(name = \"demo\")\nplugins(camusdb = true)\n"),
        ("config/project_config.nuc", "appConfig ProjectConfig\n  connections: Connection[] = [CamusDB(url = \"http://localhost:5095/app\")]\n"),
        ("components/todo/data/entities/task_list.nuc", "@entity(\"lists\")\nentity TaskList()\n  @primary(generated = true)\n  id: int\n  @oneToMany(inverse = \"list\")\n  tasks?: Task[]\n"),
        ("components/todo/data/entities/task.nuc", task),
        ("kinds/camusdb/kind.toml", "[package]\nversion = \"0.1.0\"\nplatform = \"backend\"\n"),
        ("kinds/camusdb/camusdb.nuc", "// CamusDB\n@refuses(onDelete = [\"cascade\", \"set null\"])\n@retries(5)\nplugin CamusDB(url: string, name: string = \"default\", createTables: boolean = false)\n"),
        ("kinds/camusdb/fastapi/kind.toml", "[plugin]\nnames = [\"CamusDB\"]\nvalues = { driver = \"camus\" }\n"),
    ];
    for (rel, text) in files {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let mut l = loader(None);
    l.packages.push(root.join("kinds"));
    let d = l.load("fastapi").0.unwrap();
    let errors = |out: &project::ProjectOutput| -> Vec<String> {
        out.files.iter().flat_map(|f| f.diagnostics.iter().filter(|x| x.is_error()).map(|x| format!("{}: {}", x.code.id, x.message))).collect()
    };
    let out = project::build(&root, &Manifest::read(&root).unwrap(), &d);
    let refused = errors(&out);
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(refused[0].starts_with("N0313:") && refused[0].contains("CamusDB"), "{refused:?}");
    let plugin = out.files.iter().find(|f| f.source_path.ends_with("camusdb.nuc")).expect("the plugin's source is built");
    assert!(plugin.code.contains("class CamusDB(Database):") && plugin.code.contains("driver = \"camus\"") && plugin.code.contains("retries = 5"), "{}", plugin.code);
    let config = out.files.iter().find(|f| f.source_path.ends_with("project_config.nuc")).unwrap();
    assert!(config.code.contains("CamusDB(url="), "{}", config.code);

    // a value the database can do builds
    std::fs::write(root.join("components/todo/data/entities/task.nuc"), task.replace("\"cascade\"", "\"restrict\"")).unwrap();
    let out = project::build(&root, &Manifest::read(&root).unwrap(), &d);
    assert!(errors(&out).is_empty(), "{:?}", errors(&out));
    let _ = std::fs::remove_dir_all(&root);
}

/// A backend project adds a package with `dependencies(...)` and keeps its type definitions in `<project>/defs`:
/// the code sees its names (no N0106), imports them, and the generated manifest lists the package.
#[test]
fn a_backend_project_adds_a_package_with_its_own_definitions() {
    let root = std::env::temp_dir().join(format!("nuclear-project-defs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let defs = "defs/python/probe_lib/1.0.0";
    let files = [
        ("config.nuc", "synapsis(platform = \"backend\", dialect = \"fastapi\")\napp(name = \"demo\")\ndependencies(probe_lib = \">=1.0\", local_lib = \"../local_lib\")\n"),
        ("config/project_config.nuc", "appConfig ProjectConfig\n  connections: Connection[] = []\n"),
        ("components/probes/domain/services/probe_service.nuc", "service ProbeService\n  make() Probe\n    Probe()\n"),
        (&format!("{defs}/package.toml") as &str, "[package]\nname = \"probe_lib\"\nversion = \"1.0.0\"\nlanguage = \"python\"\ndepends = []\nlibraries = [\"probe_lib\"]\n"),
        (&format!("{defs}/index.json"), "{\"format\": 1, \"libraries\": [\"probe_lib\"], \"reexports\": {}, \"symbols\": {\"Probe\": 0}, \"classes\": {\"Probe\": {\"supers\": [], \"members\": []}}}"),
        (&format!("{defs}/api.json"), "{\"format\": 1, \"declarations\": [{\"name\": \"Probe\", \"library\": \"probe_lib\", \"kind\": \"class\", \"constructors\": [{\"name\": \"\", \"params\": []}]}]}"),
    ];
    for (rel, text) in files {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let manifest = Manifest::read(&root).unwrap();
    let d = loader(None).load("fastapi").0.unwrap();
    assert_eq!(project::project_defs(&root, &d), ["probe_lib@1.0.0"]);
    let (own, missing) = project::with_project_defs(&root, &d);
    assert!(missing.is_empty(), "{:?}", missing.iter().map(|m| &m.message).collect::<Vec<_>>());
    let out = project::build(&root, &manifest, &own.unwrap());
    let errors: Vec<String> = out.files.iter().flat_map(|f| f.diagnostics.iter().filter(|x| x.is_error()).map(|x| format!("{}: {}", x.code.id, x.message))).collect();
    assert!(errors.is_empty(), "{errors:?}");
    let service = out.files.iter().find(|f| f.source_path.ends_with("probe_service.nuc")).unwrap();
    assert!(service.code.contains("from probe_lib import Probe"), "{}", service.code);
    let pyproject = &out.generated.iter().find(|(p, _)| p == "pyproject.toml").unwrap().1;
    assert!(pyproject.contains("\"probe_lib>=1.0\","), "{pyproject}");
    assert!(pyproject.contains("\"local_lib @ file:///") && pyproject.contains("local_lib\","), "{pyproject}");
    let _ = std::fs::remove_dir_all(&root);
}

/// A name called like its package is one of its names (`from tqdm import tqdm`, `import { nanoid } from 'nanoid'`), a
/// package's default export is imported as one (`import dayjs from 'dayjs'`), and a package whose name is not an
/// identifier is written "name@version" in config.nuc (ADR-lang-0008).
#[test]
fn a_package_name_is_imported_by_name_and_a_default_export_as_the_default() {
    let cases = [
        ("fastapi", "python", "\"probe-kit@>=1.0\"", "from probe import probe", "import stamp", "pyproject.toml", "\"probe-kit>=1.0\","),
        ("nestjs", "typescript", "\"@probe/kit@^1.0.0\"", "import { probe } from 'probe';", "import stamp from 'stamp';", "package.json", "\"@probe/kit\": \"^1.0.0\""),
    ];
    for (dialect, language, scoped, by_name, by_default, manifest_file, manifest_line) in cases {
        let root = std::env::temp_dir().join(format!("nuclear-package-names-{dialect}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let config = format!("synapsis(platform = \"backend\", dialect = \"{dialect}\")\napp(name = \"demo\")\ndependencies(probe = \"1.0.0\", stamp = \"1.0.0\", {scoped})\n");
        let package = |name: &str| format!("[package]\nname = \"{name}\"\nversion = \"1.0.0\"\nlanguage = \"{language}\"\ndepends = []\nlibraries = [\"{name}\"]\n");
        let api = |name: &str| format!("{{\"format\": 1, \"declarations\": [{{\"name\": \"{name}\", \"library\": \"{name}\", \"kind\": \"function\", \"params\": [], \"returns\": \"string\"}}]}}");
        let files = [
            ("config.nuc".to_string(), config),
            ("config/project_config.nuc".to_string(), "appConfig ProjectConfig\n  connections: Connection[] = []\n".to_string()),
            ("components/probes/domain/services/probe_service.nuc".to_string(), "use probe as kit\n\nservice ProbeService\n  make() string\n    probe()\n  mark() string\n    stamp()\n  top() any\n    stamp.max([1, 5, 3])\n  sum() any\n    kit.sum([1, 2])\n".to_string()),
            (format!("defs/{language}/probe/1.0.0/package.toml"), package("probe")),
            (format!("defs/{language}/probe/1.0.0/index.json"), "{\"format\": 1, \"libraries\": [\"probe\"], \"reexports\": {}, \"symbols\": {\"probe\": 0}, \"classes\": {}}".to_string()),
            (format!("defs/{language}/probe/1.0.0/api.json"), api("probe")),
            (format!("defs/{language}/stamp/1.0.0/package.toml"), package("stamp")),
            (format!("defs/{language}/stamp/1.0.0/index.json"), "{\"format\": 1, \"libraries\": [\"stamp\"], \"reexports\": {}, \"symbols\": {\"stamp\": 0}, \"defaults\": {\"stamp\": 0}, \"classes\": {}}".to_string()),
            (format!("defs/{language}/stamp/1.0.0/api.json"), api("stamp")),
        ];
        for (rel, text) in files {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let manifest = Manifest::read(&root).unwrap();
        assert_eq!(manifest.dependencies.get(scoped.trim_matches('"').rsplit_once('@').unwrap().0).map(String::as_str), scoped.trim_matches('"').rsplit_once('@').map(|x| x.1), "{dialect}");
        let d = loader(None).load(dialect).0.unwrap();
        let (own, missing) = project::with_project_defs(&root, &d);
        assert!(missing.is_empty(), "{dialect}: {:?}", missing.iter().map(|m| &m.message).collect::<Vec<_>>());
        let out = project::build(&root, &manifest, &own.unwrap());
        let errors: Vec<String> = out.files.iter().flat_map(|f| f.diagnostics.iter().filter(|x| x.is_error()).map(|x| format!("{}: {}", x.code.id, x.message))).collect();
        assert!(errors.is_empty(), "{dialect}: {errors:?}");
        let service = out.files.iter().find(|f| f.source_path.ends_with("probe_service.nuc")).unwrap();
        assert!(service.code.lines().any(|l| l == by_name), "{dialect}: {}", service.code);
        assert!(service.code.lines().any(|l| l == by_default), "{dialect}: {}", service.code);
        // a member named like one of Nuclear's library is the library's own on its object and on a module
        assert!(service.code.contains("stamp.max([1, 5, 3])") && service.code.contains("kit.sum([1, 2])"), "{dialect}: {}", service.code);
        let written = &out.generated.iter().find(|(p, _)| p == manifest_file).unwrap().1;
        assert!(written.contains(manifest_line), "{dialect}: {written}");
        let _ = std::fs::remove_dir_all(&root);
    }
}

/// N0116 also closes a kind that inherits runtime classes (a repository inherits `Repository` and `Query` from the
/// type definitions), and its message names members as the `.nuc` writes them in every dialect (Python renames
/// `bookId` to `book_id` underneath).
#[test]
fn a_member_the_runtime_lacks_is_an_error_named_as_the_source_writes_it() {
    for dialect in ["fastapi", "nestjs"] {
        let root = std::env::temp_dir().join(format!("nuclear-runtime-member-{dialect}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let config = format!("synapsis(platform = \"backend\", dialect = \"{dialect}\")\napp(name = \"loans\")\nplugins(sqlite = true)\n");
        let files = [
            ("config.nuc", config.as_str()),
            ("config/project_config.nuc", "appConfig ProjectConfig\n  connections: Connection[] = [SQLite(file = \"loans.sqlite\")]\n"),
            ("components/loans/data/entities/loan.nuc", "@entity(\"loans\")\nLoan()\n  @primary(generated = true)\n  id: int\n  bookId: string\n"),
            ("components/loans/data/repositories/loan_repository.nuc", "repository LoanRepository\n"),
            ("components/loans/domain/usecases/get_loan.nuc", "usecase GetLoan(loans: LoanRepository)\n  exec(id: int) Result<Error, Loan>\n    ~loans.get(id)\n"),
            ("components/loans/domain/models/loan_view.nuc", "LoanView()\n  bookId: string\n"),
            ("components/loans/domain/usecases/book_of.nuc", "usecase BookOf()\n  exec(view: LoanView) Result<Error, string>\n    Ok(view.bookIdd)\n"),
        ];
        for (rel, text) in files {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let manifest = Manifest::read(&root).unwrap();
        let d = loader(None).load(dialect).0.unwrap();
        let out = project::build(&root, &manifest, &d);
        let errors: Vec<String> = out
            .files
            .iter()
            .flat_map(|f| f.diagnostics.iter().filter(|x| x.is_error()).map(|x| format!("{}: {}", x.code.id, x.message)))
            .collect();
        assert!(
            errors.iter().any(|e| e.starts_with("N0116: 'LoanRepository' has no member 'get'") && e.contains("findAll")),
            "{dialect}: {errors:?}"
        );
        assert!(
            errors.iter().any(|e| e.starts_with("N0116: 'LoanView' has no member 'bookIdd'; did you mean 'bookId'?")),
            "{dialect}: {errors:?}"
        );
        assert_eq!(errors.len(), 2, "{dialect}: {errors:?}");
        let _ = std::fs::remove_dir_all(&root);
    }
}

/// The project map an agent reads first: every declaration by component, with its kind, its doc comment and its
/// members in Nuclear (aliases as aliases, decorators as written).
#[test]
fn the_project_map_describes_each_component() {
    let root = tree("examples/examples-backend/tasks_api");
    let manifest = Manifest::read(&root).unwrap();
    let d = loader(None).load(&manifest.dialect).0.unwrap();
    let map = nuclear_transpile::map::map(&root, &manifest, &d);
    assert!(map.starts_with("# Project map: tasks_api (backend)"), "{map}");
    assert!(map.contains("## Component `tasks`"), "{map}");
    assert!(map.contains("appcomponent `TasksAppComponent` — What the rest of the app"), "{map}");
    assert!(map.contains("`list() = ListTasks.exec`"), "{map}");
    assert!(map.contains("`@minLength(1) message: string`"), "{map}");
    assert!(!map.contains("def ") && !map.contains("async "), "only Nuclear: {map}");
}

/// The diagram a tool draws: every line is `keyword name key=value "text"`, every link joins two things it declares, and
/// no dialect changes it.
#[test]
fn the_project_diagram_says_every_piece_and_link() {
    let of = |root: &std::path::Path, dialect: &str| {
        let manifest = Manifest::read(root).unwrap();
        nuclear_transpile::diagram::diagram(root, &manifest, &loader(None).load(dialect).0.unwrap())
    };
    let backend = of(&tree("examples/examples-backend/tasks_api"), "nestjs");
    for line in [
        "diagram 1",
        "app tasks_api platform=backend",
        "component tasks",
        "    method one line=13 end=15 sign=\"(id: int) Result<Error, Task>\" route=\"GET /tasks/{id}\"",
        "    field label line=6 type=string",
        "system SQLite kind=database",
        "system Http kind=api at=https://date.nager.at",
        "link client -> TasksController calls",
        "link TasksController.all -> TasksAppComponent.list calls",
        "link TasksAppComponent.list -> ListTasks.exec calls",
        "link CreateTask.exec -> TaskEvents.onCreated publishes \"tasks.created\"",
        "link CreateTask -> NewTask data",
        "link TaskRepository -> SQLite stores",
        "link HolidayRepository -> Http requests",
        "link AssistantAgent -> Ollama asks",
    ] {
        assert!(backend.lines().any(|l| l == line), "missing {line:?} in\n{backend}");
    }
    assert!(!backend.contains("TasksAppComponent -> ListTasks uses"), "a call already says it: {backend}");
    assert!(!backend.contains("TASKS_TOKEN\""), "no value of the configuration: {backend}");
    assert_eq!(backend, of(&tree("examples/examples-backend/tasks_api"), "fastapi"), "no dialect changes the diagram");

    let app = of(&tree("examples/university/todos_app_lessons"), "flutter");
    for line in [
        "            view ListTile slot=itemBuilder on=onTap opens=TodoDetailScreen",
        "          view TextButton slot=actions on=onPressed calls=TodosManager.showOpen",
        "          view Text slot=title \"Todos\"",
        "                view SizedBox look=height:24",
        "link TodosScreen.build -> TodoDetailScreen opens",
        "link TodoRepository -> Http:todos requests",
        "link TodoRepository -> device stores",
        "link user -> HomeScreen opens",
    ] {
        assert!(app.lines().any(|l| l == line), "missing {line:?} in\n{app}");
    }
    let web = of(&tree("examples/university/todos_web_lessons"), "react");
    // an address by its screen, one written in a decorator, and the visitor's: never one that needs a parameter
    for line in ["            view li on=onClick opens=TodoDetail \"{item.title}\"", "link TodoDetail -> Login opens", "link user -> TodosScreen opens"] {
        assert!(web.lines().any(|l| l == line), "missing {line:?} in\n{web}");
    }
    assert!(!web.contains("link user -> TodoDetail opens"), "{web}");

    // every end of a link is a node (or a member of one) or a system of the same text
    for text in [&backend, &app, &web] {
        let names: Vec<&str> =
            text.lines().filter_map(|l| l.trim_start().strip_prefix("node ").or(l.strip_prefix("system "))?.split(' ').next()).collect();
        for l in text.lines().filter_map(|l| l.strip_prefix("link ")) {
            let (from, rest) = l.split_once(" -> ").unwrap();
            for end in [from, rest.split(' ').next().unwrap()] {
                assert!(names.contains(&end) || end.rsplit_once('.').is_some_and(|(n, _)| names.contains(&n)), "{end} of {l:?} is not declared");
            }
        }
    }
}

/// A view says how it is seen: its colours, sizes and margins, a constant by its value, the app's own texts, the piece
/// that frames the screen; never what only the running app knows.
#[test]
fn the_project_diagram_says_how_a_view_looks() {
    let root = std::env::temp_dir().join(format!("nuclear-diagram-look-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let screen = r#"@screen(route = "/", shell = { widget: MainShell, tab: 1 })
stateless Home(size: double)
  build(context: BuildContext) Widget
    big = TextStyle(fontSize = 36, color = AppColors.lime)
    Column(
      mainAxisAlignment = MainAxisAlignment.center,
      children = [
        Text("home.title".tr(), style = big),
        Text("home.gone".tr(), style = Theme.of(context).textTheme.titleLarge.copyWith(color = Colors.grey.shade600)),
        Container(
          width = size,
          padding = EdgeInsets.symmetric(horizontal = 40, vertical = 16),
          decoration = BoxDecoration(
            color = Colors.black.withOpacity(0.5),
            border = Border.all(color = Color(0x80FF0000), width = 2),
            borderRadius = BorderRadius.circular(12),
            gradient = LinearGradient(colors = [Color(0xFF060A07), Colors.indigo]),
          ),
        ),
        Icon(Icons.star, color = state.color),
        TextField(decoration = InputDecoration(labelText = "Email", border = OutlineInputBorder())),
      ],
    )
"#;
    let files = [
        ("config.nuc", "synapsis(platform = \"mobile\", dialect = \"flutter\")\napp(name = \"look\", description = \"\", version = \"0.1.0\")\n"),
        ("components/home/presentation/home/home.nuc", screen),
        ("shared/colors.nuc", "AppColors\n  static lime: Color = Color(0xFFA3F400)\n"),
        ("shared/main_shell.nuc", "stateless MainShell\n  build(context: BuildContext) Widget\n    Text(\"x\")\n"),
        ("assets/i18n/en/home.json", "{ \"title\": \"Welcome\" }"),
        ("assets/i18n/de/home.json", "{ \"title\": \"Willkommen\" }"),
    ];
    for (rel, text) in files {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let manifest = Manifest::read_synapsis(&root).unwrap();
    let text = nuclear_transpile::diagram::diagram(&root, &manifest, &loader(None).load("flutter").0.unwrap());
    let _ = std::fs::remove_dir_all(&root);
    for part in [
        "route=/ shell=MainShell tab=1",
        "view Column look=mainAxisAlignment:center",
        "view Text look=fontSize:36;color:#A3F400 \"Welcome\"",
        "view Text look=style:titleLarge;color:grey600 \"home.gone\"",
        "view Container look=\"width:{size};padding:16 40;color:black/0.5;borderColor:#FF000080;borderWidth:2;borderRadius:12;gradient:#060A07,indigo\"",
        "view Icon \"{Icons.star}\"",
        "view TextField look=labelText:Email;border:OutlineInputBorder",
    ] {
        assert!(text.contains(part), "missing {part:?} in\n{text}");
    }
}

/// Two declarations with one name are told apart, a closer address wins, and the user, the password and the query of an
/// address are never written.
#[test]
fn the_project_diagram_tells_names_and_addresses_apart() {
    let root = std::env::temp_dir().join(format!("nuclear-diagram-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let files = [
        ("config.nuc", "synapsis(platform = \"web\", dialect = \"react\")\napp(name = \"shop\", description = \"\", version = \"0.1.0\")\n"),
        ("config/project_config.nuc", "appConfig ProjectConfig\n  connections: Connection[] = [Http(baseUrl = \"https://ana:secret@api.example.com/v1?key=hidden\")]\n"),
        ("components/a/domain/models/item.nuc", "Item\n  id: int\n"),
        ("components/b/domain/models/item.nuc", "Item\n  id: int\n"),
        ("components/b/domain/usecases/get_item.nuc", "usecase GetItem\n  exec() Item\n    Item(id = 1)\n"),
        ("components/a/presentation/any/any.nuc", "@screen(route = \"/:area/:name\")\nstateless Any(area: string, name: string)\n  build() Element\n    p(children = \"a \\\"b\\\"\")\n"),
        ("components/a/presentation/one/one.nuc", "@screen(route = \"/items/:name\")\nstateless One(name: string)\n  build() Element\n    a(href = \"/items/${name}\", children = name)\n"),
        ("components/a/presentation/home/home.nuc", "@screen(route = \"/\")\nstateless Home\n  build() Element\n    a(href = \"/items/${1}\", children = \"Go\")\n"),
    ];
    for (rel, text) in files {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let manifest = Manifest::read_synapsis(&root).unwrap();
    let text = nuclear_transpile::diagram::diagram(&root, &manifest, &loader(None).load("react").0.unwrap());
    let _ = std::fs::remove_dir_all(&root);
    assert!(text.contains("link GetItem -> components/b/domain/models/item:Item data"), "{text}");
    assert!(text.contains("link Home.build -> One opens"), "{text}");
    assert!(text.contains("view p \"a \\\"b\\\"\""), "{text}");
    assert!(text.contains("system Http kind=api at=https://api.example.com\n"), "{text}");
    assert!(!text.contains("secret") && !text.contains("hidden"), "{text}");
}

/// A library is imported by its own name: `[project] package` of `nuclear.toml` is the folder its files go to and
/// the name they import each other by, instead of the dialect's `app`.
#[test]
fn a_project_names_its_package() {
    let root = std::env::temp_dir().join(format!("nuclear-project-package-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let files = [
        ("nuclear.toml", "[project]\nname = \"graph_lib\"\ndialect = \"python\"\npackage = \"graph_lib\"\n"),
        ("paths.nuc", "home() string\n  \"/tmp\"\n"),
        ("store/rows.nuc", "Rows(file: string)\n  where() string\n    \"${home()}/${file}\"\n"),
    ];
    for (rel, text) in files {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let manifest = Manifest::read(&root).unwrap();
    assert_eq!(manifest.package.as_deref(), Some("graph_lib"));
    let d = loader(None).load("python").0.unwrap();
    let out = project::build(&root, &manifest, &d);
    let rows = out.files.iter().find(|f| f.source_path.ends_with("rows.nuc")).unwrap();
    assert_eq!(rows.out_path, "graph_lib/store/rows.py");
    assert!(rows.code.contains("from graph_lib.paths import home"), "{}", rows.code);
    std::fs::write(root.join("nuclear.toml"), "[project]\nname = \"graph_lib\"\ndialect = \"python\"\npackage = \"Graph-Lib\"\n").unwrap();
    assert!(Manifest::read(&root).unwrap_err().contains("must be snake_case"));
    let _ = std::fs::remove_dir_all(&root);
}

/// In Python, a field of a module (`self.note = note`), a method or a member a method reads, a word of a docstring or of a
/// library helper (`xs.remove(x)`) never imports the function of another file named the same: two files would
/// import each other in a cycle Python refuses.
#[test]
fn python_fields_docstrings_and_helpers_do_not_import_another_file() {
    let root = std::env::temp_dir().join(format!("nuclear-project-python-free-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let a = "// The \"note\" of a fit, and its \"remove\".\nFit(fit: string, note: string)\n  said() string = note\n\n  ask() string = said()\n\ndrop(xs: string[]) void\n  xs.remove(\"a\")\n";
    let files = [
        ("nuclear.toml", "[project]\nname = \"free\"\ndialect = \"python\"\npackage = \"free\"\n"),
        ("a.nuc", a),
        ("b.nuc", "note() string = \"b\"\n\nask() string = \"b\"\n\nremove() void\n  print(\"b\")\n"),
        ("c.nuc", "uses() string = note()\n"),
    ];
    for (rel, text) in files {
        std::fs::create_dir_all(root.join(rel).parent().unwrap()).unwrap();
        std::fs::write(root.join(rel), text).unwrap();
    }
    let manifest = Manifest::read(&root).unwrap();
    let d = loader(None).load("python").0.unwrap();
    let out = project::build(&root, &manifest, &d);
    let code = |name: &str| out.files.iter().find(|f| f.source_path.ends_with(name)).map(|f| f.code.clone()).unwrap();
    assert!(!code("a.nuc").contains("free.b"), "{}", code("a.nuc"));
    assert!(code("c.nuc").contains("from free.b import note"), "{}", code("c.nuc"));
    let _ = std::fs::remove_dir_all(&root);
}

/// Spec 012: with `plugins(telemetry = true)` each use case's `exec` gets `@traced("<component> › usecase ›
/// <Class>.exec")`, a constant written at build time; `@untraced` on the use case leaves it out, and without the plugin
/// no use case gets a span nor imports the telemetry module.
#[test]
fn telemetry_writes_a_span_on_each_use_case_but_the_untraced() {
    let root = std::env::temp_dir().join(format!("nuclear-telemetry-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let files = [
        ("config/project_config.nuc", "appConfig ProjectConfig\n  connections: Connection[] = [\n    Otlp(url = \"http://localhost:4318\"),\n  ]\n"),
        ("components/orders/domain/usecases/find_order.nuc", "usecase FindOrder\n  exec(id: int) Result<Error, int>\n    Ok(id)\n"),
        ("components/orders/domain/usecases/ping.nuc", "@untraced\nusecase Ping\n  exec() Result<Error, int>\n    Ok(1)\n"),
    ];
    for (rel, text) in files {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let d = loader(None).load("fastapi").0.unwrap();
    for on in [true, false] {
        let plugins = if on { "plugins(telemetry = true)\n" } else { "" };
        std::fs::write(root.join("config.nuc"), format!("synapsis(platform = \"backend\", dialect = \"fastapi\")\napp(name = \"demo\")\n{plugins}")).unwrap();
        let out = project::build(&root, &Manifest::read(&root).unwrap(), &d);
        let code = |name: &str| out.files.iter().find(|f| f.source_path.ends_with(name)).unwrap();
        let find = code("find_order.nuc");
        let ping = code("ping.nuc");
        if on {
            let errors: Vec<String> = out.files.iter().flat_map(|f| f.diagnostics.iter().filter(|x| x.is_error()).map(|x| x.message.clone())).collect();
            assert!(errors.is_empty(), "{errors:?}");
            assert!(find.code.contains("from synapsis.telemetry import traced"), "{}", find.code);
            assert!(find.code.contains("    @traced(\"orders › usecase › FindOrder.exec\")\n    async def exec(") || find.code.contains("    @traced(\"orders › usecase › FindOrder.exec\")\n    def exec("), "{}", find.code);
            assert!(!ping.code.contains("traced("), "{}", ping.code);
            assert!(ping.code.contains("@untraced\nclass Ping:"), "{}", ping.code);
        } else {
            // without the plugin its connection is N0304, and no use case writes a span
            assert!(code("project_config.nuc").diagnostics.iter().any(|x| x.code.id == "N0304"));
            assert!(!find.code.contains("traced"), "{}", find.code);
        }
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// `mcp(...)` of config.nuc (spec 026): the settings of the MCP middleware, a section only `fastapi` declares
/// (`[project.manifest.options.mcp]`). Each name is the dialect's, with a value of its kind; the generated app and the
/// tests' set-up hand them to the runtime. Another dialect has no such section (N0303).
#[test]
fn the_mcp_settings_are_a_section_of_fastapi_only() {
    for (dialect, settings) in [
        ("fastapi", "mcp(rateLimit = 5, rateLimitGlobal = true, rateLimt = 1, errorsTraceback = \"yes\", cacheTtl = \"soon\")\n"),
        ("nestjs", "mcp(rateLimit = 5)\n"),
    ] {
        let root = std::env::temp_dir().join(format!("nuclear-mcp-settings-{dialect}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let config = format!("synapsis(platform = \"backend\", dialect = \"{dialect}\")\napp(name = \"demo\")\nplugins(mcp = true)\n{settings}");
        std::fs::create_dir_all(root.join("config")).unwrap();
        std::fs::write(root.join("config.nuc"), config).unwrap();
        std::fs::write(root.join("config/project_config.nuc"), "appConfig ProjectConfig\n  connections: Connection[] = []\n").unwrap();
        std::fs::create_dir_all(root.join("components/demo/mcp")).unwrap();
        std::fs::write(root.join("components/demo/mcp/demo_server.nuc"), "mcp DemoServer\n  // Answers pong.\n  @tool\n  ping() string\n    \"pong\"\n").unwrap();
        let d = loader(None).load(dialect).0.unwrap();
        let out = project::build(&root, &Manifest::read(&root).unwrap(), &d);
        let config = out.files.iter().find(|f| f.source_path.ends_with("config.nuc")).unwrap();
        let found: Vec<_> = config.diagnostics.iter().filter(|x| x.code.id == "N0303").map(|x| x.message.clone()).collect();
        if dialect == "nestjs" {
            assert!(found.iter().any(|m| m.contains("'mcp' is not a section")), "{found:?}");
        } else {
            assert_eq!(found.len(), 3, "{found:?}");
            assert!(found[0].contains("'rateLimt' is not a setting of mcp(...)"), "{found:?}");
            assert!(found[1].contains("mcp(errorsTraceback = true) or false"), "{found:?}");
            assert!(found[2].contains("mcp(cacheTtl = ...) is a number"), "{found:?}");
            // the settings and the servers are app/mcp_servers.py, which app/main.py imports and the stdio command reads
            let servers = &out.generated.iter().find(|(path, _)| path == "app/mcp_servers.py").unwrap().1;
            // the app's version is the handshake's (serverInfo.version)
            assert!(servers.contains("configure_mcp(\n    app_version=\"0.1.0\",\n    rate_limit=5,\n    rate_limit_global=True,\n)"), "{servers}");
            assert!(servers.contains("SERVERS: list[type] = [\n    DemoServer,\n]"), "{servers}");
            let main = &out.generated.iter().find(|(path, _)| path == "app/main.py").unwrap().1;
            assert!(main.contains("from app.mcp_servers import SERVERS") && main.contains("mcp=SERVERS,"), "{main}");
            let conftest = &out.generated.iter().find(|(path, _)| path == "tests/conftest.py").unwrap().1;
            assert!(conftest.contains("configure_mcp("), "{conftest}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}

/// An MCP server (spec 026): its annotations are written only in an `mcp` (N0314), a `{name}` of a resource's URI is
/// a parameter of the method in any case (N0315), both are FastMCP's calls of the runtime, and the contract lists it.
#[test]
fn an_mcp_server_takes_annotations_only_in_its_kind() {
    let root = std::env::temp_dir().join(format!("nuclear-mcp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let files = [
        ("config.nuc", "synapsis(platform = \"backend\", dialect = \"fastapi\")\napp(name = \"demo\")\nplugins(mcp = true)\n"),
        ("config/project_config.nuc", "appConfig ProjectConfig\n  connections: Connection[] = []\n"),
        (
            "components/notes/mcp/notes_server.nuc",
            "mcp NotesServer\n  // A note by its id.\n  @resource(\"notes://{noteId}\")\n  note(noteId: int) string\n    \"note ${noteId}\"\n\n  // A wrong one.\n  @resource(\"notes://{owner}/{id}\")\n  byOwner(id: int) string\n    \"\"\n\n  // Adds a note.\n  @tool(title = \"Add\", annotations = { \"readOnlyHint\": false })\n  addNote(text: string) string\n    text\n\n  // Its query and a name inside a segment.\n  @resource(\"notes://all{?pageSize,sort}\")\n  all(pageSize: int = 10, sort: string = \"id\") string\n    \"\"\n\n  // A wrong query.\n  @resource(\"notes://some{?limt}\")\n  some(limit: int = 1) string\n    \"\"\n\n  // Inside a segment.\n  @resource(\"files://{fileName}.json\")\n  json(fileName: string) string\n    \"\"\n\n  // A rule of a parameter.\n   * @param count how many notes\n  @tool\n  bounded(@min(1) count: int) int\n    count\n",
        ),
        ("components/notes/domain/usecases/find_note.nuc", "usecase FindNote\n  @tool\n  exec(id: int) Result<Error, int>\n    Ok(id)\n"),
        ("components/notes/domain/usecases/count_notes.nuc", "usecase CountNotes\n  exec(@min(1) limit: int) Result<Error, int>\n    Ok(limit)\n"),
        ("components/notes/mcp/more_notes_server.nuc", "mcp MoreNotesServer: NotesServer\n  instructions: string = \"More notes.\"\n"),
        ("components/notes/domain/models/note_view.nuc", "NoteBase\n  id: int\n\nNoteView: NoteBase\n  title: string\n"),
    ];
    for (rel, text) in files {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let d = loader(None).load("fastapi").0.unwrap();
    let out = project::build(&root, &Manifest::read(&root).unwrap(), &d);
    let code = |name: &str| out.files.iter().find(|f| f.source_path.ends_with(name)).unwrap();
    let codes = |name: &str| code(name).diagnostics.iter().map(|x| (x.code.id, x.message.clone())).collect::<Vec<_>>();
    // a URI template's every expression is checked: a segment's, a query's (`{?a,b}`), one inside a segment
    let server = codes("notes_server.nuc");
    assert_eq!(server.len(), 2, "{server:?}");
    assert!(server.iter().all(|c| c.0 == "N0315"), "{server:?}");
    assert!(server[0].1.contains("{owner}"), "{server:?}");
    assert!(server[1].1.contains("{limt}"), "{server:?}");
    let usecase = codes("find_note.nuc");
    assert_eq!(usecase.iter().map(|c| c.0).collect::<Vec<_>>(), ["N0314"], "{usecase:?}");
    let py = &code("notes_server.nuc").code;
    // a parameter's rule is written where the kind reads it, and refused where it would be lost
    let lost = codes("count_notes.nuc");
    assert_eq!(lost.iter().map(|c| c.0).collect::<Vec<_>>(), ["N0218"], "{lost:?}");
    assert!(lost[0].1.contains("@min of the parameter 'limit'"), "{lost:?}");
    assert!(py.contains("class NotesServer(Mcp):"), "{py}");
    // a server extends another (its tools, resources and prompts are its own too); a kind that writes no base refuses one
    assert!(code("more_notes_server.nuc").code.contains("class MoreNotesServer(NotesServer):"), "{}", code("more_notes_server.nuc").code);
    let base = codes("note_view.nuc");
    assert_eq!(base.iter().map(|c| c.0).collect::<Vec<_>>(), ["N0218"], "{base:?}");
    assert!(base[0].1.contains("does not write a base: ': NoteBase' would be lost"), "{base:?}");
    assert!(py.contains("def bounded(self, count: Annotated[int, Ge(1), Field(description=\"how many notes\")]) -> int:"), "{py}");
    assert!(py.contains("@Mcp.resource(\"notes://{noteId}\")\n    def note(self, note_id: int) -> str:"), "{py}");
    assert!(py.contains("@Mcp.tool(title=\"Add\", annotations={\"readOnlyHint\": False})\n    def add_note(self, text: str) -> str:"), "{py}");
    // the contract lists the servers for the editors' inspector: with two, each at /mcp/<name>
    let contract = nuclear_transpile::contract::contract(&root, &Manifest::read(&root).unwrap(), &d);
    assert_eq!(contract["mcp"]["NotesServer"], serde_json::json!({ "name": "notes-server", "component": "notes", "path": "/mcp/notes-server" }));
    let _ = std::fs::remove_dir_all(&root);
}

/// `--monitor` (spec 015): each function and method of a project measured with its Nuclear name and its line, the
/// runtime written once; without it nothing of the monitor is in the output (the goldens prove the rest).
#[test]
fn the_monitor_measures_each_function_only_when_asked() {
    let root = tree("examples/projects/greetings");
    for dialect in ["dart", "typescript", "python"] {
        let (d, _) = loader(None).load(dialect);
        let d = d.unwrap();
        let mut manifest = Manifest::read(&root).unwrap();
        let off = project::build(&root, &manifest, &d);
        assert!(off.files.iter().all(|f| !f.code.contains("NuclearMonitor")), "{dialect}: measured without --monitor");
        assert!(off.generated.iter().all(|(p, _)| !p.contains("nuclear/monitor")), "{dialect}: a runtime without --monitor");
        manifest.monitor = true;
        manifest.monitor_url = "http://127.0.0.1:4100/token/key".into();
        let on = project::build(&root, &manifest, &d);
        let runtime: Vec<_> = on.generated.iter().filter(|(p, _)| p.contains("nuclear/monitor")).collect();
        // Dart's browser part is a file of its own (its import exists only there); the others branch inside
        let parts = if dialect == "dart" { 2 } else { 1 };
        assert_eq!(runtime.len(), parts, "{dialect}: {:?}", on.generated.iter().map(|(p, _)| p).collect::<Vec<_>>());
        assert!(runtime[0].1.contains("class NuclearMonitor"), "{dialect}: {}", runtime[0].1);
        if dialect != "python" {
            assert!(runtime[0].1.contains("'http://127.0.0.1:4100/token/key'"), "{dialect}: the collector's address");
        }
        if dialect == "dart" {
            assert!(runtime[1].0.ends_with("nuclear/monitor_web.dart") && runtime[1].1.contains("dart:js_interop"));
        }
        let store = on.files.iter().find(|f| f.source_path.ends_with("users/user_store.nuc")).unwrap();
        let site = ["'UserStore.find', 'users/user_store.nuc', 7", "\"UserStore.find\", \"users/user_store.nuc\", 7"];
        assert!(site.iter().any(|s| store.code.contains(s)), "{dialect}:\n{}", store.code);
        assert!(store.code.contains("NuclearMonitor.exit"), "{dialect}:\n{}", store.code);
        assert!(on.files.iter().all(|f| f.diagnostics.iter().all(|x| !x.is_error())), "{dialect}: errors with --monitor");
    }
}

/// `[project] lazy_imports` (ADR-lang-0012): an import whose names only function bodies use goes into the narrowest
/// block of each function that holds its uses (a one-line arm too); a name in a signature, in top-level code or a
/// function with a local of that name keeps it at the top; off, and in TypeScript, every import stays at the top.
#[test]
fn lazy_imports_move_into_the_blocks_that_use_them() {
    let root = std::env::temp_dir().join(format!("nuclear-project-lazy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let files = [
        ("tools/heavy.nuc", "heavyLine(n: int) int\n  n + 1\n\nHeavy\n  n: int = 0\n"),
        ("tools/light.nuc", "lightLine(n: int) int\n  n\n"),
        (
            "main.nuc",
            "use textwrap{ dedent }\nuse json\n\n// what a command runs\nrun(args: string[]) int\n  code = match args[0]\n    \"heavy\" -> heavyLine(1)\n    \"light\" -> lightLine(2)\n    _ -> 0\n  print(dedent(\"x\"))\n  code\n\nkeep(h: Heavy) int\n  h.n\n\nshadow(n: int) int\n  json = n\n  json\n\neach(xs: string[]) void\n  for x in xs\n    print(lightLine(x.length))\n\nencoded = json.dumps(1)\n",
        ),
    ];
    for (rel, text) in files {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let build = |toml: &str, dialect: &str| {
        std::fs::write(root.join("nuclear.toml"), format!("[project]\nname = \"cli\"\ndialect = \"{dialect}\"\npackage = \"cli\"\n{toml}")).unwrap();
        let manifest = Manifest::read(&root).unwrap();
        let d = loader(None).load(dialect).0.unwrap();
        let out = project::build(&root, &manifest, &d);
        let main = out.files.iter().find(|f| f.source_path.ends_with("main.nuc")).unwrap();
        assert!(main.diagnostics.iter().all(|x| !x.is_error()), "{dialect}: {:?}", main.diagnostics);
        main.code.clone()
    };
    let on = build("lazy_imports = true\n", "python");
    // each arm imports what only it uses; a name used in the whole body is imported at its start
    for want in [
        "    if args[0] == \"heavy\":\n        from cli.tools.heavy import heavy_line\n        code = heavy_line(1)",
        "    elif args[0] == \"light\":\n        from cli.tools.light import light_line\n        code = light_line(2)",
        "def run(args: list[str]) -> int:\n    \"\"\"what a command runs\"\"\"\n    from textwrap import dedent\n",
        // never inside a loop
        "def each(xs: list[str]) -> None:\n    from cli.tools.light import light_line\n    for x in xs:",
    ] {
        assert!(on.contains(want), "{want}\n--- in ---\n{on}");
    }
    // a name of a signature (Heavy) and a name top-level code uses (json) stay at the top
    assert!(on.contains("from cli.tools.heavy import Heavy\n") && on.contains("import json\n"), "{on}");
    assert!(!on.contains("from textwrap import dedent\n\n") && on.matches("import dedent").count() == 1, "{on}");
    // off, and in TypeScript: every import at the top, as an expert writes them
    let off = build("", "python");
    assert!(off.contains("from cli.tools.heavy import Heavy, heavy_line") && off.contains("from textwrap import dedent"), "{off}");
    assert!(off.contains("code = heavy_line(1) if args[0] == \"heavy\""), "{off}");
    let ts = build("lazy_imports = true\n", "typescript");
    assert!(ts.contains("import { Heavy, heavyLine } from './tools/heavy';"), "{ts}");
    let _ = std::fs::remove_dir_all(&root);
}

/// Spec 021: every `env()` of a platform project is in the contract (`env`); a client's values module carries only the
/// values its code reads, escaped for the target; a name that is not a literal is N0310.
#[test]
fn environment_variables_reach_the_contract_and_the_client() {
    for (example, module) in [("examples/examples-web/characters", "src/nuclear_env.ts"), ("examples/examples-flutter-dialect/clean-flutter-project", "lib/nuclear_env.dart")] {
        let root = std::env::temp_dir().join(format!("nuclear-env-{}-{}", std::process::id(), module.replace('/', "_")));
        let _ = std::fs::remove_dir_all(&root);
        copy_tree(&tree(example), &root);
        std::fs::write(root.join("shared/env_reader.nuc"), "token() string = env(\"APP_TOKEN\")\n").unwrap();
        let mut manifest = Manifest::read(&root).unwrap();
        let d = loader(None).load(&manifest.dialect).0.unwrap();
        let contract = nuclear_transpile::contract::contract(&root, &manifest, &d);
        let names: Vec<(&str, bool, bool)> = contract["env"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| (v["name"].as_str().unwrap(), v["required"] == true, v["client"] == true))
            .collect();
        assert_eq!(names, vec![("API_URL", false, true), ("APP_TOKEN", true, true)], "{example}");
        assert_eq!(contract["env"][0]["uses"][0]["file"], "config/project_config.nuc");
        assert_eq!(contract["env"][0]["default"], "https://rickandmortyapi.com/api/");
        manifest.env = [("API_URL", "https://x/$y\"z"), ("UNREAD", "never")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let out = project::build(&root, &manifest, &d);
        let (_, text) = out.generated.iter().find(|(p, _)| p == module).unwrap_or_else(|| panic!("{example}: no {module}"));
        assert!(!text.contains("UNREAD"), "{text}");
        let want = if module.ends_with(".dart") { r#""API_URL": "https://x/\$y\"z","# } else { r#""API_URL": "https://x/$y\"z","# };
        assert!(text.contains(want), "{text}");
        std::fs::write(root.join("shared/env_reader.nuc"), "token(n: string) string = env(n)\n").unwrap();
        let out = project::build(&root, &manifest, &d);
        let codes: Vec<&str> = out.files.iter().flat_map(|f| f.diagnostics.iter().map(|x| x.code.id)).collect();
        assert!(codes.contains(&"N0310"), "{codes:?}");
        let _ = std::fs::remove_dir_all(&root);
    }
}

/// The contract read without a dialect says what the transpiler's says of a project, but for the dialect's name.
#[test]
fn the_contract_without_a_dialect_is_the_transpilers() {
    use nuclear_transpile::contract::{Platform, contract, of_platform};
    // the folder that holds the groups of backend examples (`examples-backend`, `onboarding`...)
    let examples = tree("examples/examples-backend/store_api").parent().and_then(Path::parent).unwrap().to_path_buf();
    let mut compared = 0;
    for group in std::fs::read_dir(&examples).unwrap().flatten() {
        for project in std::fs::read_dir(group.path()).into_iter().flatten().flatten() {
            let root = project.path();
            let Ok(manifest) = Manifest::read(&root) else { continue };
            let (Some(dialect), _) = loader(None).load(&manifest.dialect) else { continue };
            if dialect.platform.as_deref() != Some("backend") {
                continue;
            }
            let kinds: Vec<&str> = dialect.kinds.keys().map(String::as_str).collect();
            let folder_kind = |path: &str| project::default_kind(&dialect, path);
            let out = project::output_dir(&manifest, &dialect);
            let platform = Platform { name: "backend", kinds: &kinds, folder_kind: &folder_kind, skip: &[&out, "config.nuc"] };
            let own = of_platform(&root, &manifest.name, &manifest.version, &platform);
            let mut theirs = contract(&root, &manifest, &dialect);
            theirs["dialect"] = serde_json::Value::Null;
            assert_eq!(own, theirs, "{}", root.display());
            compared += 1;
        }
    }
    assert!(compared >= 4, "only {compared} backend examples were compared");
}
