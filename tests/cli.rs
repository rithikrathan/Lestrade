use std::path::PathBuf;
use std::process::Command;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/spec")
}

fn run_in(dir: PathBuf, args: &[&str]) -> (String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_lestrade"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run lestrade");
    (
        String::from_utf8_lossy(&out.stdout).to_string(),
        out.status.code().unwrap_or(-1),
    )
}

fn run(args: &[&str]) -> (String, i32) {
    run_in(fixture(), args)
}

#[test]
fn sections_and_ordinals() {
    let (out, code) = run(&[]);
    assert_eq!(code, 0);
    assert!(out.contains("1: Question [main.py : line 11]: Does _session_active"));
    assert!(out.contains("2: Question [main.py : line 16]: Why are we silently"));
    assert!(out.contains("3: Question [main.py : line 48]: Looking at this dispatch"));
    assert!(out.contains("1: Instruction [main.py : line 31]: Implement a rate_limiter"));
    assert!(out.contains("2: Changelog [utils.py : line 4]: Deprecated legacy MD5"));
    assert!(out.contains("[implicit:above] (main.py : lines 1-10)"));
    assert!(out.contains("[local:4] (main.py : lines 17-20)"));
    assert!(out.contains("[c12:5] (utils.py : lines 16-20)"));
}

#[test]
fn line_numbers_are_zero_padded() {
    let (out, _) = run(&[]);
    assert!(out.contains("     01 | import time"));
}

#[test]
fn deterministic_across_runs() {
    let (a, _) = run(&[]);
    let (b, _) = run(&[]);
    assert_eq!(a, b);
}

#[test]
fn query_by_type_and_ordinal() {
    let (out, _) = run(&["-q", "q:2"]);
    assert!(out.contains("2: Question [main.py : line 16]:"));
    assert!(!out.contains("main.py : line 11]"));
    assert!(!out.contains("Instruction ["));
}

#[test]
fn query_chunk_bodies() {
    let (out, _) = run(&["-q", "c:44"]);
    assert!(out.contains("Chunk [c44]"));
}

#[test]
fn clean_repo_exits_one() {
    let (_, code) = run(&["-q", "q:99"]);
    assert_eq!(code, 1);
}

#[test]
fn compact_omits_code() {
    let (out, _) = run(&["--compact"]);
    assert!(!out.contains("| import time"));
    assert!(out.contains("1: Question [main.py : line 11]:"));
}

#[test]
fn json_is_valid_and_sorted() {
    let (out, _) = run(&["--json"]);
    let value: serde_json::Value = serde_json::from_str(&out).expect("valid json");
    let items = value["items"].as_array().expect("items array");
    assert!(!items.is_empty());
    let first = &items[0];
    assert_eq!(first["file"], "main.py");
    assert_eq!(first["kind"], "changelog");
}

#[test]
fn single_file_target_bypasses_filters() {
    let (out, _) = run(&["utils.py"]);
    assert!(out.contains("1: Changelog [utils.py : line 4]:"));
    assert!(!out.contains("main.py"));
}

#[test]
fn chunk_reference_without_local_still_gets_implicit_context() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/chunkref");
    let (out, code) = run_in(dir, &[]);
    assert_eq!(code, 0);
    assert!(out.contains("[implicit:above]"));
    assert!(out.contains("[implicit:below]"));
    assert!(out.contains("[c12:3] (only.py : lines 10-12)"));
}

#[test]
fn unknown_extension_files_are_scanned_not_rejected() {
    let tmp = std::env::temp_dir().join("lestrade-unknown-ext-test");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    std::fs::write(tmp.join("notes.zzz"), "  // <q> does this parse?\n").unwrap();
    let (out, code) = run_in(tmp, &[]);
    assert_eq!(code, 0);
    assert!(out.contains("does this parse?"));
}
