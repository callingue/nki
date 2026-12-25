use std::{env, process::Command};

use indoc::indoc;

#[test]
#[ignore]
fn engine_smoke() {
    let nki_container_socket = env::var("NKI_CONTAINER_SOCKET")
        .expect("set NKI_CONTAINER_SOCKET to the Docker or Podman socket path");

    let dir = tempfile::tempdir().unwrap();
    let pipeline = dir.path().join("nki.yaml");

    std::fs::write(
        &pipeline,
        indoc! {r#"
            variables:
              NKI_SMOKE_MARKER: z-first
              NKI_SMOKE_SHARED: "a value=with spaces"
            jobs:
              z-first:
                image: docker.io/library/alpine:3.22
                script: |
                  export NKI_EXPORTED_MARKER="$NKI_SMOKE_MARKER"
                  if test -n "$NKI_EXPORTED_MARKER"; then
                    echo "$NKI_EXPORTED_MARKER"
                  fi
              a-second:
                needs: [z-first]
                image: docker.io/library/alpine:3.22
                variables:
                  NKI_SMOKE_MARKER: a-second
                script:
                  - test "$NKI_SMOKE_SHARED" = "a value=with spaces"
                  - echo "$NKI_SMOKE_MARKER"
        "#},
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_nki"))
        .args(["run", "--file"])
        .arg(&pipeline)
        .arg("--socket")
        .arg(&nki_container_socket)
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "nki run failed ({}):\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);

    let first = stdout
        .lines()
        .position(|line| line == "z-first")
        .expect("z-first marker is missing from stdout");
    let second = stdout
        .lines()
        .position(|line| line == "a-second")
        .expect("a-second marker is missing from stdout");

    assert!(
        first < second,
        "expected z-first before a-second, got:\n{stdout}"
    );
}

#[test]
#[ignore]
fn skips_dependent_job_when_container_fails() {
    let nki_container_socket = env::var("NKI_CONTAINER_SOCKET")
        .expect("set NKI_CONTAINER_SOCKET to the Docker or Podman socket path");

    let dir = tempfile::tempdir().unwrap();
    let pipeline = dir.path().join("nki.yaml");

    std::fs::write(
        &pipeline,
        indoc! {"
            jobs:
              z-fail:
                image: docker.io/library/alpine:3.22
                script:
                  - 'echo first-task-failed >&2'
                  - 'false'
                  - echo same-job-continued
              a-after:
                needs: [z-fail]
                image: docker.io/library/alpine:3.22
                script: [echo dependent-task-run]
        "},
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_nki"))
        .args(["run", "--file"])
        .arg(&pipeline)
        .arg("--socket")
        .arg(&nki_container_socket)
        .output()
        .unwrap();

    assert!(
        !output.status.success(),
        "nki run succeeded ({}):\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );

    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        stderr.contains("job 'z-fail': container exited with code 1"),
        "expected z-fail to exit with code 1, got:\n{stderr}"
    );

    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(
        !stdout.lines().any(|line| line == "same-job-continued"),
        "z-fail continued after a failed command:\n{stdout}"
    );

    assert!(
        !stdout.lines().any(|line| line == "dependent-task-run"),
        "a-after produced output:\n{stdout}"
    );

    assert!(
        !stderr.lines().any(|line| line == "==> a-after"),
        "nki announced a-after despite the failed dependency:\n{stderr}"
    );
}
