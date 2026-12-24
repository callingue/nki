use std::collections::BTreeMap;
use std::io::{self, Write};
use std::time::Duration;

use bollard::Docker;
use bollard::container::LogOutput;
use bollard::errors::Error;
use bollard::models::ContainerCreateBody;
use bollard::query_parameters::{
    CreateImageOptionsBuilder, LogsOptionsBuilder, RemoveContainerOptionsBuilder,
    WaitContainerOptionsBuilder,
};
use futures_util::StreamExt;

use crate::{
    config::{JobImage, Pipeline},
    engine, plan,
};

const SCRIPT_LAUNCHER: &str = r#"
for shell in /usr/local/bin/bash /usr/bin/bash /bin/bash /usr/local/bin/sh /usr/bin/sh /bin/sh /busybox/sh; do
    if [ -x "$shell" ]; then
        printf '%s\n' "$1" | "$shell" -e
        exit "$?"
    fi
done
echo 'no supported shell was found in the image' >&2
exit 127
"#;

struct ContainerJob<'a> {
    name: &'a str,
    image: &'a str,
    entrypoint: Option<&'a [String]>,
    script: Option<String>,
    env: Vec<String>,
}

pub async fn run(pipeline: &Pipeline, socket: &str) -> Result<(), String> {
    let jobs = prepare_jobs(pipeline)?;
    let client = engine::connect(socket)
        .await?
        .with_timeout(Duration::from_secs(3600));

    for job in jobs {
        eprintln!("==> {}", job.name);
        run_job(&client, &job)
            .await
            .map_err(|error| format!("job '{}': {error}", job.name))?;
    }

    Ok(())
}

fn prepare_jobs(pipeline: &Pipeline) -> Result<Vec<ContainerJob<'_>>, String> {
    let mut jobs = Vec::new();

    for name in plan::ordered_jobs(pipeline)? {
        let job = &pipeline.jobs[name];

        let (image, entrypoint) = job
            .image
            .as_ref()
            .map(|image| match image {
                JobImage::Name(name) => (name.as_str(), None),
                JobImage::Options(options) => {
                    (options.name.as_str(), options.entrypoint.as_deref())
                }
            })
            .filter(|(name, _)| !name.trim().is_empty())
            .ok_or_else(|| format!("job '{name}': image is required"))?;

        let script = job.script.as_ref().map(|lines| lines.join("\n"));
        if script
            .as_deref()
            .is_some_and(|script| script.trim().is_empty())
        {
            return Err(format!("job '{name}': script must contain a command"));
        }

        let variables: BTreeMap<_, _> = pipeline.variables.iter().chain(&job.variables).collect();
        let mut env = Vec::with_capacity(variables.len());
        for (key, value) in variables {
            if key.is_empty() || key.contains(['=', '\0']) {
                return Err(format!("job '{name}': invalid variable name {key:?}"));
            }
            if value.contains('\0') {
                return Err(format!(
                    "job '{name}': variable {key:?} contains a NUL byte"
                ));
            }
            env.push(format!("{key}={value}"));
        }

        jobs.push(ContainerJob {
            name,
            image,
            entrypoint,
            script,
            env,
        });
    }

    Ok(jobs)
}

async fn run_job(client: &Docker, job: &ContainerJob<'_>) -> Result<(), String> {
    ensure_image(client, job.image).await?;
    let body = container_body(job);

    let id = client
        .create_container(None, body)
        .await
        .map_err(|error| format!("cannot create container: {error}"))?
        .id;

    let result = run_container(client, &id).await;
    let cleanup = RemoveContainerOptionsBuilder::new()
        .force(true)
        .v(true)
        .build();
    let removed = client.remove_container(&id, Some(cleanup)).await;

    match (result, removed) {
        (result, Ok(())) => result,
        (Ok(()), Err(error)) => Err(format!("cannot remove container {id}: {error}")),
        (Err(run), Err(cleanup)) => Err(format!("{run}; cannot remove container {id}: {cleanup}")),
    }
}

fn container_body(job: &ContainerJob<'_>) -> ContainerCreateBody {
    ContainerCreateBody {
        image: Some(job.image.to_owned()),
        env: (!job.env.is_empty()).then(|| job.env.clone()),
        entrypoint: job.entrypoint.map(|entrypoint| entrypoint.to_vec()),
        cmd: job.script.as_ref().map(|script| {
            vec![
                "sh".to_owned(),
                "-c".to_owned(),
                SCRIPT_LAUNCHER.to_owned(),
                "nki-job".to_owned(),
                script.clone(),
            ]
        }),
        ..Default::default()
    }
}

