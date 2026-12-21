//! `synapsis create` and `nuclear make`: the skeleton files of a project and of each kind.
//! Every file is NuclearLang; names are given in snake_case (`user_profile`) and written in PascalCase
//! where the language asks for it (`UserProfileScreen`).

use std::path::{Path, PathBuf};

/// The manifest of a project of the framework.
pub const MANIFEST: &str = "config.nuc";

/// The config.nuc of a new project.
pub fn template(name: &str) -> String {
    format!(
        r#"// The project's pubspec: synapsis writes build/app/pubspec.yaml from it.
// Synapsis adds by itself (not written here): synapsis, flutter_bloc, fpdart, go_router,
// json_annotation; for code generation and tests: build_runner, json_serializable, mocktail, bloc_test,
// integration_test (and flutter_native_splash with @splash). Full list: build/app/pubspec.yaml.
// Only third-party packages the framework does not use (the ones above cannot be added).
// `nuclear flutter add <package>` adds a package here and generates its type definitions.
// The platform this project is written for and the dialect it is built with (ADR-synapsis-0002).
synapsis(platform = "mobile", dialect = "flutter")

app(
  name = "{name}",
  description = "A Synapsis app.",
  version = "1.0.0+1",
  usesMaterialDesign = true,
)
"#
    )
}

/// `user_profile` → `UserProfile`.
pub fn pascal(snake: &str) -> String {
    snake
        .split(['_', '-', ' '])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect()
}

/// `UserProfile` or `user-profile` → `user_profile`.
pub fn snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() {
            if i > 0 && !out.ends_with('_') {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else if c == '-' || c == ' ' {
            out.push('_');
        } else {
            out.push(c);
        }
    }
    out
}

fn fill(template: &str, vars: &[(&str, &str)]) -> String {
    vars.iter().fold(template.to_string(), |t, (k, v)| t.replace(&format!("{{{k}}}"), v))
}

/// The files of one generator, relative to the project root.
pub type Files = Vec<(PathBuf, String)>;

const MAIN: &str = r#"main() void
  ~startSynapsis()
  runApp(App())

stateless App
  build(context: BuildContext) Widget
    MaterialApp.router(
      title = "{Name}",
      locale = Translations.locale,
      supportedLocales = Translations.supportedLocales,
      localizationsDelegates = Translations.delegates,
      routerConfig = appRouter,
      builder = (context, child) => NetworkWrapper(child = child!),
    )
"#;

const PROJECT_CONFIG: &str = r#"// Global configuration: the connections and the services of the whole app.
appConfig ProjectConfig
  connections: Connection[] = [
    Http(
      baseUrl = "https://api.example.com/",
      connectTimeout = Duration(seconds = 10),
      receiveTimeout = Duration(seconds = 10),
      interceptors = [SessionInterceptor(), HttpLogInterceptor()],
    ),
  ]
  globals: Global[] = [
    Events(),
    SessionManager(timeout = Duration(minutes = 30)),
    NetworkManager(),
    // the app's languages: each one has its texts in assets/i18n/<locale>/<component>.json
    Translations(locales = ["en"]),
  ]
"#;

const COMPONENT: &str = r#"// Facade of the {name} component: the only part other components can use.
appcomponent {Name}Component
  hello() = Hello{Name}UseCase.exec
"#;

const HELLO_USECASE: &str = r#"usecase Hello{Name}UseCase
  exec() Result<string, string[]>
    Ok(["Hello from {name}"])
"#;

const STATE: &str = r#"// Each field is a state of the screen; a boolean state carries no data.
{State}
  (items: string[], error: string, loading: boolean)
"#;

const MANAGER: &str = r#"@stateModel({State})
statemanager {Manager}
  (component: {Name}Component)
    load()

  @state({State}.loading)
  loading()

  // the screen's data: call a use case of the component here (`component.<alias>()`); a component made by
  // `gen resource` has no `hello`, so the skeleton assumes none
  @before(loading)
  @state({State}.items)
  load() Result<string, string[]>
    Ok([])
"#;

