use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::Enum;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// The scaffold for per-space sharing: who may be shared into spaces,
/// and their role there. This grants no app access (see
/// `AppAuthorizedUser` for that); `User` is just a cache of Google
/// profile data for people who have actually signed in.
#[model(table = "authorized_users")]
pub struct AuthorizedUser {
    #[key]
    pub email: String,
    #[default]
    pub role: Role,
    pub added_by: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Admin,
    #[default]
    Member,
}

impl Role {
    pub fn is_admin(&self) -> bool {
        *self == Role::Admin
    }

    pub fn label(&self) -> &'static str {
        match self {
            Role::Admin => "admin",
            Role::Member => "member",
        }
    }

    /// The other role a user can be switched to from the admin UI.
    pub fn other(&self) -> Role {
        match self {
            Role::Admin => Role::Member,
            Role::Member => Role::Admin,
        }
    }
}

#[factory(AuthorizedUser)]
pub struct AuthorizedUserFactory;

impl AuthorizedUserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<AuthorizedUser> {
        create!(AuthorizedUser {
            email: fake.unique().email(),
            role: Role::Member,
            added_by: Some("system".to_owned()),
        })
    }

    pub fn admin(self) -> Self {
        self.state(|user, _| user.role(Role::Admin))
    }

    pub fn with_email(self, email: impl Into<String>) -> Self {
        let email = email.into();
        self.state(move |user, _| user.email(email.clone()))
    }
}
