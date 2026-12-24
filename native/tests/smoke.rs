use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_project() -> std::path::PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("softynscript-test-{}-{unique}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn native_binary_reports_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_ss"))
        .arg("version")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("native 3.0.0"));
}

#[test]
fn cli_checks_runs_compiles_and_executes_bytecode() {
    let root = temp_project();
    let source = root.join("main.ss");
    let bytecode = root.join("main.sbc");
    fs::write(
        &source,
        "fn multiply(a int32, b int32) -> int32 { return a * b; } console.println(multiply(6, 7));",
    )
    .unwrap();

    let cli = env!("CARGO_BIN_EXE_ss");
    let check = Command::new(cli).arg("check").arg(&source).output().unwrap();
    assert!(check.status.success(), "{}", String::from_utf8_lossy(&check.stderr));
    assert!(String::from_utf8_lossy(&check.stdout).contains("Syntax OK"));

    let run = Command::new(cli).arg("run").arg(&source).output().unwrap();
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "42\n");

    let compile = Command::new(cli)
        .arg("compile")
        .arg(&source)
        .arg("-o")
        .arg(&bytecode)
        .output()
        .unwrap();
    assert!(compile.status.success(), "{}", String::from_utf8_lossy(&compile.stderr));
    assert!(bytecode.is_file());

    let execute = Command::new(cli).arg("exec").arg(&bytecode).output().unwrap();
    assert!(execute.status.success(), "{}", String::from_utf8_lossy(&execute.stderr));
    assert_eq!(String::from_utf8_lossy(&execute.stdout), "42\n");

    let _ = fs::remove_dir_all(root);
}

#[test]
fn cli_resolves_project_local_modules() {
    let root = temp_project();
    let libs = root.join("libs");
    fs::create_dir_all(&libs).unwrap();
    fs::write(
        libs.join("greetings.ss"),
        "fn greet(name string) { console.println(\"Hello \" + name); }",
    )
    .unwrap();
    let source = root.join("main.ss");
    fs::write(&source, "use \"greetings\";\\ngreet(\"Softyn\");").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_ss"))
        .arg("run")
        .arg(&source)
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "Hello Softyn\n");

    let _ = fs::remove_dir_all(root);
}
