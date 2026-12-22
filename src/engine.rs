use bollard::{API_DEFAULT_VERSION, Docker};

pub async fn connect(socket: &str) -> Result<Docker, String> {
    let client = Docker::connect_with_unix(socket, 10, API_DEFAULT_VERSION)
        .map_err(|error| format!("cannot configure engine socket '{socket}': {error}"))?;

    let client = client
        .negotiate_version()
        .await
        .map_err(|error| format!("cannot negotiate API version at '{socket}': {error}"))?;

    client
        .ping()
        .await
        .map_err(|error| format!("engine ping failed at '{socket}': {error}"))?;

    Ok(client)
}
