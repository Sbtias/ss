use std::process::Command;
#[test]
fn native_binary_reports_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_ss")).arg("version").output().unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("native 3.0.0"));
}
