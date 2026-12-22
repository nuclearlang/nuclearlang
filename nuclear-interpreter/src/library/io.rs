//! The terminal, files and the program (library.md §14). An error of the system is thrown as an `Error`.

use super::{int, string, value};
use crate::interp::Interp;
use crate::value::*;
use std::io::{BufRead, Read, Write};
use std::path::Path;

/// A line without its end (`\n` or `\r\n`).
fn chomp(mut line: String) -> String {
    if line.ends_with('\n') {
        line.pop();
        if line.ends_with('\r') {
            line.pop();
        }
    }
    line
}

/// The lines of a text; an end at the end of the text adds no empty line.
pub fn lines(text: &str) -> Vec<Value> {
    text.split_inclusive('\n').map(|l| Value::str(chomp(l.to_string()))).collect()
}

pub fn console(it: &Interp, name: &str, args: Args) -> R {
    let rest = || {
        let mut text = String::new();
        let _ = std::io::stdin().lock().read_to_string(&mut text);
        text
    };
    Ok(match name {
        "readLine" => {
            if let Some(Value::Str(prompt)) = args.get(0, "prompt") {
                let mut out = std::io::stdout().lock();
                let _ = out.write_all(prompt.as_bytes()).and_then(|_| out.flush());
            }
            let mut line = String::new();
            match std::io::stdin().lock().read_line(&mut line) {
                Ok(n) if n > 0 => Value::str(chomp(line)),
                _ => Value::Null,
            }
        }
        "readLines" => Value::list(lines(&rest())),
        "readAll" => Value::str(rest()),
        "write" => {
            let text = value(it, &args, 0, "text")?.display();
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(text.as_bytes()).and_then(|_| out.flush());
            Value::Null
        }
        "error" => {
            eprintln!("{}", value(it, &args, 0, "text")?.display());
            Value::Null
        }
        _ => return Err(it.error(format!("Console has no method {name}"))),
    })
}

pub fn files(it: &Interp, name: &str, args: Args) -> R {
    let path = string(it, &args, 0, "path")?;
    let path = Path::new(&*path);
    let fail = |e: std::io::Error| it.error(format!("{}: {e}", path.display()));
    Ok(match name {
        "read" => Value::str(std::fs::read_to_string(path).map_err(fail)?),
        "readLines" => Value::list(lines(&std::fs::read_to_string(path).map_err(fail)?)),
        "readBytes" => Value::Bytes(std::fs::read(path).map_err(fail)?.into()),
        "write" => {
            std::fs::write(path, &*string(it, &args, 1, "text")?).map_err(fail)?;
            Value::Null
        }
        "writeBytes" => match args.get(1, "bytes") {
            Some(Value::Bytes(b)) => {
                std::fs::write(path, &**b).map_err(fail)?;
                Value::Null
            }
            _ => return Err(it.error("writeBytes takes Bytes")),
        },
        "append" => {
            let text = string(it, &args, 1, "text")?;
            let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path).map_err(fail)?;
            file.write_all(text.as_bytes()).map_err(fail)?;
            Value::Null
        }
        "exists" => Value::Bool(path.exists()),
        "isFolder" => Value::Bool(path.is_dir()),
        "list" => {
            let mut names: Vec<String> = std::fs::read_dir(path)
                .map_err(fail)?
                .filter_map(|e| Some(e.ok()?.file_name().to_string_lossy().into_owned()))
                .collect();
            names.sort();
            Value::list(names.into_iter().map(Value::str).collect())
        }
        "makeFolder" => {
            std::fs::create_dir_all(path).map_err(fail)?;
            Value::Null
        }
        "rename" => {
            std::fs::rename(path, &*string(it, &args, 1, "to")?).map_err(fail)?;
            Value::Null
        }
        "remove" => {
            if path.is_dir() { std::fs::remove_dir(path) } else { std::fs::remove_file(path) }.map_err(fail)?;
            Value::Null
        }
        _ => return Err(it.error(format!("Files has no method {name}"))),
    })
}

pub fn program(it: &Interp, name: &str, args: Args) -> R {
    match name {
        "env" => Ok(std::env::var(&*string(it, &args, 0, "name")?).map(Value::str).unwrap_or(Value::Null)),
        "exit" => {
            let _ = std::io::stdout().flush();
            std::process::exit(int(it, &args, 0, "code")? as i32)
        }
        _ => Err(it.error(format!("Program has no method {name}"))),
    }
}
