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
    pub argv: Vec<String>,
}

pub fn parse(input: &str) -> Result<Pipeline, serde_yaml_ng::Error> {
    serde_yaml_ng::from_str(input)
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
    fn reads_container_command() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nki.yaml");

        std::fs::write(
            &path,
            "\
    jobs:
      hello:
        image: alpine:3.22
        argv: [echo, hello from NKI]
    ",
        )
        .unwrap();

        let input = std::fs::read_to_string(&path).unwrap();
        let pipeline = parse(&input).unwrap();
        let job = &pipeline.jobs["hello"];

        assert_eq!(job.image.as_deref(), Some("alpine:3.22"));
        assert_eq!(job.argv, ["echo", "hello from NKI"]);
    }
}
