//! `nuclear`: the transpiler's command line.

mod agent;
mod atlas;
mod env;
mod framework;
mod update;

use nuclear_diag::{Diagnostic, SourceFile, json_items, render_text};
use nuclear_dialect::{Dialect, Loader, Report};
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage:
  nuclear help [<topic>|<command>]                            this help, a documentation topic or the usage of a command
  nuclear help start                                          begin here (an agent with no context too): what Nuclear is, the rules, the cycle
  nuclear help atlas [--json]                                 every documentation topic, by group
  nuclear --version                                           the version installed (also -V and version)
  nuclear update [--reinstall]                                install the latest release now (the installer, run again; nothing when it
                                                              is already here, --reinstall: all the same). Automatic: a newer release
                                                              (looked for once a day, on a use) installs itself when you stop working
                                                              (30 min without a use) or within 12 hours; --check [--json] says what
                                                              is known, --auto on|off, NUCLEAR_AUTO_UPDATE=0 or CI: never
  nuclear help <word>|words|layout --dialect <name>           a kind, decorator or header word of the dialect (words: all; layout: where each kind's file goes)
  nuclear build <file.nuc> --dialect <name|path> [-o <out>]   transpile (prints to stdout without -o)
  nuclear build <folder> [-o <out>]                           transpile a project (folder with nuclear.toml)
  nuclear check <folder> [--json]                             report the errors of every file of a project
  nuclear check <file.nuc> [--dialect <name|path>] [--json]   report errors (JSON for agents and the LSP)
  nuclear fix <folder|file.nuc> [--dialect|--platform]        apply every exact fix of the errors (the editor's quick
                                                              fixes), then report what is left
  --platform backend|mobile|web                               instead of --dialect: the platform's default dialect
                                                              (the Nuclear of a platform is the same in all of them)
  nuclear fmt <file.nuc|folder>... [--check]                  rewrite the files in the canonical layout (spacing,
                                                              indentation, blank lines; never reorders); --check
                                                              only lists the files that would change (exit 1)
  nuclear tokens <file.nuc>                                   print the tokens produced by the lexer
  nuclear ast <file.nuc>                                      print the syntax tree
  nuclear dialect list                                        list the dialects found
  nuclear dialect check <name|path> [--json]                  validate a dialect's files
  nuclear kind new <name> -p <platform> -d <dialect>          a kind package skeleton in kinds/<name>/ (ADR-synapsis-0004)
  nuclear spec [--dialect <name>|--platform <p>] [--brief]    print the base language and dialect format (for agents);
                                                              with --dialect, also the spec of the dialect and its parents;
                                                              --brief: the short sheet (what changes from TS/Dart);
                                                              --platform alone: the platform's sheet and its topics
  nuclear agent init [--dialect <name>]                       AGENTS.md, CLAUDE.md, a Cursor rule and a Claude Code hook for AI agents
  nuclear agent hook                                          (the hook: checks the .nuc an agent edited; reads the tool call on stdin)
  nuclear contracts list                                      the contracts the project (current folder) declares and their state
  nuclear contracts update [<name>...]                        fetch each contract (a url: GET <url>/.nuclear/contract.json; a path:
                                                              its .nuclear/contract.json) and regenerate contracts/<name>/*.nuc
  nuclear defs list [--dialect <name>]                        list the type definitions packages (all, or the dialect's)
  nuclear defs show <Name|Name.member> --dialect <name> [--json] [--inherited]
                                                              print a declaration of the type definitions
  nuclear defs search <text> --dialect <name>                 find declarations whose name contains <text>

options:
  --dialect-path <dir>   extra directory with dialects (repeatable; also $NUCLEAR_DIALECT_PATH, ':'-separated)
  --defs-path <dir>      extra type definitions repository (repeatable; also $NUCLEAR_DEFS_PATH); the defs/
                         folder next to each dialects/ folder is always searched";

/// Where a project keeps its normative text (a language's rules, a dialect's equivalences, a platform's kinds) and
/// what its users read.
const REFERENCE: &str = "docs/07-reference";
const GUIDES: &str = "docs/08-guides";

/// Where the documents of the atlas, the dialects' specs and briefs are: the folders of the installation and
/// of this working tree that have a `docs/` (the framework's, each language's, each platform's).
fn doc_roots() -> Vec<PathBuf> {
    nuclear_dialect::homes().iter().flat_map(|h| h.roots()).collect()
}

fn read_doc(rel: &str) -> Option<String> {
    doc_roots().iter().find_map(|r| std::fs::read_to_string(r.join(rel)).ok())
}

/// `nuclear help`: what nuclear is, its commands, the documentation topics and the dialects.
fn help(l: &Loader) -> String {
    let mut out = String::from(
        "NuclearLang: a minimal language for AI agents, transpiled to other technologies through declarative \
         dialects (.nuc → .ts / .dart / .py).\n\n",
    );
    out.push_str(USAGE);
    out.push_str("\n\nNew here (an agent with no context too): nuclear help start\n\n");
    out.push_str(&atlas::atlas());
    out.push_str("\ndialects: nuclear help <dialect> · nuclear spec --dialect <name> (everything, for agents)\n");
    for name in l.available() {
        if let (Some(d), _) = l.load(&name) {
            out.push_str(&format!("  {name:<13} {} — {}\n", d.chain.join(" → "), d.description));
        }
    }
    out.push_str("\nprojects of the framework (`nuclear new`, then inside the project):\n\n");
    out.push_str(&framework::usage());
    out
}

/// `nuclear help <topic|command>`: a documentation topic, or the usage lines of a command.
const DOC_SECTIONS: &[&str] = &["kinds", "decorators", "words"];

/// `nuclear help <word> --dialect <d>`: the editor documentation of a kind, decorator or header word of the
/// dialect (docs.toml of its chain); `words` lists them all with their first line.
fn dialect_word(l: &Loader, dialect: &str, word: &str) -> Result<String, String> {
    let (Some(d), _) = l.load(dialect) else { return Err(format!("dialect '{dialect}' not found")) };
    let word = word.trim_start_matches('@');
    if word == "layout" {
        if d.layout.is_empty() {
            return Err(format!("dialect '{dialect}' has no platform layout (only the dialects of a platform have one)"));
        }
        let mut out = format!(
            "where each kind's file goes in a {} project ({{component}}, {{screen}}: folders; {{file}}: the name in snake_case)\n\n",
            d.platform.as_deref().unwrap_or(dialect)
        );
        for (kind, path) in &d.layout {
            out.push_str(&format!("  {kind:<14} {path}\n"));
        }
        return Ok(out);
    }
    let names = |section: &str| d.doc_names(section);
    if word == "words" {
        let mut out = format!("dialect {dialect}: nuclear help <word> --dialect {dialect}\n");
        for section in DOC_SECTIONS {
            let found: Vec<String> = names(section)
                .into_iter()
                .filter_map(|n| {
                    let doc = d.doc(section, &n)?;
                    let first = doc.lines().next().unwrap_or("").replace("**", "");
                    let at = if *section == "decorators" { "@" } else { "" };
                    Some(format!("  {at}{n:<18} {first}"))
                })
                .collect();
            if !found.is_empty() {
                out.push_str(&format!("\n{section}:\n{}\n", found.join("\n")));
            }
        }
        return Ok(out);
    }
    for section in DOC_SECTIONS {
        if let Some(doc) = d.doc(section, word) {
            return Ok(format!("{}\n", atlas::resolve(&doc, &atlas::found())));
        }
    }
    if let Some(text) = help_topic(word) {
        return Ok(text);
    }
    // a class of the target (Duration, EdgeInsets): what its type definitions say
    if let Some((package, decl)) = d.typedefs.get(word) {
        return Ok(format!(
            "'{word}' is a class of the target, not a word of Nuclear: its type definitions (inherited members too: nuclear defs show {word} --inherited --dialect {dialect})\n{}",
            nuclear_dialect::defs::render(package, decl)
        ));
    }
    let elsewhere = match atlas::mentions(word).as_slice() {
        [] => String::new(),
        found => format!("; it is explained in: {} (nuclear help <topic>)", found.join(", ")),
    };
    Err(format!("'{word}' is not a documented word of dialect '{dialect}' (all: nuclear help words --dialect {dialect}){elsewhere}"))
}

fn help_topic(topic: &str) -> Option<String> {
    if topic == "atlas" {
        return Some(atlas::atlas());
    }
    if let Some(text) = atlas::text(topic) {
        return Some(text);
    }
    let prefix = format!("  nuclear {topic} ");
    let lines: Vec<&str> = USAGE.lines().filter(|l| l.starts_with(&prefix)).collect();
    (!lines.is_empty()).then(|| format!("usage:\n{}\n", lines.join("\n")))
}

#[derive(Default)]
struct Args {
    positional: Vec<String>,
    json: bool,
    dialect: Option<String>,
    platform: Option<String>,
    out: Option<String>,
    dialect_paths: Vec<PathBuf>,
    defs_paths: Vec<PathBuf>,
    inherited: bool,
    brief: bool,
    check: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut a = Args {
        positional: Vec::new(),
        json: false,
        dialect: None,
        platform: None,
        out: None,
        dialect_paths: Vec::new(),
        defs_paths: Vec::new(),
        inherited: false,
        brief: false,
        check: false,
    };
    let mut it = std::env::args().skip(1).filter(|a| a != "--monitor");
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--json" => a.json = true,
            "--dialect" | "-d" => a.dialect = Some(it.next().ok_or("--dialect needs a value")?),
            "--platform" | "-p" => a.platform = Some(it.next().ok_or("--platform needs a value")?),
            "--out" | "-o" => a.out = Some(it.next().ok_or("-o needs a value")?),
            "--dialect-path" => a.dialect_paths.push(it.next().ok_or("--dialect-path needs a value")?.into()),
            "--defs-path" => a.defs_paths.push(it.next().ok_or("--defs-path needs a value")?.into()),
            "--inherited" => a.inherited = true,
            "--brief" => a.brief = true,
            "--check" => a.check = true,
            // taken by main already (env::take_flag_of_command): NUCLEAR_ENV
            "--env" => {
                it.next();
            }
            "-h" | "--help" => a.positional.insert(0, "help".into()),
            s if s.starts_with('-') => return Err(format!("unknown option '{s}'")),
            _ => a.positional.push(arg),
        }
    }
    Ok(a)
}

fn loader(args: &Args) -> Loader {
    let mut paths = args.dialect_paths.clone();
    if let Ok(env) = std::env::var("NUCLEAR_DIALECT_PATH") {
        paths.extend(env.split(':').filter(|s| !s.is_empty()).map(PathBuf::from));
    }
    paths.push(PathBuf::from("dialects"));
    let mut l = Loader::of(paths, &nuclear_dialect::homes());
    // kind packages (ADR-synapsis-0004): the project's and the installed ones
    l.packages.push(PathBuf::from("kinds"));
    l.packages.extend(nuclear_dialect::install_dir().map(|d| d.join("kinds")));
    l.defs_paths = args.defs_paths.clone();
    if let Ok(env) = std::env::var("NUCLEAR_DEFS_PATH") {
        l.defs_paths.extend(env.split(':').filter(|s| !s.is_empty()).map(PathBuf::from));
    }
    l
}

/// The monitor's report of a project built with `--monitor` (spec 015).
pub(crate) const MONITOR_REPORT: &str = ".nuclear/monitor/report.json";

/// `manifest` built with the monitor when `--monitor` was given (here or to the `nuclear` that runs this one) or the
/// project keeps the flag of `nuclear monitor --on` (`.nuclear/monitor/on`): the app it builds writes its report to
/// the project's `MONITOR_REPORT`, through `NUCLEAR_MONITOR_FILE`, which the commands this one starts inherit.
pub(crate) fn monitored(root: &std::path::Path, mut manifest: nuclear_transpile::project::Manifest) -> nuclear_transpile::project::Manifest {
    if std::env::var_os("NUCLEAR_MONITOR").is_some() || root.join(".nuclear/monitor/on").is_file() {
        manifest.monitor = true;
        report_to(root);
        if let Ok(url) = std::env::var("NUCLEAR_MONITOR_URL") {
            manifest.monitor_url = collector_url(&url, root).unwrap_or_default();
        }
    }
    manifest
}

/// The address an app without the project's files (a browser's, a phone's) posts its report to: the collector
/// `NUCLEAR_MONITOR_URL` names (`http://127.0.0.1:<port>/<token>`, the editor's or `nuclear run`'s) and the
/// project's key, by which the collector finds the project. None for an address that is not of this machine or
/// holds a character a string of the generated code would need to escape.
pub(crate) fn collector_url(base: &str, root: &std::path::Path) -> Option<String> {
    let rest = base.strip_prefix("http://127.0.0.1:")?;
    let safe = rest.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | ':' | '-' | '_'));
    safe.then(|| format!("{}/{}", base.trim_end_matches('/'), project_key(root)))
}

/// The key of a project for the monitor's collector: FNV-1a (64 bits) of its canonical folder, in hex; the editor
/// computes the same (`extensions/tools/nuclear-monitor/src/collector.ts`).
pub(crate) fn project_key(root: &std::path::Path) -> String {
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let hash = root.to_string_lossy().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{hash:016x}")
}

/// `NUCLEAR_MONITOR_FILE` set to the project's report, unless given: the app `nuclear run` starts writes it there
/// (not in its own working folder), also when the monitor is turned on while it runs.
pub(crate) fn report_to(root: &std::path::Path) {
    if std::env::var_os("NUCLEAR_MONITOR_FILE").is_none() {
        let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        // SAFETY: set before this process starts any thread or command
        unsafe { std::env::set_var("NUCLEAR_MONITOR_FILE", root.join(MONITOR_REPORT)) };
    }
}

fn main() -> ExitCode {
    // the framework's commands (`new`, `make`, `gen`, `run`, `test`...) and `build` / `check` inside a project
    let mut raw: Vec<String> = std::env::args().skip(1).collect();
    // `--monitor` (build, run): every function and method of the project measured (spec 015)
    if let Some(i) = raw.iter().position(|a| a == "--monitor") {
        raw.remove(i);
        // SAFETY: the first thing the process does, before any thread
        unsafe { std::env::set_var("NUCLEAR_MONITOR", "1") };
    }
    // `--env <name>` (run, build, test, check): the environment of the command (spec 021)
    if let Err(e) = env::take_flag_of_command(&mut raw) {
        eprintln!("{e}");
        return ExitCode::from(2);
    }
    // `nuclear --version` (`-V`, `version`): what is installed, in one line
    if matches!(raw.as_slice(), [a] if ["--version", "-V", "version"].contains(&a.as_str())) {
        println!("nuclear {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if raw.first().map(String::as_str) == Some("update") {
        return update::command(&raw[1..]);
    }
    // every use: the user is working; a newer release (looked for once a day) installs itself when they stop
    update::on_use();
    if framework::claims(&raw) {
        return framework::main(raw);
    }
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("{e}\n");
            }
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let mut args = args;
    // `--platform backend` alone: the platform's default dialect (an agent writes for a platform, ADR-synapsis-0002); `kind
    // new` takes both
    if args.dialect.is_none()
        && args.positional.first().map(String::as_str) != Some("kind")
        && let Some(p) = args.platform.clone()
    {
        match loader(&args).default_dialect(&p) {
            Some(d) => args.dialect = Some(d),
            None => {
                eprintln!("platform '{p}' not found (platforms: backend, mobile, web)");
                return ExitCode::from(2);
            }
        }
    }
    let pos: Vec<&str> = args.positional.iter().map(String::as_str).collect();
    match pos.as_slice() {
        ["help", ..] if pos.len() <= 2 => match pos.get(1) {
            None => {
                print!("{}", help(&loader(&args)));
                ExitCode::SUCCESS
            }
            Some(topic) if args.dialect.is_some() => match dialect_word(&loader(&args), args.dialect.as_deref().unwrap(), topic) {
                Ok(text) => {
                    print!("{text}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::from(2)
                }
            },
            Some(&"atlas") if args.json => {
                println!("{}", atlas::atlas_json());
                ExitCode::SUCCESS
            }
            Some(topic) => match help_topic(topic) {
                Some(text) => {
                    print!("{text}");
                    ExitCode::SUCCESS
                }
                // a command of the framework (`nuclear help gen`): the framework's usage, where it is
                None if framework::is_command(topic) => {
                    print!("{}", framework::usage());
                    ExitCode::SUCCESS
                }
                None => {
                    eprintln!("{}", atlas::not_a_topic(topic));
                    ExitCode::from(2)
                }
            },
        },
        ["spec"] if args.brief => match brief(&loader(&args), args.dialect.as_deref(), args.platform.is_some()) {
            Ok(text) => {
                print!("{}", atlas::resolve(&text, &atlas::found()));
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        },
        // `--platform` alone: what an agent writing for the platform reads, never every document joined
        ["spec"] if args.platform.is_some() => match platform_spec(&loader(&args), args.platform.as_deref().unwrap_or(""), args.dialect.as_deref()) {
            Ok(text) => {
                print!("{text}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        },
        ["spec"] => match spec(&loader(&args), args.dialect.as_deref()) {
            Ok(text) => {
                print!("{}", atlas::resolve(&text, &atlas::found()));
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        },
        ["dialect", "list"] => {
            let l = loader(&args);
            for name in l.available() {
                let (d, _) = l.load(&name);
                match d {
                    Some(d) => {
                        println!("{:<12} {:<28} {}", name, d.chain.join(" → "), d.description)
                    }
                    None => println!("{name:<12} (has errors: nuclear dialect check {name})"),
                }
            }
            ExitCode::SUCCESS
        }
        ["dialect", "check", name] => dialect_check(&args, name),
        ["kind", "new", name] => match kind_new(name, args.platform.as_deref(), args.dialect.as_deref()) {
            Ok(path) => {
                println!("✓ kind package {name} created in {}: edit its kind.toml, then plugins({name} = true) in config.nuc", path.display());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        ["agent", "init"] => match agent::init(std::path::Path::new("."), args.dialect.as_deref(), loader(&args).default_dialect("mobile")) {
            Ok(done) => {
                for d in done {
                    println!("✓ {d}");
                }
                println!("the skill for the agents is installed by the installer (~/.claude/skills, ~/.agents/skills)");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        },
        ["agent", "hook"] => agent::hook(&loader(&args)),
        ["contracts", "update", rest @ ..] => contracts_update(&args, rest),
        ["contracts", "list"] => contracts_list(&args),
        ["defs", "list"] => defs_list(&args),
        ["defs", "show", name] => defs_show(&args, name),
        ["defs", "search", text] => defs_search(&args, text),
        ["fmt", paths @ ..] if !paths.is_empty() => fmt_command(&args, paths),
        [cmd @ ("build" | "check" | "fix" | "tokens" | "ast"), path] => file_command(&args, cmd, path),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// Prints a dialect report; returns true when it has errors.
fn print_report(report: &Report, json: bool) -> bool {
    if json {
        let mut items = Vec::new();
        for (i, f) in report.files.iter().enumerate() {
            let diags: Vec<Diagnostic> =
                report.diags.iter().filter(|(fi, _)| *fi == i).map(|(_, d)| d.clone()).collect();
            items.extend(json_items(&diags, f));
        }
        println!("{}", serde_json::to_string_pretty(&items).unwrap());
    } else {
        for (i, f) in report.files.iter().enumerate() {
            let diags: Vec<Diagnostic> =
                report.diags.iter().filter(|(fi, _)| *fi == i).map(|(_, d)| d.clone()).collect();
            if !diags.is_empty() {
                eprint!("{}", render_text(&diags, f));
            }
        }
    }
    report.has_errors()
}

fn dialect_check(args: &Args, name: &str) -> ExitCode {
    let (d, mut report) = loader(args).load(name);
    if let Some(d) = &d {
        let missing = d.missing_syntax();
        if !missing.is_empty() {
            let idx = d.files.iter().position(|f| f.name.contains(&d.name)).unwrap_or(0);
            if report.files.is_empty() {
                report.files.push(SourceFile::new(&d.name, ""));
            }
            let msg = format!("dialect '{}' does not define these [syntax] templates: {}", d.name, missing.join(", "));
            report.diags.push((
                idx.min(report.files.len() - 1),
                Diagnostic::error(nuclear_diag::codes::MISSING_TEMPLATE, Default::default(), msg),
            ));
        }
        if let Some(w) = nuclear_dialect::missing_plugins_warning(d) {
            if report.files.is_empty() {
                report.files.push(SourceFile::new(&d.name, ""));
            }
            report.diags.push((0, w));
        }
    }
    let errors = print_report(&report, args.json);
    if !args.json {
        match &d {
            Some(d) if !errors => eprintln!(
                "dialect '{}' ({}) is valid: {} kinds, {} import shortcuts, {} auto-imports, {} function shortcuts",
                d.name,
                d.chain.join(" → "),
                d.kinds.len(),
                d.imports.len(),
                d.auto_imports.len(),
                d.functions.len()
            ),
            _ => {}
        }
    }
    if errors { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

fn load_dialect(args: &Args, name: &str) -> Option<Dialect> {
    let (d, report) = loader(args).load(name);
    // with --json the command prints one document: the dialect's report only when it stops the command
    let stops = report.diags.iter().any(|(_, d)| d.is_error());
    if (!args.json || stops) && print_report(&report, args.json) {
        return None;
    }
    d
}

/// `nuclear fmt`: formats every `.nuc` of the paths (folders recursively, without build output and hidden folders).
fn fmt_command(args: &Args, paths: &[&str]) -> ExitCode {
    fn collect(p: &std::path::Path, files: &mut Vec<PathBuf>) {
        if p.is_file() {
            files.push(p.to_path_buf());
            return;
        }
        let Ok(entries) = std::fs::read_dir(p) else { return };
        let mut entries: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
        entries.sort();
        for e in entries {
            let name = e.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if e.is_dir() {
                if !name.starts_with('.') && !matches!(name, "build" | "node_modules" | "target") {
                    collect(&e, files);
                }
            } else if name.ends_with(".nuc") {
                files.push(e);
            }
        }
    }
    let mut files = Vec::new();
    for p in paths {
        collect(std::path::Path::new(p), &mut files);
    }
    let (mut changed, mut failed) = (0, 0);
    for f in &files {
        let text = match std::fs::read_to_string(f) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("could not read {}: {e}", f.display());
                failed += 1;
                continue;
            }
        };
        match nuclear_syntax::fmt::format(&text) {
            Ok(out) if out == text => {}
            Ok(out) => {
                changed += 1;
                if args.check {
                    println!("{}", f.display());
                } else if let Err(e) = std::fs::write(f, out) {
                    eprintln!("could not write {}: {e}", f.display());
                    failed += 1;
                }
            }
            Err(e) => {
                eprintln!("{}: {e}", f.display());
                failed += 1;
            }
        }
    }
    if !args.check {
        eprintln!("{} files, {changed} formatted", files.len());
    }
    if failed > 0 || (args.check && changed > 0) { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

/// The source with the exact fixes of its errors applied (from the end, skipping overlapping ones), and how many;
/// `None` when there is none.
fn apply_fixes(source: &str, diags: &[Diagnostic]) -> Option<(String, usize)> {
    let mut fixes: Vec<&nuclear_diag::Fix> = diags.iter().filter(|d| d.is_error()).filter_map(|d| d.fix.as_ref()).collect();
    fixes.sort_by_key(|f| std::cmp::Reverse(f.span.start));
    let mut text = source.to_string();
    let mut last = usize::MAX;
    let mut n = 0;
    for f in fixes {
        if f.span.end > last || f.span.end > text.len() || !text.is_char_boundary(f.span.start) || !text.is_char_boundary(f.span.end) {
            continue;
        }
        text.replace_range(f.span.start..f.span.end, &f.replacement);
        last = f.span.start;
        n += 1;
    }
    (n > 0).then_some((text, n))
}

fn file_command(args: &Args, cmd: &str, path: &str) -> ExitCode {
    if matches!(cmd, "build" | "check" | "fix") && std::path::Path::new(path).is_dir() {
        return project_command(args, cmd, path);
    }
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("could not read {path}: {e}");
            return ExitCode::from(2);
        }
    };
    let file = SourceFile::new(path, text);
    match cmd {
        "tokens" => {
            let lexed = nuclear_syntax::lex(&file.text);
            for t in &lexed.tokens {
                let (line, col) = file.line_col(t.span.start);
                println!("{:<8} {}", format!("{line}:{col}"), t.kind);
            }
            report(&lexed.diagnostics, &file, false)
        }
        "ast" => {
            let parsed = nuclear_syntax::parse(&file.text);
            println!("{:#?}", parsed.file.items);
            report(&parsed.diagnostics, &file, false)
        }
        "fix" => {
            let Some(dialect) = args.dialect.as_deref().and_then(|n| load_dialect(args, n)) else {
                eprintln!("fix of one file needs --dialect <name> or --platform <p>");
                return ExitCode::from(2);
            };
            let mut text = file.text.clone();
            let mut applied = 0;
            for _ in 0..5 {
                let diags = nuclear_transpile::check(&text, Some(&dialect));
                let Some((next, n)) = apply_fixes(&text, &diags) else { break };
                text = next;
                applied += n;
            }
            if applied > 0 && let Err(e) = std::fs::write(path, &text) {
                eprintln!("could not write {path}: {e}");
                return ExitCode::from(2);
            }
            println!("{path}: {applied} fix(es) applied");
            let left = nuclear_transpile::check(&text, Some(&dialect));
            report(&left, &SourceFile::new(path, text), args.json)
        }
        "check" => {
            let dialect = match &args.dialect {
                Some(name) => match load_dialect(args, name) {
                    Some(d) => Some(d),
                    None => return ExitCode::FAILURE,
                },
                None => None,
            };
            let diags = nuclear_transpile::check(&file.text, dialect.as_ref());
            if !args.json && diags.is_empty() {
                println!("{path}: no errors");
                return ExitCode::SUCCESS;
            }
            report(&diags, &file, args.json)
        }
        _ => {
            let Some(name) = &args.dialect else {
                eprintln!("build needs --dialect <name> (see: nuclear dialect list)");
                return ExitCode::from(2);
            };
            let Some(dialect) = load_dialect(args, name) else {
                return ExitCode::FAILURE;
            };
            let out = nuclear_transpile::transpile(&file.text, &dialect);
            let code = report(&out.diagnostics, &file, args.json);
            if out.diagnostics.iter().any(Diagnostic::is_error) {
                return code;
            }
            match &args.out {
                Some(o) => {
                    if let Err(e) = std::fs::write(o, &out.code) {
                        eprintln!("could not write {o}: {e}");
                        return ExitCode::from(2);
                    }
                }
                None => print!("{}", out.code),
            }
            ExitCode::SUCCESS
        }
    }
}

/// The project of the current folder and its dialect (for `nuclear contracts`).
fn current_project(args: &Args) -> Option<(PathBuf, nuclear_transpile::project::Manifest, nuclear_dialect::Dialect)> {
    use nuclear_transpile::project;
    let root = PathBuf::from(".");
    let manifest = match project::Manifest::read(&root) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error[N0303]: {e}");
            return None;
        }
    };
    let dialect = load_dialect(args, &manifest.dialect.clone())?;
    Some((root, manifest, dialect))
}

/// `nuclear contracts update [name...]`: fetches the declared contracts and regenerates `contracts/<name>/`.
fn contracts_update(args: &Args, only: &[&str]) -> ExitCode {
    use nuclear_transpile::contract;
    let Some((root, _, dialect)) = current_project(args) else { return ExitCode::FAILURE };
    let declared = contract::declared(&root, &dialect);
    if declared.is_empty() {
        eprintln!("the manifest declares no contracts: add contracts(<name> = \"../backend\" | \"https://api...\")");
        return ExitCode::FAILURE;
    }
    let mut code = ExitCode::SUCCESS;
    for (name, source) in declared {
        if !only.is_empty() && !only.contains(&name.as_str()) {
            continue;
        }
        let text = match contract::fetch(&source, &root) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("error[N0307]: contract '{name}': {e}");
                code = ExitCode::FAILURE;
                continue;
            }
        };
        let value: serde_json::Value = match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("error[N0307]: contract '{name}': invalid JSON: {e}");
                code = ExitCode::FAILURE;
                continue;
            }
        };
        match contract::install(&root, &name, &value, &dialect) {
            Ok(()) => {
                println!("✓ contract {name} {} from {source} → {}/{name}/", value["version"].as_str().unwrap_or(""), contract::CONTRACTS_DIR);
                // what it declares, so nobody reads the files to call it
                framework::print_contract_outline(&root, &name);
            }
            Err(e) => {
                eprintln!("error[N0307]: contract '{name}': {e}");
                code = ExitCode::FAILURE;
            }
        }
    }
    code
}

/// `nuclear contracts list`: each declared contract, its source and the version of the local copy.
fn contracts_list(args: &Args) -> ExitCode {
    use nuclear_transpile::contract;
    let Some((root, _, dialect)) = current_project(args) else { return ExitCode::FAILURE };
    let declared = contract::declared(&root, &dialect);
    if declared.is_empty() {
        println!("no contracts declared (contracts(<name> = ...) in the manifest)");
        return ExitCode::SUCCESS;
    }
    for (name, source) in declared {
        let local = root.join(contract::CONTRACTS_DIR).join(&name).join("contract.json");
        let version = std::fs::read_to_string(&local)
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v["version"].as_str().map(String::from));
        match version {
            Some(v) => println!("{name:<20} {v:<10} {source}"),
            None => println!("{name:<20} {:<10} {source}  (not fetched: nuclear contracts update)", "-"),
        }
    }
    ExitCode::SUCCESS
}

/// `nuclear build <folder>` / `nuclear check <folder>`: a project with a nuclear.toml.
fn project_command(args: &Args, cmd: &str, path: &str) -> ExitCode {
    use nuclear_transpile::project;
    let root = PathBuf::from(path);
    let manifest = match project::Manifest::read(&root) {
        Ok(m) => m,
        Err(_) if root.join(framework::WORKSPACE_MARKER).is_file() => {
            eprintln!("{path} is a workspace's folder, not a project: `nuclear check` there checks each app, or name one");
            return ExitCode::FAILURE;
        }
        Err(e) => {
            eprintln!("error[N0303]: {e}");
            return ExitCode::FAILURE;
        }
    };
    let name = args.dialect.clone().unwrap_or_else(|| manifest.dialect.clone());
    let Some(dialect) = load_dialect(args, &name) else { return ExitCode::FAILURE };
    // the project's own type definitions (`<project>/defs`, `build/defs.lock`) on top of the dialect's
    let (own, missing) = project::with_project_defs(&root, &dialect);
    for d in &missing {
        eprintln!("warning[{}]: {}", d.code.id, d.message);
    }
    let dialect = own.unwrap_or(dialect);
    if cmd == "fix" {
        // every exact fix the compiler gives (the ones the editor offers), applied until none is left
        let mut applied = 0;
        for _ in 0..5 {
            let out = project::build(&root, &manifest, &dialect);
            let mut n = 0;
            for f in &out.files {
                if let Some((text, k)) = apply_fixes(&f.source, &f.diagnostics)
                    && std::fs::write(root.join(&f.source_path), text).is_ok()
                {
                    n += k;
                }
            }
            if n == 0 {
                break;
            }
            applied += n;
        }
        eprintln!("{path}: {applied} fix(es) applied");
        return project_command(args, "check", path);
    }
    let mut manifest = monitored(&root, manifest);
    // spec 021: the environment's values (a client carries the ones its code reads), and what is wrong with them
    let environment = match env::prepare(&root, &mut manifest) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut out = project::build(&root, &manifest, &dialect);
    if let Some(e) = &environment {
        env::report(e, &mut out, cmd == "build");
    }
    if let Err(e) = project::write_metadata(&root, &manifest, &dialect) {
        eprintln!("warning: cannot write {}: {e}", project::METADATA_FILE);
    }
    let mut items = Vec::new();
    for f in &out.files {
        let file = SourceFile::new(f.source_path.display().to_string(), f.source.clone());
        if args.json {
            items.extend(json_items(&f.diagnostics, &file));
        } else if !f.diagnostics.is_empty() {
            eprint!("{}", render_text(&f.diagnostics, &file));
        }
    }
    if args.json {
        println!("{}", serde_json::to_string_pretty(&items).unwrap());
    }
    if out.has_errors() {
        return ExitCode::FAILURE;
    }
    if cmd == "check" {
        if !args.json {
            println!("{path}: {} files, no errors", out.files.len());
        }
        return ExitCode::SUCCESS;
    }
    let out_dir = args.out.as_ref().map(PathBuf::from).unwrap_or_else(|| root.join(project::output_dir(&manifest, &dialect)));
    let files = out.files.iter().filter(|f| !f.out_path.is_empty()).map(|f| (f.out_path.as_str(), f.code.as_str()));
    let generated = out.generated.iter().map(|(p, c)| (p.as_str(), c.as_str()));
    for (rel, code) in files.chain(generated) {
        let target = out_dir.join(rel);
        if let Some(parent) = target.parent()
            && let Err(e) = std::fs::create_dir_all(parent)
        {
            eprintln!("could not create {}: {e}", parent.display());
            return ExitCode::from(2);
        }
        if let Err(e) = std::fs::write(&target, code) {
            eprintln!("could not write {}: {e}", target.display());
            return ExitCode::from(2);
        }
    }
    for (rel, source) in &out.copies {
        let target = out_dir.join(rel);
        let copied =
            target.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::copy(source, &target));
        if let Err(e) = copied {
            eprintln!("could not copy {}: {e}", source.display());
            return ExitCode::from(2);
        }
    }
    // the line map of the editors' debuggers (a breakpoint in a .nuc, the .nuc line of a paused frame); the previous
    // one lists the files the last build wrote from a .nuc: those this build no longer writes (their .nuc was removed
    // or renamed) are removed too
    let map = out_dir.join(project::LINE_MAP_FILE);
    let text = project::line_map(&out);
    if let Some(old) = std::fs::read_to_string(&map).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) {
        let now: std::collections::HashSet<&str> = out.files.iter().map(|f| f.out_path.as_str()).collect();
        for stale in old["files"].as_object().into_iter().flat_map(|m| m.keys()).filter(|k| !now.contains(k.as_str())) {
            let _ = std::fs::remove_file(out_dir.join(stale));
        }
    }
    if std::fs::read_to_string(&map).ok().as_deref() != Some(text.as_str()) {
        let written = map.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&map, &text));
        if let Err(e) = written {
            eprintln!("could not write {}: {e}", map.display());
            return ExitCode::from(2);
        }
    }
    // a backend reads its environment at run time: the build's .env, never overriding the process (spec 021)
    if let Some(e) = environment.as_ref().filter(|e| !e.client)
        && let Err(e) = env::write_backend(&out_dir, &e.values, &e.environment)
    {
        eprintln!("{e}");
        return ExitCode::from(2);
    }
    // the project's own build (not a check's or another dialect's): the registry of projects knows where it runs
    if args.out.is_none() && args.dialect.is_none() {
        framework::projects::record(&root, &manifest, &dialect);
    }
    if !args.json {
        eprintln!("{}: {} files → {}", manifest.name, out.files.len() + out.generated.len(), out_dir.display());
    }
    ExitCode::SUCCESS
}

fn report(diags: &[Diagnostic], file: &SourceFile, json: bool) -> ExitCode {
    if json {
        println!("{}", serde_json::to_string_pretty(&json_items(diags, file)).unwrap());
    } else if !diags.is_empty() {
        eprint!("{}", render_text(diags, file));
    }
    if diags.iter().any(Diagnostic::is_error) { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

/// Everything an agent needs to write NuclearLang code or a new dialect. With a dialect, its spec and the
/// specs of the dialects it extends follow the base (base → dart → flutter), so the agent also gets the
/// Nuclear → target equivalences.
fn spec(l: &Loader, dialect: Option<&str>) -> Result<String, String> {
    let mut out = String::new();
    out.push_str(include_str!("../../../nuclearlang/docs/07-reference/nuclear-base.md"));
    if let Some(name) = dialect {
        let (d, _) = l.load(name);
        let d = d.ok_or_else(|| format!("dialect '{name}' not found or invalid (nuclear dialect check {name})"))?;
        for n in d.chain.iter().rev() {
            match dialect_spec(&d, n) {
                Some(text) => {
                    out.push_str("\n\n---\n\n");
                    out.push_str(&text);
                }
                None => out.push_str(&format!(
                    "\n\n---\n\n# Dialect `{n}`\n\n(no spec file: {REFERENCE}/{n}.md of its language, or spec.md in its folder)\n"
                )),
            }
        }
    }
    out.push_str("\n\n---\n\n");
    out.push_str(include_str!("../../../nuclearlang/docs/07-reference/dialects.md"));
    out.push_str("\n\n---\n\n## Contract (generated from the transpiler)\n\n");
    out.push_str(&nuclear_dialect::contract::markdown());
    out.push_str("\n## Available dialects\n\n");
    for name in l.available() {
        if let (Some(d), _) = l.load(&name) {
            out.push_str(&format!("- `{name}` ({}): {}\n", d.chain.join(" → "), d.description));
        }
    }
    Ok(out)
}

/// `nuclear spec --platform <p>`: the platform's sheet (base + platform) and the topics of the platform and its
/// dialects, each read with `nuclear help <topic>`.
fn platform_spec(l: &Loader, platform: &str, dialect: Option<&str>) -> Result<String, String> {
    let mut out = atlas::resolve(&brief(l, dialect, true)?, &atlas::found());
    let dialects: Vec<String> = l
        .available()
        .into_iter()
        .filter(|n| l.load(n).0.is_some_and(|d| d.platform.as_deref() == Some(platform)))
        .collect();
    out.push_str(&format!(
        "\n---\n\n## The topics of the {platform} platform (nuclear help <topic>; everything: nuclear help atlas)\n\n"
    ));
    out.push_str(&atlas::platform_lines(platform, &dialects));
    Ok(out)
}

/// The short sheets for agents (`docs/07-reference/brief/` of each dialect): what changes compared with the target.
const BRIEFS: &[(&str, &str)] = &[
    ("typescript", include_str!("../../../nuclearlang/dialects/typescript/docs/07-reference/brief/typescript.md")),
    ("dart", include_str!("../../../nuclearlang/dialects/dart/docs/07-reference/brief/dart.md")),
    ("python", include_str!("../../../nuclearlang/dialects/python/docs/07-reference/brief/python.md")),
];

/// `nuclear spec --brief`: the base brief, the brief of the dialect's platform (`brief/<platform>.md` of its reference) and the
/// brief of each dialect of the chain (a dialect outside NuclearLang may bring its own `brief.md` in its folder).
/// `platform_only` (`--platform`): the base and the platform's sheet, nothing of the language underneath — what an agent
/// that writes only Nuclear reads.
fn brief(l: &Loader, dialect: Option<&str>, platform_only: bool) -> Result<String, String> {
    let mut out = String::from(include_str!("../../../nuclearlang/docs/07-reference/brief/nuclear-base.md"));
    let Some(name) = dialect else {
        out.push_str("
Dialects: ");
        out.push_str(&l.available().join(", "));
        out.push_str(" (`nuclear spec --brief --dialect <name>` adds the dialect's sheet).
");
        return Ok(out);
    };
    let (d, _) = l.load(name);
    let d = d.ok_or_else(|| format!("dialect '{name}' not found or invalid (nuclear dialect check {name})"))?;
    if let Some(text) = d.platform.as_ref().and_then(|p| read_doc(&format!("{REFERENCE}/brief/{p}.md"))) {
        out.push_str("\n---\n\n");
        out.push_str(&text);
    }
    if platform_only {
        return Ok(out);
    }
    for n in d.chain.iter().rev() {
        let own = d.files.iter().find_map(|f| {
            let dir = PathBuf::from(&f.name).parent()?.to_path_buf();
            (dir.file_name()? == n.as_str()).then(|| std::fs::read_to_string(dir.join("brief.md")).ok())?
        });
        let shared = || BRIEFS.iter().find(|(b, _)| b == n).map(|(_, t)| t.to_string());
        // a framework dialect's sheet is with its language's docs
        if let Some(text) = own.or_else(shared).or_else(|| read_doc(&format!("{REFERENCE}/brief/{n}.md"))) {
            out.push_str("
---

");
            out.push_str(&text);
        }
    }
    Ok(out)
}

/// The spec of one dialect of the chain: `spec.md` in its folder, or `<name>.md` of its language's reference.
fn dialect_spec(d: &Dialect, name: &str) -> Option<String> {
    let folder = d.files.iter().find_map(|f| {
        let dir = PathBuf::from(&f.name).parent()?.to_path_buf();
        (dir.file_name()? == name).then_some(dir)
    });
    folder
        .map(|f| f.join("spec.md"))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .or_else(|| read_doc(&format!("{REFERENCE}/{name}.md")))
}

/// The dialect of `--dialect`, required by the `defs` commands that read declarations, with the packages of the
/// project the command runs in (its `defs/` and `build/defs.lock`: the closest folder up that has any).
fn defs_dialect(args: &Args) -> Option<Dialect> {
    match args.dialect.as_deref() {
        Some(name) => {
            let d = load_dialect(args, name)?;
            let here = std::env::current_dir().unwrap_or_default();
            let own = here.ancestors().find_map(|dir| nuclear_transpile::project::with_project_defs(dir, &d).0);
            Some(own.unwrap_or(d))
        }
        None => {
            eprintln!("this command needs --dialect <name>: the dialect decides which packages are used");
            None
        }
    }
}

fn defs_list(args: &Args) -> ExitCode {
    let packages = match args.dialect.as_deref() {
        Some(_) => match defs_dialect(args) {
            Some(d) => d.typedefs.packages.clone(),
            None => return ExitCode::FAILURE,
        },
        None => loader(args).repository().list(),
    };
    if args.json {
        let items: Vec<_> = packages
            .iter()
            .map(|p| {
                serde_json::json!({
                    "language": p.language, "name": p.name, "version": p.version,
                    "description": p.description, "depends": p.depends, "path": p.dir.display().to_string(),
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&items).unwrap());
    } else {
        for p in &packages {
            println!("{:<6} {:<24} {}", p.language, p.id(), p.description);
        }
    }
    ExitCode::SUCCESS
}

fn defs_show(args: &Args, name: &str) -> ExitCode {
    use nuclear_dialect::defs;
    let Some(d) = defs_dialect(args) else { return ExitCode::FAILURE };
    let td = &d.typedefs;
    let (class, member) = match name.split_once('.') {
        Some((c, m)) => (c, Some(m)),
        None => (name, None),
    };
    let Some((package, decl)) = td.get(class) else {
        let similar: Vec<&str> = td
            .declarations()
            .map(|(_, x)| x.name.as_str())
            .filter(|n| nuclear_dialect::model::similar(n, class) || n.eq_ignore_ascii_case(class))
            .take(5)
            .collect();
        let hint = if similar.is_empty() { String::new() } else { format!("; did you mean {}?", similar.join(", ")) };
        eprintln!("'{class}' is not in the type definitions of '{}'{hint}", d.name);
        return ExitCode::FAILURE;
    };
    match member {
        None if args.json => println!("{}", serde_json::to_string_pretty(decl).unwrap()),
        None => {
            print!("{}", defs::render(package, decl));
            if args.inherited {
                for (owner, m) in td.members(class).into_iter().filter(|(o, _)| o.name != decl.name) {
                    println!("  {}  // from {}", defs::render_member(m, "  "), owner.name);
                }
                for ext in td.extensions_on(class) {
                    for m in &ext.members {
                        println!("  {}  // extension {}", defs::render_member(m, "  "), ext.name);
                    }
                }
            }
        }
        Some(m) => {
            if let Some(c) = decl.constructors.iter().find(|c| c.name == m) {
                if args.json {
                    println!("{}", serde_json::to_string_pretty(c).unwrap());
                } else {
                    if let Some(doc) = &c.doc {
                        println!("// {doc}");
                    }
                    println!("{}", defs::render_constructor(class, c, ""));
                }
                return ExitCode::SUCCESS;
            }
            let Some((owner, found)) = td.members(class).into_iter().find(|(_, x)| x.name == m) else {
                eprintln!("'{class}' has no member or constructor '{m}'");
                return ExitCode::FAILURE;
            };
            if args.json {
                println!("{}", serde_json::to_string_pretty(found).unwrap());
            } else {
                println!("// {}.{m}", owner.name);
                if let Some(doc) = &found.doc {
                    println!("// {doc}");
                }
                println!("{}", defs::render_member(found, ""));
            }
        }
    }
    ExitCode::SUCCESS
}

fn defs_search(args: &Args, text: &str) -> ExitCode {
    let Some(d) = defs_dialect(args) else { return ExitCode::FAILURE };
    let needle = text.to_lowercase();
    for (p, decl) in d.typedefs.declarations().filter(|(_, x)| x.name.to_lowercase().contains(&needle)) {
        let lib = decl.library.as_deref().unwrap_or("");
        println!("{:<40} {:<10} {:<44} {}", decl.name, decl.kind, lib, p.id());
    }
    // the members too (`find.byIcon` is CommonFinders.byIcon): a name found nowhere is then really not there
    for (p, decl) in d.typedefs.declarations().filter(|(_, x)| x.library.is_some()) {
        for m in decl.members.iter().filter(|m| m.name.to_lowercase().contains(&needle)) {
            println!("{:<40} {:<10} {:<44} {}", format!("{}.{}", decl.name, m.name), m.kind, decl.library.as_deref().unwrap_or(""), p.id());
        }
    }
    ExitCode::SUCCESS
}

/// `nuclear kind new <name> -p <platform> -d <dialect>`: the skeleton of a kind package (ADR-synapsis-0004) in
/// `kinds/<name>/`: `kind.toml` (`[package]`), `docs.toml`, and `<dialect>/kind.toml` with one kind and its template.
fn kind_new(name: &str, platform: Option<&str>, dialect: Option<&str>) -> Result<PathBuf, String> {
    let platform = platform.ok_or("--platform <web|mobile|backend> is required (the package belongs to one platform)")?;
    let dialect = dialect.ok_or("--dialect <name> is required (the first dialect the package implements)")?;
    if !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') || name.is_empty() {
        return Err(format!("'{name}' must be snake_case (letters, digits, _)"));
    }
    let root = PathBuf::from("kinds").join(name);
    if root.exists() {
        return Err(format!("{} already exists", root.display()));
    }
    let kind = name.trim_end_matches('s');
    let templates = root.join(dialect).join("templates");
    std::fs::create_dir_all(&templates).map_err(|e| e.to_string())?;
    let write = |rel: &str, text: String| std::fs::write(root.join(rel), text).map_err(|e| e.to_string());
    write(
        "kind.toml",
        format!(
            "# A package of extension kinds (ADR-synapsis-0004, `nuclear help dialects` §7): the platform it belongs to and one folder per\n# dialect it implements. Enable it in a project with plugins({name} = true).\n[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nplatform = \"{platform}\"\ndescription = \"What the kinds of this package are for.\"\n"
        ),
    )?;
    write(
        "docs.toml",
        format!("# Editor documentation of each word (`nuclear help dialects` §5.7).\n[kinds]\n{kind} = \"\"\"\n{kind} Name(deps) + methods → what it generates in the target.\n\"\"\"\n"),
    )?;
    write(
        &format!("{dialect}/kind.toml"),
        format!(
            "# How the {dialect} dialect writes the kinds of this package: the same sections as a dialect (kinds, decorators,\n# functions, auto_imports, library...), never [dialect], [project] or [syntax] (nuclear spec --dialect {dialect}).\n[plugin]\n# the runtime packages the kinds need in the target: packages = {{ some_package = \"^1.0\" }}\npackages = {{}}\n\n[kinds.{kind}]\ndescription = \"{kind} Name(deps) + methods → ...\"\ntemplate = {{ file = \"templates/{kind}.tpl\" }}\n"
        ),
    )?;
    // the first template: a class in the target's shape, from the dialect's own `[syntax] class` (indentation in
    // Python, braces elsewhere), with the kind's variables left for the template
    let l = Loader::of(Vec::new(), &nuclear_dialect::homes());
    let (d, _) = l.load(dialect);
    let d = d.ok_or_else(|| format!("unknown dialect '{dialect}' (nuclear dialect list)"))?;
    let vars = nuclear_dialect::template::Ctx::new().set("name", "{{name}}").set("members", "{{members}}").into_value();
    let template = d.syntax("class").map(|t| t.render(&vars)).ok_or_else(|| format!("dialect '{dialect}' has no [syntax] class"))?;
    write(&format!("{dialect}/templates/{kind}.tpl"), format!("{}\n", template.trim_end()))?;
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A class of the target asked to `help` answers its type definitions, not "not a documented word".
    #[test]
    fn help_on_a_target_class_answers_its_definitions() {
        let l = loader(&Args::default());
        if l.load("flutter").0.is_none() {
            return;
        }
        let said = dialect_word(&l, "flutter", "Duration").unwrap();
        assert!(said.starts_with("'Duration' is a class of the target") && said.contains("\nDuration"), "{said}");
        assert!(dialect_word(&l, "flutter", "NoSuchThing").is_err());
    }

    /// Every guide chapter and every reference file of the language is embedded in TOPICS (a new one must be added
    /// there); every reference of a dialect or a platform is a topic, embedded or found.
    #[test]
    fn every_document_is_a_help_topic() {
        let language = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../nuclearlang"));
        for dir in [GUIDES, REFERENCE] {
            for entry in std::fs::read_dir(language.join(dir)).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                assert!(atlas::TOPICS.iter().any(|t| t.text == text), "{} is not in TOPICS", path.display());
            }
        }
        let topics = atlas::found();
        for src in nuclear_dialect::Home::tree().roots() {
            for entry in std::fs::read_dir(src.join(REFERENCE)).into_iter().flatten().flatten() {
                let name = entry.path().file_stem().unwrap().to_string_lossy().to_string();
                if entry.path().is_file() {
                    let found = atlas::TOPICS.iter().any(|t| t.name == name) || topics.iter().any(|t| t.name == name);
                    assert!(found, "{name} is not a topic");
                }
            }
        }
    }

    /// Every brief is embedded (the languages) or found with its project's docs (the platforms, the framework
    /// dialects), and the flutter sheet stays short (≤ 4k tokens ≈ 16 KB).
    #[test]
    fn briefs_are_found_and_short() {
        for src in nuclear_dialect::Home::tree().roots() {
            for entry in std::fs::read_dir(src.join(REFERENCE).join("brief")).into_iter().flatten() {
                let path = entry.unwrap().path();
                let name = path.file_stem().unwrap().to_str().unwrap().to_string();
                let found = BRIEFS.iter().any(|(b, _)| *b == name) || read_doc(&format!("{REFERENCE}/brief/{name}.md")).is_some();
                assert!(found, "the brief of {name} is not found");
            }
        }
        let l = Loader::of(Vec::new(), &[nuclear_dialect::Home::tree()]);
        let flutter = brief(&l, Some("flutter"), false).unwrap();
        assert!(flutter.len() <= 16_000, "the flutter brief has {} bytes", flutter.len());
        // an agent that writes only Nuclear gets the platform's sheet and nothing of the language underneath
        let backend = brief(&l, Some("fastapi"), true).unwrap();
        assert!(backend.contains("Platform `backend` brief") && !backend.contains("Dialect `python`") && !backend.contains("Dialect `fastapi`"), "{backend}");
    }

    /// What an agent reads (every topic, every brief, the platform sheets) names no file of a source tree it does
    /// not have: no relative link is left outside code (spec 016).
    #[test]
    fn no_topic_links_into_the_source_tree() {
        let found = atlas::found();
        let l = Loader::of(Vec::new(), &[nuclear_dialect::Home::tree()]);
        let mut texts: Vec<(String, String)> = atlas::all().into_iter().map(|(n, _, _)| (n.clone(), atlas::text(&n).unwrap())).collect();
        for d in ["flutter", "fastapi", "nestjs", "react", "typescript", "dart", "python"] {
            texts.push((format!("brief {d}"), atlas::resolve(&brief(&l, Some(d), false).unwrap(), &found)));
        }
        for p in ["mobile", "backend", "web"] {
            texts.push((format!("spec --platform {p}"), platform_spec(&l, p, l.default_dialect(p).as_deref()).unwrap()));
        }
        for (name, text) in texts {
            let mut fenced = false;
            for line in text.lines() {
                if line.trim_start().starts_with("```") {
                    fenced = !fenced;
                }
                let prose: String = line.split('`').step_by(2).collect();
                let relative = prose.match_indices("](").any(|(i, _)| {
                    let target = &prose[i + 2..];
                    !(target.starts_with("http") || target.starts_with('#') || target.starts_with("mailto:"))
                });
                assert!(fenced || !relative, "topic {name} links into the tree: {line}");
            }
        }
    }

    #[test]
    fn links_name_topics_and_keep_web_links() {
        let found = atlas::found();
        let text = "See [the base](../../docs/07-reference/nuclear-base.md#2), [an ADR](../03-adr/0001-x.md), \
                    [the site](https://nuclearlang.github.io) and `[a](b)`.\n```\n[x](y.md)\n```\n";
        let out = atlas::resolve(text, &found);
        assert!(out.contains("the base (`nuclear help base`)"), "{out}");
        assert!(out.contains("an ADR,"), "{out}");
        assert!(out.contains("[the site](https://nuclearlang.github.io)") && out.contains("`[a](b)`") && out.contains("[x](y.md)"), "{out}");
    }

    #[test]
    fn the_atlas_groups_every_topic() {
        let atlas = atlas::atlas();
        for (group, _) in atlas::GROUPS {
            assert!(atlas.contains(&format!("\n{group}: ")), "{group}");
        }
        for t in ["start", "base", "library", "mobile", "flutter", "generators"] {
            assert!(atlas.contains(&format!("  {t} ")), "{t} is not in the atlas");
        }
        assert!(atlas::all().iter().all(|(_, g, _)| atlas::GROUPS.iter().any(|(n, _)| n == g)));
        assert!(help_topic("start").unwrap().contains("nuclear help atlas"));
    }

    #[test]
    fn help_finds_topics_and_commands() {
        assert!(help_topic("results").unwrap().contains("Result"));
        assert!(help_topic("defs").unwrap().contains("nuclear defs show"));
        assert!(help_topic("build").unwrap().contains("nuclear build <folder>"));
        assert!(help_topic("nothing").is_none());
    }
}