async fn run_container(client: &Docker, id: &str) -> Result<(), String> {
    client
        .start_container(id, None)
        .await
        .map_err(|error| format!("cannot start container: {error}"))?;

    let options = WaitContainerOptionsBuilder::new()
        .condition("not-running")
        .build();
    let wait = client.wait_container(id, Some(options));
    futures_util::pin_mut!(wait);

    let code = match wait.next().await {
        Some(Ok(response)) => response.status_code,
        Some(Err(Error::DockerContainerWaitError { code, .. })) => code,
        Some(Err(error)) => return Err(format!("cannot wait for container: {error}")),
        None => return Err("engine returned no exit status".to_owned()),
    };

    let options = LogsOptionsBuilder::new().stdout(true).stderr(true).build();
    let logs = client.logs(id, Some(options));
    futures_util::pin_mut!(logs);

    while let Some(frame) = logs.next().await {
        let frame = frame.map_err(|error| format!("cannot read container logs: {error}"))?;

        match frame {
            LogOutput::StdErr { message } => io::stderr().write_all(&message),
            other => io::stdout().write_all(other.as_ref()),
        }
        .map_err(|error| format!("cannot print container logs: {error}"))?;
    }

    if code == 0 {
        Ok(())
    } else {
        Err(format!("container exited with code {code}"))
    }
}

async fn ensure_image(client: &Docker, image: &str) -> Result<(), String> {
    match client.inspect_image(image).await {
        Ok(_) => return Ok(()),
        Err(Error::DockerResponseServerError {
            status_code: 404, ..
        }) => {}
        Err(error) => return Err(format!("cannot inspect image '{image}': {error}")),
    }

    eprintln!("Pulling {image}");
    let mut options = CreateImageOptionsBuilder::new().from_image(image);

    let last_component = image.rsplit('/').next().unwrap_or(image);
    if !image.contains('@') && !last_component.contains(':') {
        options = options.tag("latest");
    }

    let mut pull = client.create_image(Some(options.build()), None, None);
    while let Some(event) = pull.next().await {
        event.map_err(|error| format!("cannot pull image '{image}': {error}"))?;
    }

    client
        .inspect_image(image)
        .await
        .map_err(|error| format!("image '{image}' is unavailable after pull: {error}"))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config;

    #[test]
    fn script_replaces_cmd_and_inherits_entrypoint() {
        let pipeline = config::parse("jobs: {job: {image: alpine, script: [echo ready]}}").unwrap();
        let jobs = prepare_jobs(&pipeline).unwrap();
        let body = container_body(&jobs[0]);

        assert!(body.entrypoint.is_none());
        assert_eq!(
            body.cmd.unwrap(),
            ["sh", "-c", SCRIPT_LAUNCHER, "nki-job", "echo ready"]
        );
    }

    #[test]
    fn script_can_explicitly_reset_image_entrypoint() {
        let pipeline = config::parse(
            r#"jobs: {job: {image: {name: alpine, entrypoint: [""]}, script: [echo ready]}}"#,
        )
        .unwrap();
        let jobs = prepare_jobs(&pipeline).unwrap();
        let body = container_body(&jobs[0]);

        assert_eq!(body.entrypoint.unwrap(), [""]);
        assert!(body.cmd.is_some());
    }

    #[test]
    fn leaves_entrypoint_and_cmd_to_the_engine_without_a_script() {
        let pipeline = config::parse("jobs: {job: {image: alpine}}").unwrap();
        let jobs = prepare_jobs(&pipeline).unwrap();
        let body = container_body(&jobs[0]);

        assert!(body.entrypoint.is_none());
        assert!(body.cmd.is_none());
        assert!(body.env.is_none());
    }

    #[test]
    fn job_variables_override_pipeline_defaults_only_for_that_job() {
        let pipeline = config::parse(
            r#"
variables:
  APP_ENV: staging
  COMMON: "a value=with spaces"
jobs:
  override:
    image: alpine
    variables:
      APP_ENV: production
      JOB_ONLY: ""
  plain:
    image: alpine
"#,
        )
        .unwrap();
        let jobs = prepare_jobs(&pipeline).unwrap();

        assert_eq!(
            container_body(&jobs[0]).env.unwrap(),
            [
                "APP_ENV=production",
                "COMMON=a value=with spaces",
                "JOB_ONLY="
            ]
        );
        assert_eq!(
            container_body(&jobs[1]).env.unwrap(),
            ["APP_ENV=staging", "COMMON=a value=with spaces"]
        );
    }

    #[test]
    fn rejects_variable_names_containing_the_environment_separator() {
        let pipeline =
            config::parse("variables: {APP=ENV: staging}\njobs: {check: {image: alpine}}").unwrap();

        let error = prepare_jobs(&pipeline).err().unwrap();

        assert!(error.contains("invalid variable name"), "{error}");
    }
}