const SCREEN: &str = r#"@screen(route = "{route}", providers = [{Manager}])
stateless {Screen}Screen
  build(context: BuildContext) Widget
    Scaffold(
      appBar = AppBar(title = Text("{Screen}")),
      body = {State}Builder<{Manager}>(
        loading = () => Center(child = CircularProgressIndicator()),
        items = (items) => ListView(children = items.map(i => ListTile(title = Text(i)))),
        error = (message) => Center(child = Text(message)),
      ),
    )
"#;

const USECASE: &str = r#"usecase {Item}UseCase
  exec(id: int) Result<string, string>
    Ok("{item} ${id}")
"#;

const REPOSITORY: &str = r#"// Each method without a body is an http call of the connection in config/project_config.nuc.
@repository(path = "{item}")
repository {Item}Repository
  @get(path = ":id")
  getOne(id: int) Result<string, {Item}>

  @get(cache = true)
  getAll(page: int) Result<string, {Item}[]>
"#;

const MODEL: &str = r#"{Item}
  id: int
  name: string
"#;

const SERVICE: &str = r#"{kind} {Item}
  run(value: string) string
    value
"#;

const EVENT: &str = r#"// Global event: `Events.publish({Item}(...))`, `Events.subscribe<{Item}>(...)`, `EventListener<{Item}>(...)`.
event {Item}
  message: string
"#;

const TEST: &str = r#"// Tests: @test (unit), @states (a statemanager, bloc_test) and @widget (a screen). @mock([X]) puts a
// mocktail mock of X in the injector; X.method() is the instance of the injector.
@mock([Hello{Name}UseCase])
{Name}Test
  setUp()
    when(() => Hello{Name}UseCase.exec()).thenReturn(Ok(["Hello"]))

  @test("the component says hello")
  hello()
    expect({Name}Component.hello(), isOkWith(["Hello"]))
"#;

const CONFIG: &str = r#"// Config of the component: its own connections (repositories use one with @repository(connection = "...")).
config {Name}Config
  connections: Connection[] = [
    Http(connectionName = "{name}", baseUrl = "https://api.example.com/"),
  ]
"#;

const SHARED: &str = r#"// Widget shared by every component.
stateless {Item}
  build(context: BuildContext) Widget
    Text("{Item}")
"#;

const STATEFUL: &str = r#"// A stateful widget shared by every component: it keeps its own state with setState.
stateful {Item}
  _count: int = 0

  _increment() void
    setState()
      _count += 1

  build(context: BuildContext) Widget
    TextButton(
      onPressed = _increment,
      child = Text("${_count}"),
    )
"#;

const GUARD: &str = r#"// Guard: an access check of its own (like CanActivate in NestJS). A screen uses it with
// @screen(route = "/x", acl = { guards: [{Item}Guard], forward: DeniedScreen }).
guard {Item}Guard
  (session: SessionManager)

  canActivate() boolean
    session.value<boolean>("{item}") != false
"#;

const GLOBAL: &str = r#"// Global component: any declaration can use it. A method with @on(Event) runs with every event of that
// type, wherever the user is. Publish one with: Events.publish({Item}(message = "..."))
component {Item}Component
  @on({Item})
  exec(event: {Item}) void
    debugPrint(event.message)
"#;

const PAGE: &str = r#"// A screen shared by the whole app (no component owns it).
@screen({screen})
stateless {Item}Screen
  build(context: BuildContext) Widget
    Scaffold(
      appBar = AppBar(title = Text("{Item}")),
      body = Center(child = Text("{Item}")),
    )
"#;

const INTEGRATION: &str = r#"// Integration test: the real app on a device or emulator (`nuclear test --integration -- -d <device>`).
{Item}Test
  @widget("the app starts")
  starts(tester: WidgetTester)
    ~startSynapsis()
    ~tester.pumpWidget(App())
    ~tester.pumpAndSettle()
    expect(find.byType(App), findsOneWidget)
"#;

/// A new project: only .nuc files (main, config and a `home` component with its screen at `/`).
pub fn project(name: &str) -> Files {
    let n = pascal(name);
    let mut files = vec![
        (PathBuf::from("main.nuc"), fill(MAIN, &[("Name", &n)])),
        (PathBuf::from("config/project_config.nuc"), PROJECT_CONFIG.to_string()),
        (PathBuf::from(MANIFEST), template(name)),
    ];
    files.extend(component("home"));
    files.extend(screen("home", "home", "/", "home_manager", "home_state"));
    with_environment(files)
}

