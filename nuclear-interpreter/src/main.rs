//! `nuc <file.nuc> [args]`: runs a Nuclear program.

use nuclear_interpreter::{Interp, LIBRARY, Program, parse};
use nuclear_syntax::ast::{File, Item, UsePath};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Parses a file and the files of the project it uses, each once.
fn load(path: &Path, seen: &mut Vec<PathBuf>, files: &mut Vec<&'static File>) -> Result<(), String> {
    let path = path.canonicalize().map_err(|e| format!("{}: {e}", path.display()))?;
    if seen.contains(&path) {
        return Ok(());
    }
    seen.push(path.clone());
    let src = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let file = parse(&path.display().to_string(), &src)?;
    for item in &file.items {
        if let Item::Use(u) = item
            && let UsePath::File(rel) = &u.path
        {
            let mut used = path.parent().unwrap_or(Path::new(".")).join(rel);
            if used.extension().is_none() {
                used.set_extension("nuc");
            }
            load(&used, seen, files)?;
        }
    }
    files.push(file);
    Ok(())
}

/// The other files of a project's folder: a file of a project sees what they declare, with no `use`.
fn siblings(file: &Path) -> Vec<PathBuf> {
    let Ok(file) = file.canonicalize() else { return Vec::new() };
    let Some(folder) = file.parent() else { return Vec::new() };
    if !folder.ancestors().any(|a| a.join("nuclear.toml").exists()) {
        return Vec::new();
    }
    let mut found = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(dir) = folders.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() && entry.file_name() != "build" {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "nuc") && path != file {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: nuc <file.nuc> [args]");
        return ExitCode::from(2);
    };
    if path == "--version" {
        println!("nuc {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let (mut library, mut files) = (Vec::new(), Vec::new());
    let loaded =
        LIBRARY.iter().try_for_each(|(name, src)| parse(name, src).map(|file| library.push(file))).and_then(|_| {
            // the file named last: what it declares wins over a sibling's declaration of the same name
            let mut seen = Vec::new();
            siblings(Path::new(&path)).iter().try_for_each(|s| load(s, &mut seen, &mut files))?;
            load(Path::new(&path), &mut seen, &mut files)
        });
    if let Err(message) = loaded {
        eprintln!("{message}");
        return ExitCode::from(2);
    }
    // the program lives as long as the process: every thread borrows it
    let program: &'static Program = Box::leak(Box::new(Program::load(&library, &files)));
    if cfg!(target_family = "wasm") {
        // no threads: the program runs here
        return match Interp::new(program).run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Uncaught error: {}", error.display());
                ExitCode::FAILURE
            }
        };
    }
    // the program runs on a thread with room for its deepest calls
    let run = std::thread::Builder::new()
        .stack_size(nuclear_interpreter::interp::STACK)
        .spawn(move || Interp::new(program).run().map_err(|error| error.display()));
    match run.map(|thread| thread.join()) {
        Ok(Ok(Ok(()))) => ExitCode::SUCCESS,
        Ok(Ok(Err(error))) => {
            eprintln!("Uncaught error: {error}");
            ExitCode::FAILURE
        }
        _ => {
            eprintln!("nuc: the interpreter stopped; this is a bug of the interpreter");
            ExitCode::from(70)
        }
    }
}
