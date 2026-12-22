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

use crate::{config::Pipeline, engine, plan};

struct ContainerJob<'a> {
    name: &'a str,
    image: &'a str,
    program: &'a str,
    args: &'a [String],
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

        let image = job
            .image
            .as_deref()
            .filter(|image| !image.trim().is_empty())
            .ok_or_else(|| format!("job '{name}': image is required"))?;

        let (program, args) = job
            .argv
            .split_first()
            .filter(|(program, _)| !program.trim().is_empty())
            .ok_or_else(|| format!("job '{name}': argv must start with a command"))?;

        jobs.push(ContainerJob {
            name,
            image,
            program,
            args,
        });
    }

    Ok(jobs)
}

async fn run_job(client: &Docker, job: &ContainerJob<'_>) -> Result<(), String> {
    ensure_image(client, job.image).await?;

    let body = ContainerCreateBody {
        image: Some(job.image.to_owned()),
        entrypoint: Some(vec![job.program.to_owned()]),
        cmd: Some(job.args.to_vec()),
        ..Default::default()
    };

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
