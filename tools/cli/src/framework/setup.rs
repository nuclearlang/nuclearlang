//! `nuclear setup flutter`: installs the Flutter this version of NuclearLang supports, when the user says yes
//! (ADR-platform-0018): the system packages (with the distribution's own package manager), the exact build of
//! runtimes.lock (checked against its SHA-256) in a folder of its own per version, and a final check. The Flutter and
//! the PATH of the user are never touched: `nuclear` finds its own.

use sha2::{Digest, Sha256};
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The runtimes of this version, compiled in: no file of the machine says which Flutter is supported.
const LOCK: &str = include_str!("../../../../installer/release/runtimes.lock");
const STEPS: usize = 4;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Manager {
    Apt,
    Dnf,
    Pacman,
    Zypper,
}

/// The Flutters of the lock: version, system, sha256 and address of each.
fn flutters() -> impl Iterator<Item = [&'static str; 4]> {
    LOCK.lines().filter_map(|l| match l.split_whitespace().collect::<Vec<_>>()[..] {
        ["flutter", version, system, sha, url] => Some([version, system, sha, url]),
        _ => None,
    })
}

/// The versions of Flutter this NuclearLang supports; the first is the one it installs.
pub(super) fn flutter_tags() -> Vec<&'static str> {
    let mut tags: Vec<&str> = flutters().map(|f| f[0]).collect();
    tags.dedup();
    tags
}

pub(super) fn supports(version: &str) -> bool {
    flutter_tags().contains(&version)
}

/// What is said of a Flutter of another version.
pub(super) fn unsupported(version: &str) -> String {
    format!(
        "Flutter {version} is not one NuclearLang supports ({}): install the supported one beside it with nuclear setup flutter",
        flutter_tags().join(", ")
    )
}

/// The version of an SDK, from the files Flutter writes in it (nothing is run); `None` before its first run.
pub(super) fn flutter_version(bin: &Path) -> Option<String> {
    let real = bin.canonicalize().ok()?;
    [bin, &real].into_iter().filter_map(|b| b.parent()?.parent()).find_map(|root| {
        let json = std::fs::read_to_string(root.join("bin/cache/flutter.version.json")).ok();
        let json = json.and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
        json.and_then(|v| v["frameworkVersion"].as_str().map(String::from))
            .or_else(|| std::fs::read_to_string(root.join("version")).ok().map(|t| t.trim().to_string()))
    })
}

/// Where NuclearLang's own Flutters are, a folder per version: beside the installation, which an update replaces.
fn own_folder() -> PathBuf {
    let install = nuclear_dialect::install_dir().unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share/nuclearlang")
    });
    let name = install.file_name().unwrap_or_default().to_string_lossy().to_string();
    install.with_file_name(format!("{name}-flutter"))
}

/// The `bin/` of NuclearLang's own Flutters: the supported ones in their order, then what an older version installed.
pub(super) fn own_flutters() -> Vec<PathBuf> {
    let folder = own_folder();
    let mut dirs: Vec<PathBuf> = flutter_tags().into_iter().map(|v| folder.join(v)).collect();
    dirs.extend(std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|e| e.path()));
    dirs.into_iter().map(|d| d.join("bin")).collect()
}

/// `--yes`: the user already approved it (the installer asked), or nobody is there to ask (a CI).
pub fn setup(rest: Vec<String>) -> Result<(), String> {
    let yes = match rest.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => false,
        ["--yes"] => true,
        _ => return Err(format!("nuclear setup {}: not an option (nuclear setup flutter [--yes])", rest.join(" "))),
    };
    if let Some(bin) = super::find_flutter() {
        match flutter_version(&bin) {
            Some(v) if !supports(&v) => println!("{} {}", super::landing::warn("!"), unsupported(&v)),
            v => {
                println!("Flutter {} is already installed: {}", v.unwrap_or_default(), bin.display());
                println!("Check everything synapsis needs with: nuclear doctor");
                return Ok(());
            }
        }
    }
    let system = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
    let Some([version, _, sha, url]) = flutters().find(|f| f[1] == system) else {
        return Err(format!("Flutter publishes no build for this system ({system}): mobile apps need another machine"));
    };
    let folder = own_folder();
    let sdk = folder.join(version);
    println!("This installs Flutter {version}, the version this NuclearLang supports, only for NuclearLang:");
    println!("  1. the system packages Flutter needs");
    println!("  2. download it (about 2 GB) and check it");
    println!("  3. unpack it in {}", sdk.display());
    println!("  4. check that it works");
    println!("A Flutter you already have, and your PATH, stay as they are.");
    if !yes && !ask("Install it?") {
        return Ok(());
    }
    packages(std::env::consts::OS)?;
    std::fs::create_dir_all(&folder).map_err(|e| format!("cannot create {}: {e}", folder.display()))?;
    let archive = download(url, sha, &folder)?;
    unpack(&archive, &folder, &sdk)?;
    verify(&sdk)
}