/// The files of the environments (spec 021) a new project gets with its `.nuc`: a `.env` with the defaults of every
/// `env()` its code reads (only when it reads one; a required one, without a default, as a comment), and a `.gitignore`
/// that keeps the local values (`.env*.local`) out of the repository.
fn with_environment(mut files: Files) -> Files {
    let mut lines: Vec<String> = Vec::new();
    for (path, text) in files.iter().filter(|(p, _)| p.extension().is_some_and(|e| e == "nuc")) {
        if path == Path::new(MANIFEST) {
            continue;
        }
        for u in nuclear_transpile::contract::env_uses(&nuclear_syntax::parse(text).file).0 {
            let line = match &u.default {
                Some(d) => format!("{}={}", u.name, dotenv_value(d)),
                None => format!(
                    "# {}=   required (no default): nuclear env set {} --secret --env <environment>",
                    u.name, u.name
                ),
            };
            if !lines.iter().any(|l| l.trim_start_matches("# ").starts_with(&format!("{}=", u.name))) {
                lines.push(line);
            }
        }
    }
    if !lines.is_empty() {
        let head = "# The values every environment starts from (nuclear help env): .env.<environment> changes them for one\n\
                    # environment, .env.local and .env.<environment>.local for this machine only (ignored by git), and a\n\
                    # secret goes to the system's keyring: nuclear env set NAME --secret --env <environment>.\n";
        files.push((PathBuf::from(".env"), format!("{head}{}\n", lines.join("\n"))));
    }
    files.push((
        PathBuf::from(".gitignore"),
        "# the values of one machine and its secrets' fallback (spec 021): never in the repository\n.env*.local\n".into(),
    ));
    files
}

/// A default as a dotenv value: as it is when plain, else in double quotes.
fn dotenv_value(v: &str) -> String {
    if v.chars().all(|c| c.is_ascii_alphanumeric() || "_-./:@,+%".contains(c)) {
        return v.to_string();
    }
    format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\"").replace('$', "\\$").replace('\n', "\\n"))
}

/// A backend project (ADR-synapsis-0002): its manifest and the app's connections; `nuclear build .` builds it with
/// the dialect (`fastapi`, `nestjs`). Components come from the platform's spec (`nuclear help backend`).
/// What `nuclear new` adds to a project's configuration (ADR-synapsis-0007, ADR-synapsis-0008): `websocket`, the
/// app's WebSocket (backend) or a `WebSocket` connection instead of `Http` (web); `token`, the environment variable of
/// the token every request of a backend carries (with `NoOrigin`).
#[derive(Debug, Default, Clone)]
pub struct NewOptions {
    pub websocket: bool,
    pub token: Option<String>,
}

pub fn backend_project(name: &str, dialect: &str, options: &NewOptions) -> Files {
    let plugins = if options.websocket { "sqlite = true, events = true, websocket = true" } else { "sqlite = true" };
    let config = format!(
        "// The platform this project is written for and the dialect it is built with (ADR-synapsis-0002).\n\
         synapsis(platform = \"backend\", dialect = \"{dialect}\")\n\
         app(name = \"{name}\", description = \"A Synapsis backend.\", version = \"0.1.0\")\n\n\
         // The optional parts this project uses, only these go to the generated project (nuclear help backend):\n\
         // sqlite, postgres, mysql, mariadb, redis, kafka, events, websocket, ai, openai, ollama, chroma, telemetry\n\
         plugins({plugins})\n"
    );
    let mut project_config = BACKEND_PROJECT_CONFIG.to_string();
    if options.websocket {
        project_config = project_config.replace(
            "    SQLite(file = env(\"DATABASE\", \"app.sqlite\"), createTables = true),\n",
            "    SQLite(file = env(\"DATABASE\", \"app.sqlite\"), createTables = true),\n    // the same routes over a WebSocket at /ws, and what the app publishes, pushed to the subscribed\n    WebSocketServer(path = \"ws\"),\n",
        );
    }
    if let Some(var) = &options.token {
        project_config.push_str(&format!(
            "  // every route: no request from a web page, and the token of {var} (`Authorization: Bearer <token>`)\n  guards: Guard[] = [NoOrigin(), Token(value = env(\"{var}\"))]\n"
        ));
    }
    with_environment(vec![
        (PathBuf::from(MANIFEST), config),
        (PathBuf::from("config/project_config.nuc"), project_config),
        (PathBuf::from("test/app_test.nuc"), BACKEND_TEST.to_string()),
    ])
}

