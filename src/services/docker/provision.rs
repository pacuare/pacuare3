use std::future::Future;

use laravel::model::{create, update};

use crate::config::pacuare::Pacuare;
use crate::models::{Space, SpaceStatus, User};
use crate::services::csv::to_csv;
use crate::services::data_source::{TableExport, export_pacuare_raw};

use super::client::{CreateContainerOptions, DockerClient, DockerClientLike, DockerClientOptions, NOTEBOOK_PORT};
use super::naming::{generate_notebook_token, registry_host_for, space_name_for_user};
use super::tar::{TarEntry, build_tar};

/// Where each space's volume is mounted inside its container.
const DATA_PATH: &str = "/data";

/// Docker-facing settings, read from the `Pacuare` config section with the
/// spec's defaults.
#[derive(Debug, Clone)]
pub struct DockerConfig {
    pub socket_path: String,
    pub api_version: String,
    pub network: String,
    pub notebook_image: String,
    pub pull_notebook: bool,
    pub registry_username: String,
    pub registry_password: String,
    pub registry_server: String,
}

pub fn docker_config() -> DockerConfig {
    let pacuare = laravel::config().section::<Pacuare>().clone();
    DockerConfig {
        socket_path: pacuare
            .docker_socket_path
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "/var/run/docker.sock".to_owned()),
        api_version: pacuare
            .docker_api_version
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "v1.41".to_owned()),
        network: pacuare
            .docker_network
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "pacuare-spaces".to_owned()),
        notebook_image: pacuare
            .notebook_image
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "quay.io/aspr/pacuare3-notebook:latest".to_owned()),
        pull_notebook: pacuare.pull_notebook.as_deref() != Some("false"),
        registry_username: pacuare.docker_registry_username.unwrap_or_default(),
        registry_password: pacuare.docker_registry_password.unwrap_or_default(),
        registry_server: pacuare.docker_registry_server.unwrap_or_default(),
    }
}

/// Builds the base64 `X-Registry-Auth` header Docker expects from plain
/// username/password config, or `None` when none is configured (a public
/// image needs none).
fn build_registry_auth(config: &DockerConfig) -> Option<String> {
    if config.registry_username.is_empty() || config.registry_password.is_empty() {
        return None;
    }
    let server = if !config.registry_server.is_empty() {
        config.registry_server.clone()
    } else {
        registry_host_for(&config.notebook_image).unwrap_or_default()
    };
    let json = serde_json::json!({
        "username": config.registry_username,
        "password": config.registry_password,
        "serveraddress": server,
    })
    .to_string();
    Some(base64_encode(json.as_bytes()))
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        encoded.push(TABLE[(triple >> 18) as usize & 63] as char);
        encoded.push(TABLE[(triple >> 12) as usize & 63] as char);
        encoded.push(if chunk.len() > 1 {
            TABLE[(triple >> 6) as usize & 63] as char
        } else {
            '='
        });
        encoded.push(if chunk.len() > 2 {
            TABLE[triple as usize & 63] as char
        } else {
            '='
        });
    }
    encoded
}

pub fn default_docker() -> DockerClient {
    let config = docker_config();
    DockerClient::new(DockerClientOptions {
        socket_path: config.socket_path.clone(),
        api_version: config.api_version.clone(),
        registry_auth: build_registry_auth(&config),
    })
}

/// Only what provisioning needs from a user -- deliberately not the full
/// signed-in user shape, so this stays decoupled from the auth identity type.
#[derive(Debug, Clone)]
pub struct SpaceOwner {
    pub id: i64,
    pub email: String,
}

impl From<&User> for SpaceOwner {
    fn from(user: &User) -> Self {
        Self {
            id: user.id,
            email: user.email.clone(),
        }
    }
}

fn volume_name_for(space_name: &str) -> String {
    format!("{space_name}-data")
}

async fn find_or_create_record(owner: &SpaceOwner, name: &str) -> laravel::Result<Space> {
    if let Some(mut existing) = Space::first_where(Space::owner_id.eq(owner.id)).await? {
        update!(existing {
            status: SpaceStatus::Provisioning,
            last_error: None::<String>,
        })
        .await?;
        return Ok(existing);
    }

    create!(Space {
        owner_id: owner.id,
        name,
        status: SpaceStatus::Provisioning,
        container_id: None::<String>,
        notebook_url: None::<String>,
        notebook_token: None::<String>,
        last_error: None::<String>,
    })
    .await
}

/// Removes any existing container by this name so a fresh one can take its
/// place. Never touches the volume.
async fn clear_container<D: DockerClientLike>(docker: &D, config: &DockerConfig, name: &str) -> laravel::Result<()> {
    let Some(existing) = docker.inspect_container(name, &config.network).await? else {
        return Ok(());
    };
    docker.stop_container(&existing.id).await?;
    docker.remove_container(&existing.id).await
}

