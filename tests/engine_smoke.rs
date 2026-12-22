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
        indoc! {"
            jobs:
              z-first:
                image: docker.io/library/alpine:3.22
                argv: [echo, z-first]
              a-second:
                needs: [z-first]
                image: docker.io/library/alpine:3.22
                argv: [echo, a-second]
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
