use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pipeline {
    pub jobs: BTreeMap<String, Job>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Job {
    #[serde(default)]
    pub needs: Vec<String>,
    pub image: Option<String>,
    #[serde(default)]
    pub script: Vec<String>,
    #[serde(default, rename = "argv", deserialize_with = "reject_argv")]
    _legacy_argv: (),
}

pub fn parse(input: &str) -> Result<Pipeline, serde_yaml_ng::Error> {
    serde_yaml_ng::from_str(input)
}

fn reject_argv<'de, D: serde::Deserializer<'de>>(_value: D) -> Result<(), D::Error> {
    Err(serde::de::Error::custom(
        "replace `argv` with `script`, a list of shell commands",
    ))
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn reads_job_dependencies() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nki.yaml");

        std::fs::write(
            &path,
            "\
    jobs:
      lint: {}
      test: {}
      build:
        needs: [lint, test]
    ",
        )
        .unwrap();

        let input = std::fs::read_to_string(&path).unwrap();
        let pipeline = parse(&input).unwrap();

        assert!(pipeline.jobs["lint"].needs.is_empty());
        assert_eq!(pipeline.jobs["build"].needs, ["lint", "test"]);
    }

    #[test]
    fn rejects_unknown_job_fields() {
        assert!(parse("jobs: {build: {need: [test]}}").is_err());
    }

    #[test]
    fn rejects_legacy_argv_with_migration_hint() {
        let error = parse("jobs: {hello: {argv: [echo, hello]}}").unwrap_err();

        assert!(
            error.to_string().contains("replace `argv` with `script`"),
            "{error}"
        );
    }

    #[test]
    fn reads_container_script() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nki.yaml");

        std::fs::write(
            &path,
            "\
    jobs:
      hello:
        image: alpine:3.22
        script: [echo hello from NKI, echo done]
    ",
        )
        .unwrap();

        let input = std::fs::read_to_string(&path).unwrap();
        let pipeline = parse(&input).unwrap();
        let job = &pipeline.jobs["hello"];

        assert_eq!(job.image.as_deref(), Some("alpine:3.22"));
        assert_eq!(job.script, ["echo hello from NKI", "echo done"]);
    }
}
