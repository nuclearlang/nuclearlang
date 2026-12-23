//! `nuc` opens the interactive console; `nuc <file.nuc> [args]` runs a Nuclear program (`nuc -`, or a program
//! given on the standard input, runs it from there); `nuc run [folder]` serves a project of Synapsis and
//! `nuc test [folder]` runs its tests.

#[cfg(not(target_family = "wasm"))]
mod terminal;

use nuclear_interpreter::{Files, Interp, LIBRARY, Program, load, load_used, parse, synapsis};
use nuclear_syntax::ast::File;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// The `.nuc` files under a folder, but `skip` and what a build wrote.
fn sources(folder: &Path, skip: &[PathBuf]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(dir) = folders.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if skip.contains(&path) {
                continue;
            }
            if path.is_dir() && entry.file_name() != "build" {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "nuc") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// The other files of a project's folder: a file of a project sees what they declare, with no `use`.
fn siblings(file: &Path) -> Vec<PathBuf> {
    let Ok(file) = file.canonicalize() else { return Vec::new() };
    let Some(folder) = file.parent() else { return Vec::new() };
    if !folder.ancestors().any(|a| a.join("nuclear.toml").exists()) {
        return Vec::new();
    }
    sources(folder, std::slice::from_ref(&file))
}

/// What `nuc` was asked to do.
enum Task {
    Program,
    Serve { port: i64, host: String },
    Test,
    Migrate(synapsis::migrate::Asked),
}

/// The files of a project of Synapsis (the folder of its `config.nuc`) and that file, read apart: it configures
/// the project, it is not a part of its program.
fn project(folder: &Path, tests: bool, files: &mut Files) -> Result<(&'static File, PathBuf), String> {
    let folder = folder.canonicalize().map_err(|e| format!("{}: {e}", folder.display()))?;
    let Some(root) = folder.ancestors().find(|a| a.join("config.nuc").exists()) else {
        return Err(format!("{}: not a project of Synapsis (no config.nuc)", folder.display()));
    };
    let config = root.join("config.nuc");
    // a migration is a program of its own, run by `nuc migrate`
    let mut skip = vec![config.clone(), root.join("migrations")];
    if !tests {
        skip.push(root.join("test"));
    }
    let mut seen = Vec::new();
    sources(root, &skip).iter().try_for_each(|s| load(s, &mut seen, files))?;
    let src = std::fs::read_to_string(&config).map_err(|e| format!("{}: {e}", config.display()))?;
    parse(&config.display().to_string(), &src).map(|file| (file, root.to_path_buf()))
}

fn run(
    program: &'static Program,
    task: &Task,
    config: Option<&'static File>,
    root: &Path,
    library: &[&'static File],
) -> Result<bool, String> {
    let it = Interp::new(program);
    *it.app.root.write().unwrap() = root.to_path_buf();
    let shown = |error: nuclear_interpreter::value::Value| error.display();
    match task {
        Task::Program => it.run().map(|_| true).map_err(shown),
        Task::Test => {
            if let Some(config) = config {
                synapsis::test_env(&it, config);
            }
            it.top().map_err(shown)?;
            Ok(synapsis::run_tests(&it))
        }
        Task::Migrate(asked) => {
            it.top().map_err(shown)?;
            match synapsis::migrate::run(&it, root, library, asked) {
                Ok(()) => Ok(true),
                Err(error) => {
                    eprintln!("error: {error}");
                    Ok(false)
                }
            }
        }
        #[cfg(not(target_family = "wasm"))]
        Task::Serve { port, host } => {
            it.top().map_err(shown)?;
            synapsis::start(&it, *port, host).map(|_| true).map_err(shown)
        }
        #[cfg(target_family = "wasm")]
        Task::Serve { .. } => Err("an app is not served in WebAssembly".to_string()),
    }
}

/// The interactive console, on a thread with room for the deepest calls of what is typed.
#[cfg(not(target_family = "wasm"))]
fn console() -> ExitCode {
    let thread = std::thread::Builder::new().stack_size(nuclear_interpreter::interp::STACK).spawn(terminal::run);
    match thread.map(|thread| thread.join()) {
        Ok(Ok(Ok(()))) => ExitCode::SUCCESS,
        Ok(Ok(Err(error))) => {
            eprintln!("nuc: {error}");
            ExitCode::FAILURE
        }
        _ => {
            eprintln!("nuc: the interpreter stopped; this is a bug of the interpreter");
            ExitCode::from(70)
        }
    }
}

#[cfg(target_family = "wasm")]
fn console() -> ExitCode {
    eprintln!("nuc: the console needs a terminal; give a file, or a program on the standard input");
    ExitCode::from(2)
}

fn main() -> ExitCode {
    use std::io::IsTerminal;
    let mut args = std::env::args().skip(1);
    // no file: the console in a terminal, the program of the standard input when one is given there
    let first = match args.next() {
        Some(first) => first,
        None if std::io::stdin().is_terminal() => return console(),
        None => "-".to_string(),
    };
    if first == "--help" || first == "-h" {
        println!(
            "usage: nuc | nuc <file.nuc> [args] | nuc - | nuc run [folder] [--port n] [--host name] | nuc test [folder] | \
             nuc migrate [make \"<message>\" [--rename <old>=<new>]... | up | down | status] [--to <migration>] [--fake] \
             [--transaction all|each|none] [--project <folder>]\n\
             nuc alone opens the interactive console; nuc - runs the program of the standard input"
        );
        return ExitCode::SUCCESS;
    }
    if first == "--version" {
        println!("nuc {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let mut folder = PathBuf::from(".");
    let wrong = |message: &str| {
        eprintln!("{message}");
        ExitCode::from(2)
    };
    let task = match first.as_str() {
        "test" => Task::Test,
        "run" => Task::Serve { port: 8000, host: "127.0.0.1".to_string() },
        "migrate" => {
            use synapsis::migrate::{Asked, Command};
            let mut asked = Asked { command: Command::Up, to: None, fake: false, transaction: "all".to_string() };
            let mut words: Vec<String> = Vec::new();
            let mut renames = Vec::new();
            while let Some(arg) = args.next() {
                match arg.as_str() {
                    "--fake" => asked.fake = true,
                    "--to" | "--transaction" | "--rename" | "--project" => {
                        let Some(value) = args.next() else { return wrong(&format!("{arg} takes a value")) };
                        match arg.as_str() {
                            "--to" => asked.to = Some(value),
                            "--transaction" => asked.transaction = value,
                            "--rename" => renames.push(value),
                            _ => folder = PathBuf::from(value),
                        }
                    }
                    _ => words.push(arg),
                }
            }
            asked.command = match words.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
                [] | ["up"] => Command::Up,
                ["down"] => Command::Down,
                ["status"] => Command::Status,
                ["make", message] => Command::Make { message: message.to_string(), renames },
                _ => return wrong("nuc migrate [make \"<message>\" | up | down | status]"),
            };
            Task::Migrate(asked)
        }
        _ => Task::Program,
    };
    let task = match task {
        Task::Serve { mut port, mut host } => {
            while let Some(arg) = args.next() {
                match arg.as_str() {
                    "--port" => match args.next().and_then(|p| p.parse().ok()) {
                        Some(given) => port = given,
                        None => return wrong("--port takes a number"),
                    },
                    "--host" => host = args.next().unwrap_or_default(),
                    _ => folder = PathBuf::from(arg),
                }
            }
            Task::Serve { port, host }
        }
        Task::Test => {
            if let Some(arg) = args.next() {
                folder = PathBuf::from(arg);
            }
            Task::Test
        }
        task => task,
    };
    let (mut library, mut files) = (Vec::new(), Vec::new());
    let mut config = None;
    let mut root = PathBuf::new();
    let loaded =
        LIBRARY.iter().try_for_each(|(name, src)| parse(name, src).map(|file| library.push(file))).and_then(|_| {
            match task {
                Task::Program if first == "-" => {
                    let mut source = String::new();
                    std::io::Read::read_to_string(&mut std::io::stdin(), &mut source)
                        .map_err(|e| format!("<stdin>: {e}"))?;
                    // a shell may start what it pipes with a byte order mark (Windows PowerShell does): it is the
                    // pipe's, not the program's; a file keeps the language's rule, which refuses it
                    let file = parse("<stdin>", source.strip_prefix('\u{feff}').unwrap_or(&source))?;
                    load_used(file, Path::new("."), &mut Vec::new(), &mut files)?;
                    files.push((file, ""));
                    Ok(())
                }
                Task::Program => {
                    // the file named last: what it declares wins over a sibling's declaration of the same name
                    let mut seen = Vec::new();
                    siblings(Path::new(&first)).iter().try_for_each(|s| load(s, &mut seen, &mut files))?;
                    load(Path::new(&first), &mut seen, &mut files)
                }
                _ => project(&folder, matches!(task, Task::Test), &mut files).map(|(file, at)| {
                    config = Some(file);
                    root = at;
                }),
            }
        });
    if let Err(message) = loaded {
        eprintln!("{message}");
        return ExitCode::from(2);
    }
    // the program lives as long as the process: every thread borrows it
    let program: &'static Program = Box::leak(Box::new(Program::load(&library, &files)));
    let ended = |done: Result<bool, String>| match done {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("Uncaught error: {error}");
            ExitCode::FAILURE
        }
    };
    if cfg!(target_family = "wasm") {
        // no threads: the program runs here
        return ended(run(program, &task, config, &root, &library));
    }
    // the program runs on a thread with room for its deepest calls
    let thread = std::thread::Builder::new()
        .stack_size(nuclear_interpreter::interp::STACK)
        .spawn(move || run(program, &task, config, &root, &library));
    match thread.map(|thread| thread.join()) {
        Ok(Ok(done)) => ended(done),
        _ => {
            eprintln!("nuc: the interpreter stopped; this is a bug of the interpreter");
            ExitCode::from(70)
        }
    }
}