/// Step 1: the packages of https://docs.flutter.dev/install/manual (download and unpack) and of
/// https://docs.flutter.dev/platform-integration/linux/setup (run the app on this computer).
fn packages(os: &str) -> Result<(), String> {
    step(1, "System packages");
    if os == "windows" {
        let git = Command::new("git").arg("--version").output().is_ok_and(|o| o.status.success());
        println!("Flutter needs Git for Windows.");
        return if git {
            println!("{} already installed", super::landing::ok("✓"));
            Ok(())
        } else {
            Err("Git is not installed: winget install Git.Git, then run nuclear setup flutter again in a new terminal".into())
        };
    }
    if os == "macos" {
        println!("Flutter needs Apple's command line tools (git, clang).");
        if Command::new("xcode-select").arg("-p").output().is_ok_and(|o| o.status.success()) {
            println!("{} already installed", super::landing::ok("✓"));
        } else if ask("Install them now? (a window from macOS opens)") {
            shell("xcode-select", &["--install"])?;
            pause("When the installation window finishes, press Enter to go on.");
        }
        return Ok(());
    }
    println!("Flutter needs: curl, git, unzip, xz, zip and GLU to download and run its tools; clang, cmake,");
    println!("ninja, pkg-config and GTK 3 to run your app on this computer (Linux desktop: try it without a phone).");
    let Some(manager) = manager() else {
        println!("I don't know the package manager of this distribution. Install those packages with yours,");
        println!("then press Enter.");
        pause("");
        return Ok(());
    };
    let missing: Vec<&str> = names(manager).iter().copied().filter(|p| !installed(manager, p)).collect();
    if missing.is_empty() {
        println!("{} all installed", super::landing::ok("✓"));
        return Ok(());
    }
    println!("Missing: {}", missing.join(" "));
    println!("It needs administrator rights (sudo asks for your password).");
    if !ask("Install them?") {
        println!("{} Flutter may fail until they are installed.", super::landing::warn("Skipped:"));
        return Ok(());
    }
    install_packages(manager, &missing)
}

/// System packages with the distribution's manager, through sudo.
fn install_packages(manager: Manager, packages: &[&str]) -> Result<(), String> {
    let (program, mut args): (&str, Vec<&str>) = match manager {
        Manager::Apt => ("apt-get", vec!["install", "-y"]),
        Manager::Dnf => ("dnf", vec!["install", "-y"]),
        Manager::Pacman => ("pacman", vec!["-S", "--needed"]),
        Manager::Zypper => ("zypper", vec!["install"]),
    };
    args.extend(packages);
    if manager == Manager::Apt {
        shell("sudo", &["apt-get", "update", "-y"])?;
    }
    shell("sudo", &[&[program][..], &args].concat())
}

/// The package manager, from /etc/os-release (`ID` and `ID_LIKE`).
fn manager() -> Option<Manager> {
    let text = std::fs::read_to_string("/etc/os-release").ok()?;
    let ids: Vec<String> = text
        .lines()
        .filter_map(|l| l.strip_prefix("ID=").or_else(|| l.strip_prefix("ID_LIKE=")))
        .flat_map(|v| v.trim_matches('"').split_whitespace().map(str::to_string).collect::<Vec<_>>())
        .collect();
    let has = |names: &[&str]| ids.iter().any(|id| names.contains(&id.as_str()));
    match () {
        _ if has(&["debian", "ubuntu"]) => Some(Manager::Apt),
        _ if has(&["fedora", "rhel", "centos"]) => Some(Manager::Dnf),
        _ if has(&["arch"]) => Some(Manager::Pacman),
        _ if has(&["suse", "opensuse"]) => Some(Manager::Zypper),
        _ => None,
    }
}