/// A web project (ADR-web-0001): its manifest, the app entry (the router with every `@screen`) and the app's
/// connections; `nuclear build .` builds it with the `react` dialect. Screens come from the generators.
/// A web project of `dialect`; its `Http` connection points to `backend` (the url of the backend platform's default
/// dialect: where a new backend answers).
pub fn web_project(name: &str, dialect: &str, backend: &str, options: &NewOptions) -> Files {
    let config = format!(
        "// The platform this project is written for and the dialect it is built with (ADR-synapsis-0002, ADR-web-0001).\n\
         synapsis(platform = \"web\", dialect = \"{dialect}\")\n\
         app(name = \"{name}\", description = \"A Synapsis web app.\", version = \"0.1.0\")\n"
    );
    let base = format!("{}/", backend.trim_end_matches('/'));
    let project_config = if options.websocket {
        // the backend's WebSocket (ADR-synapsis-0008): its url with ws(s):// and /ws
        let socket = format!("{}ws", base.replacen("http", "ws", 1));
        WEB_PROJECT_CONFIG_SOCKET.replace("{{socket}}", &socket)
    } else {
        WEB_PROJECT_CONFIG.replace("{{backend}}", &base)
    };
    with_environment(vec![
        (PathBuf::from(MANIFEST), config),
        (PathBuf::from("main.nuc"), WEB_MAIN.to_string()),
        (PathBuf::from("config/project_config.nuc"), project_config),
    ])
}

const WEB_MAIN: &str = r#"// The app: the router with every @screen. index.ts (generated) starts Synapsis and mounts App in #root.
stateless App
  build() Element
    createElement(RouterProvider, router = appRouter())
"#;

const WEB_PROJECT_CONFIG: &str = r#"// The connections and services of the whole app (nuclear help web). API_URL: the backend of each environment
// (.env, .env.<environment>: nuclear env set API_URL <url> --env <environment>).
appConfig ProjectConfig
  connections: Connection[] = [
    Http(baseUrl = env("API_URL", "{{backend}}"), timeout = 5000),
  ]
"#;

const WEB_PROJECT_CONFIG_SOCKET: &str = r#"// The connections and services of the whole app (nuclear help web). The repositories' calls, and what the
// backend pushes, go over its WebSocket; Http(baseUrl = ...) here is the same app over HTTP. API_SOCKET_URL: the
// backend of each environment (.env, .env.<environment>: nuclear env set API_SOCKET_URL <url> --env <environment>).
appConfig ProjectConfig
  connections: Connection[] = [
    WebSocket(url = env("API_SOCKET_URL", "{{socket}}"), timeout = 5000),
  ]
"#;

const BACKEND_TEST: &str = r#"// The first test (nuclear help backend, §2.13): every test runs with the connections open and the databases in
// memory; inject<X>() gives the app's instances, expect(condition) asserts.
tests App
  @test("the app starts with its connections")
  starts() void
    expect(true)
"#;

const BACKEND_PROJECT_CONFIG: &str = r#"// The connections of the whole app: databases, chat models, Kafka, Redis (nuclear help backend, §2.8).
// Each one needs its plugin in config.nuc.
appConfig ProjectConfig
  connections: Connection[] = [
    SQLite(file = env("DATABASE", "app.sqlite"), createTables = true),
  ]
"#;

pub fn component(c: &str) -> Files {
    let n = pascal(c);
    let base = PathBuf::from("components").join(c);
    vec![
        (base.join(format!("{c}_component.nuc")), fill(COMPONENT, &[("Name", &n), ("name", c)])),
        (
            base.join(format!("domain/usecases/hello_{c}_usecase.nuc")),
            fill(HELLO_USECASE, &[("Name", &n), ("name", c)]),
        ),
    ]
}

