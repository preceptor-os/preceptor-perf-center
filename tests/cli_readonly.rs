#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

fn templar() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/templar")
}

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_preceptor-perf-center"))
}

fn snapshot(root: &Path) -> BTreeMap<PathBuf, (u64, SystemTime)> {
    let mut out = BTreeMap::new();
    fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, (u64, SystemTime)>) {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).unwrap();
            if meta.is_dir() {
                walk(&path, out);
            } else {
                out.insert(path, (meta.len(), meta.modified().unwrap()));
            }
        }
    }
    walk(root, &mut out);
    out
}

#[test]
fn scan_plan_status_do_not_mutate_templar_fixture() {
    let root = templar();
    let before = snapshot(&root);
    for args in [
        ["scan", "--json"].as_slice(),
        ["plan", "--json"].as_slice(),
        ["status", "--json"].as_slice(),
    ] {
        let output = Command::new(bin())
            .env("PRECEPTOR_PERF_ROOT", &root)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "args={args:?} stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("\"schema_version\": \"1.0.0\""), "{stdout}");
        assert!(stdout.contains("\"read_only\": true"), "{stdout}");
    }
    let after = snapshot(&root);
    assert_eq!(before, after, "read-only verbs mutated the fixture tree");
}

#[test]
fn default_verb_is_scan() {
    let bare = Command::new(bin())
        .env("PRECEPTOR_PERF_ROOT", templar())
        .output()
        .unwrap();
    assert_eq!(
        bare.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&bare.stderr)
    );
    let stdout = String::from_utf8_lossy(&bare.stdout);
    assert!(stdout.contains("preceptor-perf-center scan"), "{stdout}");
}

#[test]
fn apply_and_revert_without_confirm_exit_64() {
    for verb in ["apply", "revert"] {
        let output = Command::new(bin()).arg(verb).output().unwrap();
        assert_eq!(
            output.status.code(),
            Some(64),
            "{verb} stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("--confirm"), "{stderr}");
        assert!(!stderr.to_ascii_lowercase().contains("pkexec started"));
    }
}

#[test]
fn unknown_flag_exits_64() {
    let output = Command::new(bin()).arg("--not-a-flag").output().unwrap();
    assert_eq!(output.status.code(), Some(64));
}