fn names(m: Manager) -> &'static [&'static str] {
    match m {
        Manager::Apt => &[
            "curl",
            "git",
            "unzip",
            "xz-utils",
            "zip",
            "libglu1-mesa",
            "clang",
            "cmake",
            "ninja-build",
            "pkg-config",
            "libgtk-3-dev",
            "libstdc++-12-dev",
        ],
        Manager::Dnf => &[
            "curl",
            "git",
            "unzip",
            "xz",
            "zip",
            "mesa-libGLU",
            "clang",
            "cmake",
            "ninja-build",
            "pkgconf-pkg-config",
            "gtk3-devel",
            "libstdc++-devel",
        ],
        Manager::Pacman => &["curl", "git", "unzip", "xz", "zip", "glu", "clang", "cmake", "ninja", "pkgconf", "gtk3"],
        Manager::Zypper => &[
            "curl",
            "git",
            "unzip",
            "xz",
            "zip",
            "libGLU1",
            "clang",
            "cmake",
            "ninja",
            "pkg-config",
            "gtk3-devel",
            "libstdc++-devel",
        ],
    }
}

fn installed(m: Manager, package: &str) -> bool {
    let (program, args) = match m {
        Manager::Apt => ("dpkg", ["-s", package]),
        Manager::Dnf | Manager::Zypper => ("rpm", ["-q", package]),
        Manager::Pacman => ("pacman", ["-Q", package]),
    };
    Command::new(program).args(args).output().is_ok_and(|o| o.status.success())
}

/// Step 2: the build of the lock, checked against its SHA-256. A download cut before goes on where it stopped.
fn download(url: &str, sha: &str, folder: &Path) -> Result<PathBuf, String> {
    step(2, "Download Flutter");
    let file = folder.join(url.rsplit('/').next().unwrap_or(url));
    if file.is_file() && sha256(&file)? == sha {
        println!("{} already downloaded", super::landing::ok("✓"));
        return Ok(file);
    }
    let part = file.with_extension("part");
    shell("curl", &["-fL", "--retry", "3", "-C", "-", "--progress-bar", "-o", &part.to_string_lossy(), url])?;
    println!("Checking the download (SHA-256)...");
    if sha256(&part)? != sha {
        let _ = std::fs::remove_file(&part);
        return Err("the download is damaged (its SHA-256 does not match): run nuclear setup flutter again".into());
    }
    std::fs::rename(&part, &file).map_err(|e| format!("cannot write {}: {e}", file.display()))?;
    println!("{} verified", super::landing::ok("✓"));
    Ok(file)
}

fn sha256(file: &Path) -> Result<String, String> {
    let fail = |e: std::io::Error| format!("cannot read {}: {e}", file.display());
    let (mut f, mut hash) = (std::fs::File::open(file).map_err(fail)?, Sha256::new());
    let mut buffer = vec![0; 1 << 20];
    loop {
        match f.read(&mut buffer).map_err(fail)? {
            0 => return Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect()),
            n => hash.update(&buffer[..n]),
        }
    }
}

/// Step 3: unpacked aside and moved to its folder once whole, so a cut one is never taken for an SDK.
fn unpack(archive: &Path, folder: &Path, sdk: &Path) -> Result<(), String> {
    step(3, "Unpack");
    let aside = folder.join(".unpack");
    let fail = |e: std::io::Error| format!("cannot write {}: {e}", folder.display());
    for old in [&aside, sdk] {
        if old.exists() {
            std::fs::remove_dir_all(old).map_err(fail)?;
        }
    }
    std::fs::create_dir_all(&aside).map_err(fail)?;
    let (a, d) = (archive.to_string_lossy(), aside.to_string_lossy());
    if cfg!(target_os = "macos") {
        shell("unzip", &["-q", &a, "-d", &d])?
    } else {
        // root (a CI's container) would keep the owner of the archive, and git refuses another owner's folder
        shell("tar", &["--no-same-owner", "-xf", &a, "-C", &d])?
    }
    std::fs::rename(aside.join("flutter"), sdk).map_err(fail)?;
    let _ = std::fs::remove_dir(&aside);
    let _ = std::fs::remove_file(archive);
    println!("{} Flutter is in {}", super::landing::ok("✓"), sdk.display());
    Ok(())
}

