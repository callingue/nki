use std::path::Path;
use std::process::{Command, Output};

fn nki(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_nki"));
    command.current_dir(dir);
    command
}

fn write_pipeline(dir: &Path, file: &str, job: &str) {
    std::fs::write(dir.join(file), format!("jobs:\n  {job}: {{}}\n")).unwrap();
}

fn assert_plan(output: Output, expected: &str) {
    assert!(
        output.status.success(),
        "nki plan failed ({}):\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), expected);
}

fn assert_error(output: Output, expected: &str) {
    assert!(!output.status.success(), "nki unexpectedly succeeded");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(expected), "unexpected error:\n{stderr}");
}

#[test]
fn plan_loads_nki_yml_without_file_flag() {
    let dir = tempfile::tempdir().unwrap();
    write_pipeline(dir.path(), "nki.yml", "from-yml");

    let output = nki(dir.path()).arg("plan").output().unwrap();

    assert_plan(output, "from-yml\n");
}

#[test]
fn plan_rejects_ambiguous_default_files() {
    let dir = tempfile::tempdir().unwrap();
    write_pipeline(dir.path(), "nki.yaml", "from-yaml");
    write_pipeline(dir.path(), "nki.yml", "from-yml");

    let output = nki(dir.path()).arg("plan").output().unwrap();

    assert_error(output, "both nki.yml and nki.yaml exist; use --file");
}

#[test]
fn plan_uses_explicit_file_when_both_defaults_exist() {
    let dir = tempfile::tempdir().unwrap();
    write_pipeline(dir.path(), "nki.yaml", "from-yaml");
    write_pipeline(dir.path(), "nki.yml", "from-yml");

    let output = nki(dir.path())
        .args(["plan", "--file", "nki.yml"])
        .output()
        .unwrap();

    assert_plan(output, "from-yml\n");
}

#[test]
fn plan_reports_missing_default_files() {
    let dir = tempfile::tempdir().unwrap();

    let output = nki(dir.path()).arg("plan").output().unwrap();

    assert_error(output, "neither nki.yml nor nki.yaml was found");
}

#[test]
fn plan_reports_directory_at_default_config_path() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("nki.yaml")).unwrap();

    let output = nki(dir.path()).arg("plan").output().unwrap();

    assert_error(output, "expected a file at nki.yaml");
}

#[test]
fn run_loads_nki_yml_without_file_flag() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("nki.yml"),
        "jobs:\n  from-yml:\n    image: alpine\n    script: []\n",
    )
    .unwrap();

    let output = nki(dir.path())
        .args(["run", "--socket"])
        .arg(dir.path().join("missing.sock"))
        .output()
        .unwrap();

    assert_error(output, "job 'from-yml': script must contain a command");
}
