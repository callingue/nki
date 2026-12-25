use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pipeline {
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
    pub jobs: BTreeMap<String, Job>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Job {
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
    #[serde(default)]
    pub needs: Vec<String>,
    pub image: Option<JobImage>,
    #[serde(default, deserialize_with = "deserialize_script")]
    pub script: Option<Vec<String>>,
    #[serde(default, rename = "argv", deserialize_with = "reject_argv")]
    _legacy_argv: (),
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum JobImage {
    Name(String),
    Options(JobImageOptions),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobImageOptions {
    pub name: String,
    pub entrypoint: Option<Vec<String>>,
}

pub fn parse(input: &str) -> Result<Pipeline, serde_yaml_ng::Error> {
    serde_yaml_ng::from_str(input)
}

fn deserialize_script<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Vec<String>>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Script {
        Inline(String),
        Commands(Vec<String>),
    }

    Ok(
        Option::<Script>::deserialize(deserializer)?.map(|script| match script {
            Script::Inline(text) => vec![text],
            Script::Commands(commands) => commands,
        }),
    )
}

fn reject_argv<'de, D: serde::Deserializer<'de>>(_value: D) -> Result<(), D::Error> {
    Err(serde::de::Error::custom(
        "replace `argv` with `script`, a list of shell commands",
    ))
}

#[cfg(test)]
mod tests {
    use super::{JobImage, parse};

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
        assert!(pipeline.jobs["lint"].script.is_none());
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
    fn reads_image_entrypoint_override() {
        let pipeline =
            parse(r#"jobs: {hello: {image: {name: alpine:3.22, entrypoint: [""]}}}"#).unwrap();
        let image = pipeline.jobs["hello"].image.as_ref().unwrap();
        let JobImage::Options(image) = image else {
            panic!("expected image options");
        };

        assert_eq!(image.name, "alpine:3.22");
        assert_eq!(image.entrypoint.as_deref().unwrap(), [""]);
    }

    #[test]
    fn reads_multiline_script_with_indentation() {
        let pipeline = parse(indoc::indoc! {r#"
            jobs:
              check:
                script: |
                  for service in api worker; do
                    echo "$service"
                  done
        "#})
        .unwrap();

        assert_eq!(
            pipeline.jobs["check"].script.as_deref().unwrap(),
            ["for service in api worker; do\n  echo \"$service\"\ndone\n"]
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

        assert!(matches!(
            job.image.as_ref(),
            Some(JobImage::Name(name)) if name.as_str() == "alpine:3.22"
        ));
        assert_eq!(
            job.script.as_deref().unwrap(),
            ["echo hello from NKI", "echo done"]
        );
    }
}