/// `make screen <c> <s>`: the screen, its state manager (`manager`, snake_case) and its state model
/// (`state`, snake_case).
pub fn screen(c: &str, s: &str, route: &str, manager: &str, state: &str) -> Files {
    let (n, sc, m, st) = (pascal(c), pascal(s), pascal(manager), pascal(state));
    let base = PathBuf::from("components").join(c).join("presentation").join(s);
    let vars = [
        ("Name", n.as_str()),
        ("Screen", sc.as_str()),
        ("Manager", m.as_str()),
        ("State", st.as_str()),
        ("route", route),
    ];
    vec![
        (base.join(format!("state_models/{state}.nuc")), fill(STATE, &vars)),
        (base.join(format!("managers/{manager}.nuc")), fill(MANAGER, &vars)),
        (base.join(format!("{s}_screen.nuc")), fill(SCREEN, &vars)),
    ]
}

/// `make config <c>`: the config of a component (its own connections).
pub fn config(c: &str) -> Files {
    let n = pascal(c);
    vec![(
        PathBuf::from("components").join(c).join(format!("config/{c}_config.nuc")),
        fill(CONFIG, &[("Name", &n), ("name", c)]),
    )]
}

/// `make usecase|repository|model|service|aggregate <component> <name>`.
pub fn in_component(what: &str, c: &str, item: &str) -> Option<Files> {
    let it = pascal(item);
    let vars = [("Item", it.as_str()), ("item", item), ("kind", what)];
    let base = PathBuf::from("components").join(c);
    let (path, text) = match what {
        "usecase" => (base.join(format!("domain/usecases/{item}_usecase.nuc")), USECASE),
        "repository" => (base.join(format!("data/{item}_repository.nuc")), REPOSITORY),
        "model" => (base.join(format!("domain/models/{item}.nuc")), MODEL),
        "service" => (base.join(format!("domain/services/{item}.nuc")), SERVICE),
        "aggregate" => (base.join(format!("domain/aggregates/{item}.nuc")), SERVICE),
        _ => return None,
    };
    let mut files = vec![(path, fill(text, &vars))];
    // a repository returns its model: create it when it does not exist
    if what == "repository" {
        files.push((base.join(format!("domain/models/{item}.nuc")), fill(MODEL, &vars)));
    }
    Some(files)
}

/// `make test <component>`: a test file for a component.
pub fn test(c: &str) -> Files {
    vec![(PathBuf::from(format!("test/{c}_test.nuc")), fill(TEST, &[("Name", &pascal(c))]))]
}

/// `make event <name>` and `make widget <name>`.
pub fn shared(what: &str, item: &str) -> Option<Files> {
    let it = pascal(item);
    let vars = [("Item", it.as_str())];
    match what {
        "event" => Some(vec![(PathBuf::from(format!("shared/events/{item}.nuc")), fill(EVENT, &vars))]),
        "widget" => Some(vec![(PathBuf::from(format!("shared/widgets/{item}.nuc")), fill(SHARED, &vars))]),
        "stateful" => Some(vec![(PathBuf::from(format!("shared/widgets/{item}.nuc")), fill(STATEFUL, &vars))]),
        _ => None,
    }
}

/// `make statemanager|statemodel <component> <screen> <name>`: a state manager (a Cubit) or a state model in
/// a screen's presentation folder (today only `make screen` created them). A standalone statemanager also
/// writes the state model it points at (`<name>` without `_manager`, plus `_state`).
pub fn presentation(what: &str, c: &str, s: &str, name: &str) -> Option<Files> {
    let base = PathBuf::from("components").join(c).join("presentation").join(s);
    match what {
        "statemodel" => {
            let st = pascal(name);
            Some(vec![(base.join(format!("state_models/{name}.nuc")), fill(STATE, &[("State", &st)]))])
        }
        "statemanager" => {
            let state =
                name.strip_suffix("_manager").map_or_else(|| format!("{name}_state"), |b| format!("{b}_state"));
            let (n, m, st) = (pascal(c), pascal(name), pascal(&state));
            let vars = [("Name", n.as_str()), ("Manager", m.as_str()), ("State", st.as_str())];
            Some(vec![
                (base.join(format!("state_models/{state}.nuc")), fill(STATE, &vars)),
                (base.join(format!("managers/{name}.nuc")), fill(MANAGER, &vars)),
            ])
        }
        _ => None,
    }
}

