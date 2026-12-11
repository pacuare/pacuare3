use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::Enum;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// App-wide access: who may sign in and use the app at all, and whether
/// they may also reach the admin dashboard on the admin subdomain. This
/// list is managed only from that dashboard. It is deliberately separate
/// from `AuthorizedUser`, the scaffold for per-space sharing, which
/// grants no app access.
#[model(table = "app_authorized_users")]
pub struct AppAuthorizedUser {
    #[key]
    pub email: String,
    #[default]
    pub role: AppRole,
    pub added_by: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AppRole {
    #[default]
    User,
    Admin,
}

impl AppRole {
    pub fn is_admin(&self) -> bool {
        *self == AppRole::Admin
    }

    pub fn label(&self) -> &'static str {
        match self {
            AppRole::Admin => "admin",
            AppRole::User => "user",
        }
    }

    /// The other role a user can be switched to from the admin dashboard.
    pub fn other(&self) -> AppRole {
        match self {
            AppRole::Admin => AppRole::User,
            AppRole::User => AppRole::Admin,
        }
    }
}

#[factory(AppAuthorizedUser)]
pub struct AppAuthorizedUserFactory;

impl AppAuthorizedUserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<AppAuthorizedUser> {
        create!(AppAuthorizedUser {
            email: fake.unique().email(),
            role: AppRole::User,
            added_by: Some("system".to_owned()),
        })
    }

    pub fn admin(self) -> Self {
        self.state(|user, _| user.role(AppRole::Admin))
    }

    pub fn with_email(self, email: impl Into<String>) -> Self {
        let email = email.into();
        self.state(move |user, _| user.email(email.clone()))
    }
}