/// Step 4: the first run of flutter (it downloads the Dart SDK it carries) and what to do next.
fn verify(sdk: &Path) -> Result<(), String> {
    step(4, "Check");
    println!("The first run of flutter prepares its tools (it takes a minute).");
    shell(&sdk.join("bin").join(super::FLUTTER_EXE).to_string_lossy(), &["--no-version-check", "--version"])?;
    println!("\n{} Flutter is installed. Next:", super::landing::ok("✓"));
    println!(
        "  {}{}",
        super::landing::cmd("nuclear doctor"),
        super::landing::dim("        everything NuclearLang and Synapsis need")
    );
    println!(
        "  {}{}",
        super::landing::cmd(&format!("{} doctor", sdk.join("bin").join(super::FLUTTER_EXE).display())),
        super::landing::dim("    devices: Android, iOS, web, this computer")
    );
    println!("  {}{}", super::landing::cmd("nuclear new <name>"), super::landing::dim("    your first app"));
    Ok(())
}

fn step(n: usize, title: &str) {
    println!("\n{}", super::landing::name(&format!("── Step {n} of {STEPS} · {title} ──")));
}

/// Asks a yes/no question; Enter means yes. Without an answer (no terminal) it is no.
pub(super) fn ask(question: &str) -> bool {
    print!("{} {} ", super::landing::name(question), super::landing::dim("[Y/n]"));
    let _ = std::io::stdout().flush();
    let mut answer = String::new();
    match std::io::stdin().lock().read_line(&mut answer) {
        Ok(0) | Err(_) => {
            println!();
            false
        }
        Ok(_) => matches!(answer.trim().to_lowercase().as_str(), "" | "y" | "yes" | "s" | "si" | "sí"),
    }
}

fn pause(message: &str) {
    if !message.is_empty() {
        println!("{message}");
    }
    let _ = std::io::stdin().lock().read_line(&mut String::new());
}

/// Runs a command in front of the user (it may ask for a password), showing it first.
pub(super) fn shell(program: &str, args: &[&str]) -> Result<(), String> {
    println!("{} {}", super::landing::dim("$"), super::landing::cmd(&format!("{program} {}", args.join(" "))));
    let status = Command::new(program).args(args).status().map_err(|e| format!("cannot run {program}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program} failed: fix what it says and run it again"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each supported version has its tag for every system, and the first is the one the checks run with (the CI).
    #[test]
    fn every_supported_flutter_is_pinned_for_every_system() {
        for tag in flutter_tags() {
            let systems: Vec<&str> = flutters().filter(|f| f[0] == tag).map(|f| f[1]).collect();
            assert_eq!(systems, ["linux-x86_64", "macos-x86_64", "macos-aarch64", "windows-x86_64"], "{tag}");
        }
        for [version, _, sha, url] in flutters() {
            assert!(sha.len() == 64 && url.contains(&format!("_{version}-stable.")), "{version} {url}");
        }
        for ci in ["language", "platform-mobile", "website"] {
            let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../.github/workflows/{ci}.yml"));
            let text = std::fs::read_to_string(file).unwrap();
            assert!(text.contains(&format!("flutter-version: {}\n", flutter_tags()[0])), "{ci}.yml");
        }
        assert!(supports(flutter_tags()[0]) && !supports("3.50.3"));
    }

    /// Every distribution has the packages of the docs' list (download tools + Linux desktop).
    #[test]
    fn every_manager_names_the_packages() {
        for m in [Manager::Apt, Manager::Dnf, Manager::Pacman, Manager::Zypper] {
            let n = names(m);
            for tool in ["curl", "git", "unzip", "zip", "clang", "cmake"] {
                assert!(n.contains(&tool), "{m:?} lacks {tool}");
            }
        }
    }
}
