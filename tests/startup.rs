use std::{fs, process::Command};

#[test]
fn legacy_storage_stops_startup_before_network_initialization() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.json");
    let legacy = br#"{"version":1,"users":[],"backup_logs":[]}"#;
    fs::write(&path, legacy).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_grafana"))
        .current_dir(dir.path())
        .env("ADMIN_PASSWORD", "isolated-test-only")
        .env("GRAFANA_VAULT_PATH", &path)
        .env("GRAFANA_DISABLE_BROWSER", "1")
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.is_empty());
    assert!(String::from_utf8_lossy(&result.stderr).contains("Account storage"));
    assert_eq!(fs::read(path).unwrap(), legacy);
}