/// `make guard|global|page|integration <name>`: what lives outside the components. `screen` is the
/// `@screen(...)` arguments of a page. A repeated suffix is dropped (`premium_guard` → `PremiumGuard`).
pub fn app_wide(what: &str, name: &str, screen: &str) -> Option<Files> {
    let suffix = match what {
        "guard" => "_guard",
        "global" => "_component",
        "page" => "_screen",
        "integration" => "_test",
        _ => return None,
    };
    let item = name.strip_suffix(suffix).unwrap_or(name);
    let it = pascal(item);
    let vars = [("Item", it.as_str()), ("item", item), ("screen", screen)];
    let files = match what {
        "guard" => vec![(PathBuf::from(format!("shared/guards/{item}_guard.nuc")), fill(GUARD, &vars))],
        // the component listens to an event of its own name: create it when it does not exist
        "global" => vec![
            (PathBuf::from(format!("shared/components/{item}_component.nuc")), fill(GLOBAL, &vars)),
            (PathBuf::from(format!("shared/events/{item}.nuc")), fill(EVENT, &vars)),
        ],
        "page" => vec![(PathBuf::from(format!("shared/screens/{item}_screen.nuc")), fill(PAGE, &vars))],
        _ => vec![(PathBuf::from(format!("integration_test/{item}_test.nuc")), fill(INTEGRATION, &vars))],
    };
    Some(files)
}

/// What happened to one file of a generator: written, or kept because it existed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wrote {
    Created,
    Kept,
}

/// A generated file stays inside the project: a name with `/`, `..` or a root (`make controller x ../../evil`, an
/// agent's arguments through the MCP server) is refused before anything is written (spec 018 M7).
pub fn inside(rel: &Path) -> std::io::Result<()> {
    use std::path::Component;
    if rel.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir)) {
        return Ok(());
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        format!("'{}' leaves the project: a name is letters, digits and _", rel.display()),
    ))
}

