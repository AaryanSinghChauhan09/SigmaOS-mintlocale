use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_locale_file(content: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let path = std::env::temp_dir().join(format!("sigmaos_mintlocale_{nanos}.gen"));
    fs::write(&path, content).expect("write temp locale.gen");
    path
}

#[test]
fn cli_list_prints_enabled_locales() {
    // Arrange
    let file = temp_locale_file("en_US.UTF-8 UTF-8\n# fr_FR.UTF-8 UTF-8\n");
    let bin = env!("CARGO_BIN_EXE_sigmaos_mintlocale");

    // Act
    let out = Command::new(bin)
        .arg("list")
        .arg(&file)
        .output()
        .expect("run cli");
    let _ = fs::remove_file(&file);

    // Assert
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("en_US"));
    assert!(stdout.contains("UTF-8"));
    assert!(!stdout.contains("fr_FR"));
}

#[test]
fn cli_rejects_unknown_option_and_missing_file() {
    // Arrange
    let bin = env!("CARGO_BIN_EXE_sigmaos_mintlocale");

    // Act
    let bad_opt = Command::new(bin)
        .args(["list", "--bogus"])
        .output()
        .expect("run cli");
    let missing_file = Command::new(bin)
        .args(["list", "/nonexistent/sigmaos/locale.gen"])
        .output()
        .expect("run cli");

    // Assert
    assert!(!bad_opt.status.success());
    assert!(!missing_file.status.success());
}
