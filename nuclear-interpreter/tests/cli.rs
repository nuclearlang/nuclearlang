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
