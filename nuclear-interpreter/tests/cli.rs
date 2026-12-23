//! The command `nuc`: how a run ends.

use std::process::Command;

fn nuc(source: &str, name: &str) -> (Option<i32>, String, String) {
    let dir = std::env::temp_dir().join(format!("nuc-cli-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("main.nuc");
    std::fs::write(&file, source).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_nuc")).arg(&file).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    (out.status.code(), String::from_utf8_lossy(&out.stdout).into(), String::from_utf8_lossy(&out.stderr).into())
}

#[test]
fn an_error_nobody_catches_ends_the_run_with_1() {
    let (code, out, err) = nuc("main() void\n  print(\"before\")\n  throw Error(\"broken\")\n", "uncaught");
    assert_eq!((code, out.as_str(), err.trim()), (Some(1), "before\n", "Uncaught error: broken"));
}

#[test]
fn calls_nested_too_deep_are_an_error_the_program_catches() {
    let source =
        "down(n: int) int\n  1 + down(n + 1)\n\nmain() void\n  try\n    down(0)\n  catch e\n    print(e.message)\n";
    assert_eq!(nuc(source, "deep"), (Some(0), "too many nested calls\n".into(), String::new()));
}

#[test]
fn a_file_that_does_not_parse_is_reported_with_its_line_and_code() {
    let (code, out, err) = nuc("main() void\n\tprint(1)\n", "syntax");
    assert_eq!((code, out.as_str()), (Some(2), ""));
    assert!(err.contains("main.nuc:2: N0"), "{err}");
}

#[test]
fn top_level_lines_run_without_a_main() {
    assert_eq!(nuc("total = 2 + 3\nprint(total)\n", "top"), (Some(0), "5\n".into(), String::new()));
}

/// What `nuc` does with a program on its standard input.
fn piped(args: &[&str], source: &str) -> (Option<i32>, String, String) {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_nuc"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(source.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    (out.status.code(), String::from_utf8_lossy(&out.stdout).into(), String::from_utf8_lossy(&out.stderr).into())
}

#[test]
fn a_program_on_the_standard_input_runs() {
    let source = "double(n: int) int = n * 2\nprint(double(21))\n";
    assert_eq!(piped(&["-"], source), (Some(0), "42\n".into(), String::new()));
    // with no file and no terminal, the standard input is the program
    assert_eq!(piped(&[], source), (Some(0), "42\n".into(), String::new()));
    // a byte order mark a shell puts before what it pipes, and its line ends, are not the program's
    assert_eq!(piped(&[], "\u{feff}print(6 * 7)\r\n"), (Some(0), "42\n".into(), String::new()));
    // it uses a file of the folder it was started in
    let dir = std::env::temp_dir().join(format!("nuc-cli-{}-used", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("shapes.nuc"), "area(side: int) int = side * side\n").unwrap();
    let used = Command::new("sh")
        .arg("-c")
        .arg(format!(
            "cd '{}' && printf 'use \"shapes\"\\nprint(area(4))\\n' | '{}' -",
            dir.display(),
            env!("CARGO_BIN_EXE_nuc")
        ))
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(String::from_utf8_lossy(&used.stdout), "16\n", "{}", String::from_utf8_lossy(&used.stderr));
    let (code, _, err) = piped(&["-"], "x = )\n");
    assert_eq!(code, Some(2));
    assert!(err.contains("<stdin>:1: N0"), "{err}");
}
