use std::sync::Mutex;

use app::models::{Space, SpaceStatus, User};
use app::services::data_source::TableExport;
use app::services::docker::provision::{SpaceOwner, destroy_space_with, provision_space_with, update_space_with};
use app::services::docker::{ContainerInfo, CreateContainerOptions, DockerClientLike, space_name_for_user};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// Records every call and answers with canned values, so provisioning can
/// be tested without a Docker daemon.
#[derive(Default)]
struct FakeDocker {
    calls: Mutex<Vec<String>>,
    fail_create: bool,
    existing: Option<ContainerInfo>,
    env_seen: Mutex<Vec<(String, String)>>,
    archive_seen: Mutex<Vec<u8>>,
}

impl FakeDocker {
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl DockerClientLike for FakeDocker {
    async fn ensure_network(&self, name: &str) -> laravel::Result<()> {
        self.calls.lock().unwrap().push(format!("ensure_network:{name}"));
        Ok(())
    }

    async fn create_volume(&self, name: &str) -> laravel::Result<()> {
        self.calls.lock().unwrap().push(format!("create_volume:{name}"));
        Ok(())
    }

    async fn remove_volume(&self, name: &str) -> laravel::Result<()> {
        self.calls.lock().unwrap().push(format!("remove_volume:{name}"));
        Ok(())
    }

    async fn inspect_container(&self, name: &str, _network: &str) -> laravel::Result<Option<ContainerInfo>> {
        self.calls.lock().unwrap().push(format!("inspect:{name}"));
        // The provision flow inspects by container name (before creation)
        // and by id (after start); answer both from the canned info.
        Ok(self.existing.as_ref().map(|info| ContainerInfo {
            id: if name.starts_with("pacuare-") {
                "existing-container".to_owned()
            } else {
                name.to_owned()
            },
            running: info.running,
            ip_address: info.ip_address.clone(),
            mapped_port: info.mapped_port,
        }))
    }

    async fn create_container(&self, name: &str, options: &CreateContainerOptions<'_>) -> laravel::Result<String> {
        self.calls.lock().unwrap().push(format!("create_container:{name}"));
        *self.env_seen.lock().unwrap() = options
            .env
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect();
        if self.fail_create {
            return Err(laravel::Error::msg("image pacuare3-notebook not found"));
        }
        Ok("new-container".to_owned())
    }

    async fn start_container(&self, id: &str) -> laravel::Result<()> {
        self.calls.lock().unwrap().push(format!("start:{id}"));
        Ok(())
    }

    async fn stop_container(&self, id: &str) -> laravel::Result<()> {
        self.calls.lock().unwrap().push(format!("stop:{id}"));
        Ok(())
    }

    async fn remove_container(&self, id: &str) -> laravel::Result<()> {
        self.calls.lock().unwrap().push(format!("remove:{id}"));
        Ok(())
    }

    async fn put_archive(&self, id: &str, _path: &str, tar: &[u8]) -> laravel::Result<()> {
        self.calls.lock().unwrap().push(format!("put_archive:{id}"));
        *self.archive_seen.lock().unwrap() = tar.to_vec();
        Ok(())
    }

    async fn pull_image(&self, image: &str) -> laravel::Result<()> {
        self.calls.lock().unwrap().push(format!("pull:{image}"));
        Ok(())
    }
}

fn export_stub() -> impl FnOnce() -> std::future::Ready<laravel::Result<TableExport>> {
    || {
        std::future::ready(Ok(TableExport {
            columns: vec!["id".to_owned(), "turtle_id".to_owned()],
            rows: vec![vec![Value::from(1), Value::from("P-001")]],
        }))
    }
}

async fn owner() -> laravel::Result<(User, SpaceOwner)> {
    let user = create!(User {
        name: "Space Owner",
        email: "owner@example.com",
        email_verified_at: laravel::now(),
        password: None::<laravel::hash::PasswordHash>,
        provider: Some(laravel::auth::social::Provider::GOOGLE),
        provider_id: "google-owner".to_owned(),
    })
    .await?;
    let owner = SpaceOwner {
        id: user.id,
        email: user.email.clone(),
    };
    Ok((user, owner))
}

#[laravel::test]
async fn provisioning_creates_a_ready_seeded_space(_app: Application) -> laravel::Result<()> {
    let (_user, owner) = owner().await?;
    let docker = FakeDocker {
        existing: Some(ContainerInfo {
            id: "existing-container".to_owned(),
            running: true,
            ip_address: Some("10.0.0.5".to_owned()),
            mapped_port: None,
        }),
        ..Default::default()
    };

    provision_space_with(&owner, &docker, export_stub()).await?;

    let space = Space::first_where(Space::owner_id.eq(owner.id))
        .await?
        .expect("space record exists");
    assert_eq!(space.status, SpaceStatus::Ready);
    assert_eq!(space.container_id.as_deref(), Some("new-container"));
    assert_eq!(space.notebook_url.as_deref(), Some("http://10.0.0.5:8080"));
    let token = space.notebook_token.expect("token stored");
    assert_eq!(token.len(), 128);
    assert_eq!(space.last_error, None);

    let calls = docker.calls();
    let name = space_name_for_user(owner.id, &owner.email);
    assert!(calls.iter().any(|c| c == "ensure_network:pacuare-spaces"), "{calls:?}");
    assert!(calls.iter().any(|c| c == &format!("create_volume:{name}-data")));
    // Pulling is config-driven (`PULL_NOTEBOOK`): locally the image is
    // built by hand, so it is skipped; either way it must match config.
    let pulled = calls.iter().any(|c| c.starts_with("pull:"));
    assert_eq!(pulled, app::services::docker::provision::docker_config().pull_notebook);
    assert!(calls.iter().any(|c| c == "stop:existing-container"));
    assert!(calls.iter().any(|c| c == "remove:existing-container"));
    assert!(calls.iter().any(|c| c == "put_archive:new-container"));
    assert!(calls.iter().any(|c| c == "start:new-container"));

    // The seed archive carries the CSV export and the reseed marker.
    let tar = docker.archive_seen.lock().unwrap();
    let tar_text = String::from_utf8_lossy(&tar);
    assert!(tar_text.contains("pacuare_raw.csv"), "csv in archive");
    assert!(tar_text.contains(".reseed"), "reseed marker in archive");
    assert!(tar_text.contains("P-001"), "exported row in archive");

    Ok(())
}

#[laravel::test]
async fn provisioning_failure_marks_the_space_in_error(_app: Application) -> laravel::Result<()> {
    let (_user, owner) = owner().await?;
    let docker = FakeDocker {
        fail_create: true,
        ..Default::default()
    };

    let result = provision_space_with(&owner, &docker, export_stub()).await;
    assert!(result.is_err(), "provisioning surfaces the failure");

    let space = Space::first_where(Space::owner_id.eq(owner.id))
        .await?
        .expect("space record exists");
    assert_eq!(space.status, SpaceStatus::Error);
    assert!(
        space.last_error.as_deref().unwrap_or_default().contains("not found"),
        "last_error records the cause: {:?}",
        space.last_error
    );

    Ok(())
}

#[laravel::test]
async fn update_recreates_the_container_with_the_same_token(_app: Application) -> laravel::Result<()> {
    let (_user, owner) = owner().await?;
    let name = space_name_for_user(owner.id, &owner.email);

    create!(Space {
        owner_id: owner.id,
        name: &name,
        status: SpaceStatus::Ready,
        container_id: Some("existing-container".to_owned()),
        notebook_url: Some("http://10.0.0.5:8080".to_owned()),
        notebook_token: Some("keep-me".to_owned()),
        last_error: None::<String>,
    })
    .await?;

    let docker = FakeDocker {
        existing: Some(ContainerInfo {
            id: "existing-container".to_owned(),
            running: true,
            ip_address: Some("10.0.0.9".to_owned()),
            mapped_port: None,
        }),
        ..Default::default()
    };

    update_space_with(&owner, &docker).await?;

    let space = Space::first_where(Space::owner_id.eq(owner.id)).await?.unwrap();
    assert_eq!(space.status, SpaceStatus::Ready);
    assert_eq!(space.notebook_token.as_deref(), Some("keep-me"));
    assert_eq!(space.notebook_url.as_deref(), Some("http://10.0.0.9:8080"));

    // Update never re-seeds: no archive upload, same token in env.
    assert!(docker.archive_seen.lock().unwrap().is_empty());
    assert_eq!(
        docker.env_seen.lock().unwrap().clone(),
        vec![("MARIMO_TOKEN".to_owned(), "keep-me".to_owned())]
    );

    Ok(())
}

#[laravel::test]
async fn update_without_a_space_fails(_app: Application) -> laravel::Result<()> {
    let (_user, owner) = owner().await?;
    let docker = FakeDocker::default();

    let result = update_space_with(&owner, &docker).await;
    let error = result.expect_err("update requires an existing space");
    assert!(error.to_string().contains("not been set up"));

    Ok(())
}

#[laravel::test]
async fn destroy_removes_container_and_volume(_app: Application) -> laravel::Result<()> {
    let (_user, owner) = owner().await?;
    let name = space_name_for_user(owner.id, &owner.email);

    create!(Space {
        owner_id: owner.id,
        name: &name,
        status: SpaceStatus::Ready,
        container_id: Some("existing-container".to_owned()),
        notebook_url: Some("http://10.0.0.5:8080".to_owned()),
        notebook_token: Some("tok".to_owned()),
        last_error: None::<String>,
    })
    .await?;

    let docker = FakeDocker {
        existing: Some(ContainerInfo {
            id: "existing-container".to_owned(),
            running: true,
            ip_address: Some("10.0.0.5".to_owned()),
            mapped_port: None,
        }),
        ..Default::default()
    };

    destroy_space_with(&owner, &docker).await?;

    let space = Space::first_where(Space::owner_id.eq(owner.id)).await?.unwrap();
    assert_eq!(space.status, SpaceStatus::Deleted);
    assert_eq!(space.container_id, None);
    assert_eq!(space.notebook_url, None);
    assert_eq!(space.notebook_token, None);

    let calls = docker.calls();
    assert!(
        calls.iter().any(|c| c == &format!("remove_volume:{name}-data")),
        "{calls:?}"
    );

    // Destroying again is a no-op success.
    destroy_space_with(&owner, &docker).await?;

    Ok(())
}

#[laravel::test]
async fn one_space_per_user_is_enforced_by_reuse(_app: Application) -> laravel::Result<()> {
    let (_user, owner) = owner().await?;
    let docker = FakeDocker {
        existing: Some(ContainerInfo {
            id: "existing-container".to_owned(),
            running: true,
            ip_address: Some("10.0.0.5".to_owned()),
            mapped_port: None,
        }),
        ..Default::default()
    };

    provision_space_with(&owner, &docker, export_stub()).await?;
    provision_space_with(&owner, &docker, export_stub()).await?;

    let count = Space::query().filter(Space::owner_id.eq(owner.id)).count().await?;
    assert_eq!(count, 1);

    // The JSON import stays referenced for parity with the spec's fixtures.
    let _ = json!({});

    Ok(())
}
