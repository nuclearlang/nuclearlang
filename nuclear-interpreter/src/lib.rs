//! The native interpreter of NuclearLang (ADR-interpreter-0001): it reads the language's own AST and runs it.
#![forbid(unsafe_code)]

pub mod console;
pub mod interp;
pub mod library;
pub mod program;
pub mod synapsis;
pub mod value;

pub use interp::{Flow, Interp};
pub use program::Program;
pub use value::Value;

/// What every program has without declaring it, written in Nuclear and interpreted as a library: the base error,
/// the helpers and `EventEmitter` (library.md §13 and §14). A program's own declaration of the same name wins.
pub const LIBRARY: &[(&str, &str)] = &[
    ("error.nuc", "Error(message: string = \"\", status: int = 500)\n"),
    ("array.nuc", include_str!("../../nuclear-synapsis-framework/lodash/src/array.nuc")),
    ("collection.nuc", include_str!("../../nuclear-synapsis-framework/lodash/src/collection.nuc")),
    ("math.nuc", include_str!("../../nuclear-synapsis-framework/lodash/src/math.nuc")),
    ("string.nuc", include_str!("../../nuclear-synapsis-framework/lodash/src/string.nuc")),
    ("object.nuc", include_str!("../../nuclear-synapsis-framework/lodash/src/object.nuc")),
    ("function.nuc", include_str!("../../nuclear-synapsis-framework/lodash/src/function.nuc")),
    ("events.nuc", include_str!("../../nuclearlang/library/events.nuc")),
    ("http.nuc", include_str!("../library/http.nuc")),
    ("backend.nuc", include_str!("../library/backend.nuc")),
];

/// Parses a source for the whole run: the program is borrowed for `'static` by every thread that runs it.
pub fn parse(path: &str, src: &str) -> Result<&'static nuclear_syntax::ast::File, String> {
    let parsed = nuclear_syntax::parse(src);
    if let Some(d) = parsed.diagnostics.iter().find(|d| d.severity == nuclear_diag::Severity::Error) {
        let line = src[..d.span.start.min(src.len())].matches('\n').count() + 1;
        return Err(format!("{path}:{line}: {} {}", d.code.id, d.message));
    }
    Ok(Box::leak(Box::new(parsed.file)))
}

/// The files of a program, each with the kind its folder gives its declarations.
pub type Files = Vec<(&'static nuclear_syntax::ast::File, &'static str)>;

/// Parses a file and the files of the project it uses, each once.
pub fn load(path: &std::path::Path, seen: &mut Vec<std::path::PathBuf>, files: &mut Files) -> Result<(), String> {
    use std::path::Path;
    let path = path.canonicalize().map_err(|e| format!("{}: {e}", path.display()))?;
    if seen.contains(&path) {
        return Ok(());
    }
    seen.push(path.clone());
    let src = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let file = parse(&path.display().to_string(), &src)?;
    load_used(file, path.parent().unwrap_or(Path::new(".")), seen, files)?;
    files.push((file, synapsis::folder_kind(&path.display().to_string())));
    Ok(())
}

/// Loads the files a source uses, from `folder`: the source's own folder, or the one a program with no file (the
/// standard input, an entry of the console) was started in.
pub fn load_used(
    file: &'static nuclear_syntax::ast::File,
    folder: &std::path::Path,
    seen: &mut Vec<std::path::PathBuf>,
    files: &mut Files,
) -> Result<(), String> {
    use nuclear_syntax::ast::{Item, UsePath};
    for item in &file.items {
        if let Item::Use(u) = item
            && let UsePath::File(rel) = &u.path
        {
            let mut used = folder.join(rel);
            if used.extension().is_none() {
                used.set_extension("nuc");
            }
            load(&used, seen, files)?;
        }
    }
    Ok(())
}
