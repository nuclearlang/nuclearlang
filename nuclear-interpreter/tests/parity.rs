//! The language's program folders, run by the interpreter: each program prints what its `.out` says, the text it
//! prints built for every target (root rule 16). `tests/pending.txt` names the programs that do not pass yet; a
//! listed program that passes fails the test, so the list only shrinks.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const FOLDERS: &[&str] = &["conformance", "semantics", "stdlib", "scripting"];

/// What the program printed, or why it did not finish.
fn run(program: &Path, work: &Path) -> Result<String, String> {
    let input = program.with_extension("in");
    let stdin = if input.exists() { Stdio::from(std::fs::File::open(input).unwrap()) } else { Stdio::null() };
    let mut child = Command::new(env!("CARGO_BIN_EXE_nuc"))
        .arg(program)
        .env("NUCLEAR_TEST_DIR", work)
        .stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if started.elapsed() > Duration::from_secs(30) {
            let _ = child.kill();
            return Err("it did not end in 30 s".into());
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let (mut out, mut err) = (String::new(), String::new());
    child.stdout.take().unwrap().read_to_string(&mut out).map_err(|e| e.to_string())?;
    child.stderr.take().unwrap().read_to_string(&mut err).map_err(|e| e.to_string())?;
    // what a program writes to the error output is not its output
    if status.success() { Ok(out) } else { Err(format!("{out}{}", err.trim())) }
}

#[test]
fn the_programs_of_the_language_print_the_same_here() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let examples = root.join("../nuclearlang/examples");
    let pending: Vec<String> = std::fs::read_to_string(root.join("tests/pending.txt"))
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    // a program's name, its file and the file of what it prints
    let mut programs: Vec<(String, PathBuf, PathBuf)> = Vec::new();
    for folder in FOLDERS {
        let mut found: Vec<PathBuf> = std::fs::read_dir(examples.join(folder))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "nuc") && p.with_extension("out").exists())
            .collect();
        found.sort();
        programs.extend(found.into_iter().map(|p| {
            let out = p.with_extension("out");
            (format!("{folder}/{}", p.file_stem().unwrap().to_string_lossy()), p, out)
        }));
    }
    // the helpers' own tests: a project of several files, the helpers being the interpreter's own
    let helpers = root.join("../nuclear-synapsis-framework/lodash/test");
    let mut tests: Vec<PathBuf> = std::fs::read_dir(&helpers)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with("_test.nuc"))
        .collect();
    tests.sort();
    for test in tests {
        let name = test.file_stem().unwrap().to_string_lossy().trim_end_matches("_test").to_string();
        let out = helpers.join(format!("{name}.out"));
        programs.push((format!("helpers/{name}"), test, out));
    }
    assert!(programs.len() > 50, "the program folders were not found");
    let work = std::env::temp_dir().join(format!("nuc-parity-{}", std::process::id()));
    let results: Vec<(String, Result<(), String>)> = std::thread::scope(|scope| {
        let handles: Vec<_> = programs
            .iter()
            .map(|(name, path, out)| {
                let dir = work.join(name);
                scope.spawn(move || {
                    std::fs::create_dir_all(&dir).unwrap();
                    let want = std::fs::read_to_string(out).unwrap();
                    let outcome = match run(path, &dir) {
                        Ok(got) if got == want => Ok(()),
                        Ok(got) => Err(format!("--- expected\n{want}--- printed\n{got}")),
                        Err(why) => Err(why),
                    };
                    (name.clone(), outcome)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let _ = std::fs::remove_dir_all(&work);
    let report = std::env::var("PARITY_REPORT").is_ok();
    let mut problems = Vec::new();
    let mut passed = 0;
    for (name, outcome) in &results {
        let listed = pending.contains(name);
        match outcome {
            Ok(()) => {
                passed += 1;
                if listed {
                    problems.push(format!("{name} passes: remove it from tests/pending.txt"));
                }
            }
            Err(why) if !listed => problems.push(format!("{name} fails:\n{why}")),
            Err(why) if report => println!("FAIL  {name}: {}", why.lines().last().unwrap_or("")),
            Err(_) => {}
        }
    }
    println!("{passed} of {} programs pass; {} pending", results.len(), pending.len());
    for p in &pending {
        if !results.iter().any(|(n, _)| n == p) {
            problems.push(format!("{p} is in tests/pending.txt and is not a program"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n\n"));
}
