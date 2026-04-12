use assert_cmd::cargo::cargo_bin_cmd;
use predicates::prelude::*;

// ============ Help / Usage tests ============

#[test]
fn test_help() {
    cargo_bin_cmd!("jplatpat-cli")
        .arg("-h")
        .assert()
        .success()
        .stdout(predicate::str::contains("A CLI for fetching patents from J-PlatPat"));
}

#[test]
fn test_fetch_help() {
    cargo_bin_cmd!("jplatpat-cli")
        .args(["fetch", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Patent number"));
}

// ============ Config subcommand tests ============

#[test]
fn test_config_shows_current() {
    let temp_dir = tempfile::tempdir().unwrap();
    cargo_bin_cmd!("jplatpat-cli")
        .env("HOME", temp_dir.path())
        .env("XDG_CONFIG_HOME", temp_dir.path())
        .env("APPDATA", temp_dir.path())
        .env("USERPROFILE", temp_dir.path())
        .args(["config"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Current configuration"));
}

// ============ Invalid usage tests ============

#[test]
fn test_no_subcommand() {
    cargo_bin_cmd!("jplatpat-cli").assert().failure().stderr(predicate::str::contains("Usage"));
}

// ============ CDP specific tests ============

#[test]
fn test_head_flag_exists() {
    cargo_bin_cmd!("jplatpat-cli")
        .args(["fetch", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--head"));
}

// ============ Execution tests (Real network/browser) ============
// Note: These tests depend on a working network and Chrome/Chromium installation.

#[test]
fn test_fetch_execution() {
    cargo_bin_cmd!("jplatpat-cli")
        .args(["fetch", "特許7000001"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"title\""))
        .stdout(predicate::str::contains("\"遊技機\""));
}