/// Creates and starts a space's container, optionally seeding its volume
/// with a fresh `pacuare_raw` export first.
async fn create_and_start<D: DockerClientLike>(
    docker: &D,
    config: &DockerConfig,
    name: &str,
    token: &str,
    seed_csv: Option<&str>,
) -> laravel::Result<(String, String)> {
    let env = [("MARIMO_TOKEN", token)];
    let options = CreateContainerOptions {
        image: &config.notebook_image,
        volume_name: &volume_name_for(name),
        volume_mount_path: DATA_PATH,
        network: &config.network,
        env: &env,
    };
    let id = docker.create_container(name, &options).await?;

    if let Some(csv) = seed_csv {
        // The `.reseed` marker tells the container's entrypoint to rebuild
        // `pacuare.db` from this CSV even though one may already exist on
        // the volume from a previous container -- notebook.py is left alone
        // either way, since it isn't part of this archive.
        let tar = build_tar(&[
            TarEntry {
                path: "pacuare_raw.csv",
                content: csv,
            },
            TarEntry {
                path: ".reseed",
                content: "",
            },
        ])?;
        docker.put_archive(&id, DATA_PATH, &tar).await?;
    }

    docker.start_container(&id).await?;
    let info = docker.inspect_container(&id, &config.network).await?;
    let Some(url) = info.and_then(|info| {
        info.mapped_port
            .map(|port| format!("http://127.0.0.1:{port}"))
            .or_else(|| info.ip_address.map(|ip| format!("http://{ip}:{NOTEBOOK_PORT}")))
    }) else {
        return Err(laravel::Error::msg(format!(
            "Space container for {name} has no address on {}",
            config.network
        )));
    };
    Ok((id, url))
}

/// Creates (or fully recreates) the space for a user: a container running
/// marimo, backed by a volume seeded with a fresh copy of `pacuare_raw`.
/// Idempotent, so this also powers the "Reset" action.
pub async fn provision_space_with<D, F, Fut>(owner: &SpaceOwner, docker: &D, export: F) -> laravel::Result<()>
where
    D: DockerClientLike,
    F: FnOnce() -> Fut,
    Fut: Future<Output = laravel::Result<TableExport>>,
{
    let config = docker_config();
    let name = space_name_for_user(owner.id, &owner.email);
    let mut record = find_or_create_record(owner, &name).await?;

    let result = async {
        docker.ensure_network(&config.network).await?;
        docker.create_volume(&volume_name_for(&name)).await?;
        if config.pull_notebook {
            docker.pull_image(&config.notebook_image).await?;
        }
        clear_container(docker, &config, &name).await?;

        let TableExport { columns, rows } = export().await?;
        let csv = to_csv(&columns, &rows);
        let notebook_token = generate_notebook_token().await?;

        let (id, url) = create_and_start(docker, &config, &name, &notebook_token, Some(&csv)).await?;
        Ok::<_, laravel::Error>((id, url, notebook_token))
    }
    .await;

    match result {
        Ok((id, url, token)) => {
            update!(record {
                status: SpaceStatus::Ready,
                container_id: Some(id),
                notebook_url: Some(url),
                notebook_token: Some(token),
                last_error: None::<String>,
            })
            .await?;
            Ok(())
        }
        Err(error) => {
            update!(record {
                status: SpaceStatus::Error,
                last_error: Some(error.to_string()),
            })
            .await?;
            Err(error)
        }
    }
}

/// Re-pulls the space's image and recreates its container from it, keeping
/// the same volume, token, and data -- what the settings page's "Update"
/// button calls to pick up a newer marimo/system without disturbing the
/// user's notebook or database.
pub async fn update_space_with<D: DockerClientLike>(owner: &SpaceOwner, docker: &D) -> laravel::Result<()> {
    let config = docker_config();
    let name = space_name_for_user(owner.id, &owner.email);
    let Some(mut record) = Space::first_where(Space::owner_id.eq(owner.id)).await? else {
        return Err(laravel::Error::msg("This space has not been set up yet."));
    };
    let Some(token) = record.notebook_token.clone() else {
        return Err(laravel::Error::msg("This space has not been set up yet."));
    };

    let result = async {
        docker.pull_image(&config.notebook_image).await?;
        clear_container(docker, &config, &name).await?;
        create_and_start(docker, &config, &name, &token, None).await
    }
    .await;

    match result {
        Ok((id, url)) => {
            update!(record {
                status: SpaceStatus::Ready,
                container_id: Some(id),
                notebook_url: Some(url),
                last_error: None::<String>,
            })
            .await?;
            Ok(())
        }
        Err(error) => {
            update!(record {
                status: SpaceStatus::Error,
                last_error: Some(error.to_string()),
            })
            .await?;
            Err(error)
        }
    }
}

pub async fn destroy_space_with<D: DockerClientLike>(owner: &SpaceOwner, docker: &D) -> laravel::Result<()> {
    let config = docker_config();
    let name = space_name_for_user(owner.id, &owner.email);
    let Some(mut record) = Space::first_where(Space::owner_id.eq(owner.id)).await? else {
        return Ok(());
    };

    clear_container(docker, &config, &name).await?;
    docker.remove_volume(&volume_name_for(&name)).await?;

    update!(record {
        status: SpaceStatus::Deleted,
        container_id: None::<String>,
        notebook_url: None::<String>,
        notebook_token: None::<String>,
    })
    .await?;
    Ok(())
}

/// Provisions a space with the real Docker daemon and data database.
pub async fn provision_user_space(owner: &SpaceOwner) -> laravel::Result<()> {
    let docker = default_docker();
    provision_space_with(owner, &docker, export_pacuare_raw).await
}

/// Updates a space with the real Docker daemon.
pub async fn update_user_space(owner: &SpaceOwner) -> laravel::Result<()> {
    let docker = default_docker();
    update_space_with(owner, &docker).await
}

/// Deletes a space with the real Docker daemon.
pub async fn destroy_user_space(owner: &SpaceOwner) -> laravel::Result<()> {
    let docker = default_docker();
    destroy_space_with(owner, &docker).await
}
