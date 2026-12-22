//! The Redis cache on a real server: `NUC_REDIS` names it (db-check.sh starts one, plain and over TLS). Without
//! it there is no server to ask and the test says so.
#![cfg(not(target_family = "wasm"))]

use std::process::Command;

const TESTS: &str = r#"model Seen
  name: string
  times: int

tests Cache
  @test("a value is kept as JSON and found again; a key nobody set is null")
  keeps() void
    key = "nuc-cache-" + env("RUN")
    expect((~cacheGet(key)) == null)
    ~cacheSet(key, Seen(name = "ana", times = 2))
    found = ~cacheGet(key)
    expect(found["name"] == "ana")
    expect(found["times"] == 2)
    ~cacheSet(key + "-list", [1, 2, 3], seconds = 1)
    expect((~cacheGet(key + "-list")).length == 3)
    delay(1300)
    expect((~cacheGet(key + "-list")) == null)
"#;

#[test]
fn the_cache_keeps_and_forgets() {
    let Ok(url) = std::env::var("NUC_REDIS") else {
        eprintln!("NUC_REDIS is not set: the cache was not checked (db-check.sh does)");
        return;
    };
    let project = std::env::temp_dir().join(format!("nuc-cache-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&project);
    std::fs::create_dir_all(project.join("config")).unwrap();
    std::fs::create_dir_all(project.join("test")).unwrap();
    std::fs::write(project.join("config.nuc"), "synapsis(platform = \"backend\")\napp(name = \"cache\")\n").unwrap();
    let config = format!("appConfig ProjectConfig\n  connections: Connection[] = [Redis(url = \"{url}\")]\n");
    std::fs::write(project.join("config/project_config.nuc"), config).unwrap();
    std::fs::write(project.join("test/cache_test.nuc"), TESTS).unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_nuc"))
        .arg("test")
        .arg(&project)
        .env("RUN", std::process::id().to_string())
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&project);
    let said = format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
    assert!(run.status.success() && said.contains("1 passed, 0 failed"), "{said}");
}
