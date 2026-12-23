//! The interactive console in a terminal: `nuc` with no file. It reads an entry (a line, or a block that an empty
//! line ends), runs it in the session and shows the value it gives.

use nuclear_interpreter::console::{Session, shown, waits};
use nuclear_interpreter::interp::INTERRUPTED;
use rustyline::DefaultEditor;
use rustyline::error::ReadlineError;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

const HELP: &str = "\
An entry is a line of Nuclear: it runs when you press Enter, and the value of an expression is shown.
A line that opens a block (a function, a class, if, for, while, try, match) waits for its lines: indent them,
and end the block with an empty line.
What an entry declares or assigns stays for the entries after it; `use` loads a file of this folder.

  help          this text
  exit, quit    leave (also Ctrl-D)
  Ctrl-C        drop the entry being written, or stop the code that runs";

/// Where the entries of earlier sessions are kept: the state folder of NuclearLang on this machine.
fn history() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    let folder = if cfg!(windows) {
        var("APPDATA")?.join("nuclearlang")
    } else {
        var("XDG_STATE_HOME").or_else(|| var("HOME").map(|home| home.join(".local/state")))?.join("nuclearlang")
    };
    std::fs::create_dir_all(&folder).ok()?;
    Some(folder.join("nuc_history"))
}

/// Runs the console until the user leaves it. `Err`: the console could not start.
pub fn run() -> Result<(), String> {
    let mut session = Session::new()?;
    let mut editor = DefaultEditor::new().map_err(|error| error.to_string())?;
    let history = history();
    if let Some(file) = &history {
        let _ = editor.load_history(file);
    }
    // while code runs, Ctrl-C stops it; a second one, when nothing answered the first, ends the console
    let _ = ctrlc::set_handler(|| {
        if INTERRUPTED.swap(true, Ordering::Relaxed) {
            std::process::exit(130);
        }
    });
    println!("nuc {} (NuclearLang)", env!("CARGO_PKG_VERSION"));
    println!("Type help for how the console works; exit or Ctrl-D leaves it.");
    'entries: loop {
        let mut entry = match editor.readline(">>> ") {
            Ok(line) => line,
            Err(ReadlineError::Interrupted) => continue,
            Err(ReadlineError::Eof) => break,
            Err(error) => return Err(error.to_string()),
        };
        match entry.trim() {
            "" => continue,
            "exit" | "quit" => break,
            "help" => {
                println!("{HELP}");
                continue;
            }
            _ => {}
        }
        if waits(&entry) {
            loop {
                match editor.readline("... ") {
                    Ok(line) if line.trim().is_empty() => break,
                    Ok(line) => {
                        entry.push('\n');
                        entry.push_str(&line);
                    }
                    Err(ReadlineError::Interrupted) => continue 'entries,
                    Err(_) => break,
                }
            }
        }
        let _ = editor.add_history_entry(entry.as_str());
        entry.push('\n');
        INTERRUPTED.store(false, Ordering::Relaxed);
        match session.enter(&entry) {
            Ok(Some(value)) => println!("{}", shown(&value)),
            Ok(None) => {}
            Err(error) => eprintln!("{error}"),
        }
        INTERRUPTED.store(false, Ordering::Relaxed);
    }
    if let Some(file) = &history {
        let _ = editor.save_history(file);
    }
    Ok(())
}
