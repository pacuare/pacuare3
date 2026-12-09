use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::Enum;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// A user's personal Docker-backed sandbox: one container running marimo,
/// backed by one volume holding its SQLite database and notebook code. Named
/// "space" (rather than e.g. "sandbox") because sharing -- letting more than
/// one user work in the same space -- is the next thing built on top of this.
#[model]
pub struct Space {
    pub id: i64,
    pub owner_id: i64,
    pub name: String,
    #[default]
    pub status: SpaceStatus,
    // The running container backing this space, if any -- looked up again on
    // every provision/update/destroy rather than trusted as always current.
    pub container_id: Option<String>,
    // Address of the space's container on the Docker network, e.g.
    // `http://172.19.0.5:8080` -- what the notebook proxy dials.
    pub notebook_url: Option<String>,
    // marimo's own access token, generated at provision time and passed to
    // the container via env.
    pub notebook_token: Option<String>,
    pub last_error: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SpaceStatus {
    #[default]
    Provisioning,
    Ready,
    Error,
    Deleted,
}

impl SpaceStatus {
    pub fn is_ready(&self) -> bool {
        *self == SpaceStatus::Ready
    }
}

#[factory(Space)]
pub struct SpaceFactory;

impl SpaceFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Space> {
        create!(Space {
            owner_id: fake.number(1..=1_000_000),
            name: format!("pacuare-{}-space", fake.slug()),
            status: SpaceStatus::Provisioning,
        })
    }
}