/// Writes the files under `root`; an existing file is kept (generators never overwrite code).
pub fn write(root: &Path, files: &Files) -> std::io::Result<Vec<(Wrote, PathBuf)>> {
    files.iter().try_for_each(|(rel, _)| inside(rel))?;
    let mut report = Vec::new();
    for (rel, text) in files {
        let p = root.join(rel);
        if p.exists() {
            report.push((Wrote::Kept, rel.clone()));
            continue;
        }
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&p, text)?;
        report.push((Wrote::Created, rel.clone()));
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(pascal("user_profile"), "UserProfile");
        assert_eq!(snake("UserProfile"), "user_profile");
        assert_eq!(snake("user-profile"), "user_profile");
    }

    #[test]
    fn every_skeleton_parses() {
        let mut files = project("demo_app");
        files.extend(backend_project("demo_api", "fastapi", &NewOptions::default()));
        files.extend(web_project("demo_web", "react", "http://localhost:8000", &NewOptions::default()));
        files.extend(in_component("usecase", "home", "find_user").unwrap());
        files.extend(in_component("repository", "home", "user").unwrap());
        files.extend(in_component("service", "home", "user_mapper").unwrap());
        files.extend(in_component("aggregate", "home", "cart").unwrap());
        files.extend(shared("event", "force_update").unwrap());
        files.extend(shared("widget", "offline_banner").unwrap());
        files.extend(shared("stateful", "counter_box").unwrap());
        files.extend(config("home"));
        files.extend(screen("home", "profile", "/profile", "account_manager", "account_view_state"));
        files.extend(presentation("statemanager", "home", "detail", "detail_manager").unwrap());
        files.extend(presentation("statemodel", "home", "detail", "extra_state").unwrap());
        files.extend(test("home"));
        files.extend(app_wide("guard", "premium_guard", "").unwrap());
        files.extend(app_wide("global", "force_logout", "").unwrap());
        files.extend(app_wide("page", "denied", r#"route = "/denied""#).unwrap());
        files.extend(app_wide("page", "not_found", "notFound = true").unwrap());
        files.extend(app_wide("integration", "app", "").unwrap());
        assert!(files.iter().any(|(p, _)| p.ends_with("shared/guards/premium_guard.nuc")));
        for (path, text) in files.iter().filter(|(p, _)| p.extension().is_some_and(|e| e == "nuc")) {
            let parsed = nuclear_syntax_check(text);
            assert!(parsed.is_empty(), "{}: {parsed:?}", path.display());
        }
    }

    /// What `nuclear new` writes compiles with its dialect, not only parses (a target name such as `toList` in the
    /// mobile skeleton passed the parse and failed every new project's check).
    #[test]
    fn every_new_project_compiles_with_its_dialect() {
        let l = nuclear_dialect::Loader::of(Vec::new(), &[nuclear_dialect::Home::tree()]);
        for (dialect, files) in [
            ("flutter", project("demo_app")),
            ("fastapi", backend_project("demo_api", "fastapi", &NewOptions::default())),
            ("nestjs", backend_project("demo_api", "nestjs", &NewOptions::default())),
            ("react", web_project("demo_web", "react", "http://localhost:8000", &NewOptions::default())),
            // real time and guards (ADR-synapsis-0007, ADR-synapsis-0008)
            ("fastapi", backend_project("demo_api", "fastapi", &live())),
            ("nestjs", backend_project("demo_api", "nestjs", &live())),
            ("react", web_project("demo_web", "react", "http://localhost:8000", &live())),
        ] {
            let Some(d) = l.load(dialect).0 else {
                eprintln!("skipped {dialect}: its platform repository is not in this working tree");
                continue;
            };
            let root = std::env::temp_dir().join(format!("synapsis-new-{dialect}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            for (path, text) in &files {
                let f = root.join(path);
                std::fs::create_dir_all(f.parent().unwrap()).unwrap();
                std::fs::write(f, text).unwrap();
            }
            let m = nuclear_transpile::project::Manifest::read(&root).unwrap();
            let out = nuclear_transpile::project::build(&root, &m, &d);
            let errors: Vec<String> = out
                .files
                .iter()
                .flat_map(|f| f.diagnostics.iter().filter(|x| x.is_error()).map(move |x| format!("{}: {}", f.source_path.display(), x.message)))
                .collect();
            assert!(errors.is_empty(), "{dialect}: {errors:?}");
            let _ = std::fs::remove_dir_all(&root);
        }
    }

    #[test]
    fn a_new_project_has_the_defaults_of_its_environment() {
        let get = |files: &Files, name: &str| files.iter().find(|(p, _)| p == Path::new(name)).map(|(_, t)| t.clone());
        let api = backend_project("demo_api", "fastapi", &live());
        let dotenv = get(&api, ".env").expect("a backend reads env()");
        assert!(dotenv.contains("\nDATABASE=app.sqlite\n"), "{dotenv}");
        assert!(dotenv.contains("# DEMO_TOKEN=   required"), "{dotenv}");
        assert!(get(&api, ".gitignore").unwrap().contains("\n.env*.local\n"));
        let web = web_project("demo_web", "react", "http://localhost:8000", &NewOptions::default());
        assert!(get(&web, ".env").unwrap().contains("\nAPI_URL=http://localhost:8000/\n"));
        // the mobile skeleton reads no variable: no .env, but the .gitignore
        let app = project("demo_app");
        assert!(get(&app, ".env").is_none() && get(&app, ".gitignore").is_some());
        assert_eq!(dotenv_value("a b$\"c"), "\"a b\\$\\\"c\"");
    }

    fn live() -> NewOptions {
        NewOptions { websocket: true, token: Some("DEMO_TOKEN".into()) }
    }

    fn nuclear_syntax_check(text: &str) -> Vec<String> {
        nuclear_transpile::check(text, None).iter().map(|d| d.message.clone()).collect()
    }
}

#[cfg(test)]
mod inside_tests {
    use super::*;

    #[test]
    fn a_name_never_leaves_the_project() {
        assert!(inside(Path::new("components/tasks/api/tasks_controller.nuc")).is_ok());
        assert!(inside(Path::new("components/tasks/api/../../../evil.nuc")).is_err());
        assert!(inside(Path::new("/etc/evil.nuc")).is_err());
        let files: Files = vec![(PathBuf::from("a.nuc"), String::new()), (PathBuf::from("../b.nuc"), String::new())].into_iter().collect();
        let dir = std::env::temp_dir().join(format!("nuclear-inside-{}", std::process::id()));
        assert!(write(&dir, &files).is_err());
        assert!(!dir.join("a.nuc").exists(), "nothing is written when one file would leave the project");
    }
}
