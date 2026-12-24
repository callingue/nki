use std::process::Command;

use indoc::indoc;

#[test]
fn rejects_a_later_invalid_job_before_connecting() {
    let dir = tempfile::tempdir().unwrap();
    let pipeline = dir.path().join("nki.yaml");
    let missing_socket = dir.path().join("engine.sock");

    std::fs::write(
        &pipeline,
        indoc! {"
            jobs:
              hello:
                image: docker.io/library/alpine:3.22
                script: [echo hello]
              done:
                needs: [hello]
                image: docker.io/library/alpine:3.22
                script: []
            "
        },
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_nki"))
        .args(["run", "--file"])
        .arg(&pipeline)
        .arg("--socket")
        .arg(&missing_socket)
        .output()
        .unwrap();

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("job 'done': script must contain a command"),
        "{stderr}"
    );
}
