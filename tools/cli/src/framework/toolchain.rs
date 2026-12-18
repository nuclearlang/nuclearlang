//! The toolchains of the backend and web platforms: Python (fastapi) and Node.js (nestjs, react). Both come with the
//! installation, the exact builds of its version (`<installation>/toolchains/`, ADR-platform-0018), and nothing of the
//! machine is used in their place: not its PATH, not its variables for Python and Node.js (`Tool::outside`). The one
//! exception is the user's own word: `NUCLEAR_PYTHON`, `NUCLEAR_NODE` (the executable, what the editor's settings pass).
//! The source tree, which is no installation, uses the PATH. A dialect names the one it needs with `[toolchain] needs`.

use std::path::{Path, PathBuf};
use std::process::Command;

pub struct Tool {
    /// `python`, `node`: the word of `nuclear setup <name>` and of `[toolchain] needs`, and the folder in `toolchains/`
    pub name: &'static str,
    /// the variable that names the executable
    pub env: &'static str,
    /// the executable, in the PATH and in Nuclear's own (`bin/<exe>`)
    pub exe: &'static str,
    /// what it is, for people
    pub what: &'static str,
    /// the variables that would bring the machine's packages into NuclearLang's own: taken away
    pub outside: &'static [&'static str],
}

pub const PYTHON: Tool = Tool {
    name: "python",
    env: "NUCLEAR_PYTHON",
    exe: "python3",
    what: "Python (backend: fastapi)",
    outside: &["PYTHONHOME", "PYTHONPATH", "PYTHONSTARTUP", "PYTHONUSERBASE"],
};
pub const NODE: Tool = Tool {
    name: "node",
    env: "NUCLEAR_NODE",
    exe: "node",
    what: "Node.js (backend: nestjs; web: react)",
    outside: &["NODE_PATH", "NPM_CONFIG_PREFIX", "npm_config_prefix"],
};
pub const ALL: [&Tool; 2] = [&PYTHON, &NODE];

pub fn of(name: &str) -> Option<&'static Tool> {
    ALL.into_iter().find(|t| t.name == name)
}

/// Where a toolchain was found.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Source {
    /// the user's own, named by its variable
    Env,
    /// NuclearLang's own, part of the installation
    Included,
    /// the machine's: only in the source tree
    Path,
}

/// The executable of NuclearLang's own copy in an installation.
fn own(t: &Tool, install: &Path) -> PathBuf {
    let dir = install.join("toolchains").join(t.name);
    if cfg!(windows) { dir.join(format!("{}.exe", t.name)) } else { dir.join("bin").join(t.exe) }
}

/// The executable of a toolchain and where it was found.
pub fn find(t: &Tool) -> Option<(PathBuf, Source)> {
    find_in(t, nuclear_dialect::install_dir().as_deref(), std::env::var_os(t.env).map(PathBuf::from), std::env::var_os("PATH"))
}

fn find_in(
    t: &Tool,
    install: Option<&Path>,
    named: Option<PathBuf>,
    path: Option<std::ffi::OsString>,
) -> Option<(PathBuf, Source)> {
    let own = install.map(|d| own(t, d));
    if let Some(p) = named.filter(|p| p.is_file() && Some(p) != own.as_ref()) {
        return Some((p, Source::Env));
    }
    // an installation without its runtime is damaged: the machine's never takes its place
    if let Some(p) = own {
        return p.is_file().then_some((p, Source::Included));
    }
    let names: &[&str] = if cfg!(windows) { &["python.exe", "node.exe"] } else { &[t.exe] };
    std::env::split_paths(&path?)
        .flat_map(|d| names.iter().map(move |n| d.join(n)))
        .find(|p| p.is_file() && p.file_stem().is_some_and(|s| t.exe.starts_with(&*s.to_string_lossy())))
        .map(|p| (p, Source::Path))
}

/// What a missing toolchain's user does.
pub fn missing(t: &Tool) -> String {
    match nuclear_dialect::install_dir() {
        Some(_) => format!("{} comes with NuclearLang and is not in this installation: run nuclear update --reinstall", t.what),
        None => format!("{} is not in the PATH (the source tree uses the machine's; an installation has its own)", t.what),
    }
}

/// Before a toolchain command of a dialect (`[toolchain] needs`): its toolchain found and put first in the PATH of
/// the commands this process runs, with none of the machine's packages in it.
pub fn ready(needs: Option<&str>) -> Result<(), String> {
    let Some(t) = needs.and_then(of) else { return Ok(()) };
    let (exe, source) = find(t).ok_or_else(|| missing(t))?;
    version(&exe).map_err(|e| format!("{} ({}) does not run: {e}\nnuclear doctor says what to do", t.what, exe.display()))?;
    let mut dirs = vec![exe.parent().map(Path::to_path_buf).unwrap_or_default()];
    dirs.extend(std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default());
    let path = std::env::join_paths(dirs).map_err(|e| e.to_string())?;
    // SAFETY: the command line tool runs one thread here, before it starts the toolchain's commands
    unsafe {
        std::env::set_var("PATH", path);
        if source == Source::Included {
            t.outside.iter().for_each(|v| std::env::remove_var(v));
        }
    }
    Ok(())
}

/// `nuclear setup python|node`: there is nothing to install, they come with NuclearLang; which one is used.
pub fn show(t: &Tool) -> Result<(), String> {
    let (exe, source) = find(t).ok_or_else(|| missing(t))?;
    let v = version(&exe).map_err(|e| format!("{} ({}) does not run: {e}", t.what, exe.display()))?;
    let whose = if source == Source::Included { "comes with NuclearLang" } else { "is yours" };
    println!("{} {v} {whose}: {}", super::landing::ok("✓"), exe.display());
    Ok(())
}

/// What `<exe> --version` prints, or why it does not run.
pub fn version(exe: &Path) -> Result<String, String> {
    let out = Command::new(exe).arg("--version").output().map_err(|e| format!("cannot run {}: {e}", exe.display()))?;
    let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    if out.status.success() {
        Ok(text(if out.stdout.is_empty() { &out.stderr } else { &out.stdout }))
    } else {
        Err(text(&out.stderr))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_installation_never_uses_the_machines() {
        let root = std::env::temp_dir().join(format!("nuclear-toolchain-{}", std::process::id()));
        let exe = |p: PathBuf| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, "").unwrap();
            p
        };
        let machine = exe(root.join("usr").join(if cfg!(windows) { "node.exe" } else { "node" }));
        let path = || Some(root.join("usr").into_os_string());
        let install = root.join("install");
        // the source tree: the PATH; an installation without its own: none
        assert_eq!(find_in(&NODE, None, None, path()), Some((machine.clone(), Source::Path)));
        assert_eq!(find_in(&NODE, Some(&install), None, path()), None);
        let ours = exe(own(&NODE, &install));
        assert_eq!(find_in(&NODE, Some(&install), None, path()), Some((ours.clone(), Source::Included)));
        // the editor may name NuclearLang's own; another one is the user's word
        assert_eq!(find_in(&NODE, Some(&install), Some(ours.clone()), path()), Some((ours, Source::Included)));
        assert_eq!(find_in(&NODE, Some(&install), Some(machine.clone()), path()), Some((machine, Source::Env)));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_toolchain_is_known_by_its_name() {
        assert_eq!(of("python").map(|t| t.env), Some("NUCLEAR_PYTHON"));
        assert_eq!(of("node").map(|t| t.env), Some("NUCLEAR_NODE"));
        assert!(of("flutter").is_none());
    }
}
