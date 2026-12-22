use std::{env, process::Command};

use indoc::indoc;

#[test]
#[ignore]
fn engine_smoke() {
    let nki_container_socket = match env::var("NKI_CONTAINER_SOCKET") {
        Ok(path) => path,
        Err(err) => {
            eprintln!(
                "error: {err}. setup varialbe NKI_CONTAINER_SOCKET using command 'export NKI_CONTAINER_SOCKET=/your/socket/path'"
            );
            std::process::exit(1);
        }
    };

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
        .output()
        .unwrap();

    assert!(output.status.success());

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
