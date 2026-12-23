//! The session of the interactive console (`nuc` with no file): each entry is parsed and run in the same program,
//! which keeps what the entries before declared and assigned.

use crate::{Files, Interp, LIBRARY, Program, Value, load_used, parse};
use nuclear_syntax::ast::{Body, ExprKind, File, Item, Stmt};
use std::path::{Path, PathBuf};

pub struct Session {
    library: Vec<&'static File>,
    /// The entries that declared something and the files an entry used.
    files: Files,
    seen: Vec<PathBuf>,
    it: Interp,
}

/// Whether a first line waits for more: it opens a block (a declaration with its body below, an `if`, a loop) or
/// it is not finished (an open bracket, an operator at its end). Such an entry ends with an empty line.
pub fn waits(line: &str) -> bool {
    let parsed = nuclear_syntax::parse(line);
    let end = line.trim_end().len();
    let mut errors = parsed.diagnostics.iter().filter(|d| d.severity == nuclear_diag::Severity::Error).peekable();
    if errors.peek().is_some() {
        // what is missing is at the end of the line: the lines below may bring it
        return errors.any(|error| error.span.start >= end);
    }
    match parsed.file.items.last() {
        Some(Item::Decl(d)) => !matches!(d.body, Body::Expr(_)),
        Some(Item::Stmt(Stmt::Expr(e))) => matches!(e.kind, ExprKind::If(_) | ExprKind::Match(_)),
        Some(Item::Stmt(Stmt::If(_) | Stmt::For(_) | Stmt::While { .. } | Stmt::Match(_) | Stmt::Try(_))) => true,
        _ => false,
    }
}

/// How the console shows a value: a text between quotes, the rest as `print` writes it.
pub fn shown(value: &Value) -> String {
    match value {
        Value::Str(text) => format!("{text:?}"),
        value => value.display(),
    }
}

impl Session {
    pub fn new() -> Result<Session, String> {
        let mut library = Vec::new();
        LIBRARY.iter().try_for_each(|(name, src)| parse(name, src).map(|file| library.push(file)))?;
        let program: &'static Program = Box::leak(Box::new(Program::load(&library, &[])));
        Ok(Session { library, files: Vec::new(), seen: Vec::new(), it: Interp::new(program) })
    }

    /// Runs an entry. `Ok`: the value of its last line when it is an expression that gives one; `Err`: why the
    /// entry was not read, or the error it ended with.
    pub fn enter(&mut self, text: &str) -> Result<Option<Value>, String> {
        let entry = parse("<console>", text)?;
        // the files the entry uses, from the folder the console was opened in
        let mut used: Files = Vec::new();
        load_used(entry, Path::new("."), &mut self.seen, &mut used)?;
        let files = used.iter().map(|(file, _)| *file).chain([entry]);
        let items = files.flat_map(|file| file.items.iter());
        let mut lines = Vec::new();
        let mut declared = Vec::new();
        for item in items {
            match item {
                Item::Stmt(line) => lines.push(line),
                Item::Decl(d) => declared.push(d.name.name.as_str()),
                Item::Use(_) => {}
            }
        }
        // the program is made again only when the entry declares: what the entries before made stays as it is
        if !declared.is_empty() {
            self.files.extend(used);
            self.files.push((entry, ""));
            let program: &'static Program = Box::leak(Box::new(Program::load(&self.library, &self.files)));
            self.it = self.it.grown(program, &declared);
        }
        let value = self.it.lines(&lines).map_err(|error| error.display())?;
        Ok(value.filter(|value| !matches!(value, Value::Null)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_that_opens_a_block_or_is_not_finished_waits() {
        for line in [
            "add(a: int, b: int) int",
            "Point(x: int, y: int)",
            "if x > 1",
            "for i in 0..3",
            "while true",
            "xs = [1,",
            "print(\"a\",",
            "try",
            "match x",
        ] {
            assert!(waits(line), "{line}");
        }
        for line in [
            "x = 1",
            "print(x)",
            "1 + 2",
            "double(n: int) int = n * 2",
            "xs = [1, 2]",
            "x = )",
            "throw Error(\"no\")",
            "",
        ] {
            assert!(!waits(line), "{line}");
        }
    }

    #[test]
    fn a_session_keeps_what_its_entries_made() {
        let mut session = Session::new().unwrap();
        let mut enter = |text: &str| session.enter(text).map(|value| value.as_ref().map(shown));
        assert_eq!(enter("x = 20"), Ok(None));
        assert_eq!(enter("x + 1"), Ok(Some("21".to_string())));
        assert_eq!(enter("double(n: int) int = n * 2"), Ok(None));
        assert_eq!(enter("double(x)"), Ok(Some("40".to_string())));
        assert_eq!(enter("\"a\" + \"b\""), Ok(Some("\"ab\"".to_string())));
        assert_eq!(enter("Color\n  red\n  green\n"), Ok(None));
        assert_eq!(enter("c = Color.red"), Ok(None));
        // a class declared later leaves the enum's values as they were
        assert_eq!(enter("Point(x: int, y: int)\n  sum() int = x + y\n"), Ok(None));
        assert_eq!(enter("c == Color.red"), Ok(Some("true".to_string())));
        assert_eq!(enter("p = Point(1, 2)"), Ok(None));
        assert_eq!(enter("p.sum()"), Ok(Some("3".to_string())));
        // a function declared again replaces the one before
        assert_eq!(enter("double(n: int) int = n * 3"), Ok(None));
        assert_eq!(enter("double(x)"), Ok(Some("60".to_string())));
        assert_eq!(enter("for i in 0..2\n  x += i\n"), Ok(None));
        assert_eq!(enter("x"), Ok(Some("21".to_string())));
        assert_eq!(enter("throw Error(\"no\")"), Err("no".to_string()));
        assert!(enter("x = )").is_err());
        assert_eq!(enter("print(x)"), Ok(None));
    }
}
