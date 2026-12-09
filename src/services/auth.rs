use serde::Serialize;

use crate::config::pacuare::Pacuare;
use crate::models::{AuthorizedUser, Role, Space, User};

/// The signed-in user, as the views see it: the cached Google profile plus
/// the role from `authorized_users`. Serialized into Inertia props with
/// camelCase field names. The role is resolved fresh on every request, so
/// revoking access or demoting an admin takes effect immediately.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUser {
    pub id: i64,
    pub email: String,
    pub name: String,
    pub picture_url: Option<String>,
    pub role: Role,
}

/// The part of a space the views may see. Deliberately excludes the
/// notebook token and container internals.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceView {
    pub status: crate::models::SpaceStatus,
    pub last_error: Option<String>,
}

impl From<&Space> for SpaceView {
    fn from(space: &Space) -> Self {
        Self {
            status: space.status,
            last_error: space.last_error.clone(),
        }
    }
}

/// One row of the admin authorized-users table.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthorizedUserView {
    pub email: String,
    pub role: Role,
    pub added_by: Option<String>,
}

impl From<&AuthorizedUser> for AuthorizedUserView {
    fn from(user: &AuthorizedUser) -> Self {
        Self {
            email: user.email.clone(),
            role: user.role,
            added_by: user.added_by.clone(),
        }
    }
}

/// Resolves a signed-in guard user into the current `AppUser`, or `None` if
/// their email is no longer on the authorized list. Re-checks
/// `authorized_users` on every call, so removing a user from the allowlist,
/// or demoting an admin, takes effect on their very next request, without
/// needing to touch `users`.
pub async fn resolve_app_user(user: &User) -> laravel::Result<Option<AppUser>> {
    let Some(authorized) = AuthorizedUser::find(user.email.clone()).await? else {
        return Ok(None);
    };

    Ok(Some(AppUser {
        id: user.id,
        email: user.email.clone(),
        name: user.name.clone(),
        picture_url: user.picture_url.clone(),
        role: authorized.role,
    }))
}

/// A user's initials, used by the avatar as a fallback when they have no
/// Google profile picture: the first letters of the first and last words.
pub fn initials(name: &str) -> String {
    let parts: Vec<&str> = name.split_whitespace().collect();
    if parts.is_empty() {
        return "?".to_owned();
    }
    let first = parts[0].chars().next().unwrap_or('?');
    let last = if parts.len() > 1 {
        parts[parts.len() - 1].chars().next().unwrap_or(' ')
    } else {
        ' '
    };
    let mut result = String::with_capacity(2);
    result.push(first);
    if last != ' ' {
        result.push(last);
    }
    result.to_uppercase()
}

/// Whether the local dev sign-in (which acts as `PACUARE_DEV_EMAIL`) is
/// available: only when no Google credentials are configured, and only in
/// local/testing environments (or when `PACUARE_DEV_AUTH=true` explicitly
/// opts in outside production). It never enables in production.
pub fn dev_auth_enabled() -> bool {
    let config = laravel::config();
    let pacuare = config.section::<Pacuare>();
    if pacuare.google_configured() {
        return false;
    }

    let env = config.app.env.as_str();
    if env == "production" {
        return false;
    }

    pacuare.dev_auth.as_deref() == Some("true") || matches!(env, "local" | "testing")
}

/// Emails allowed into the data-admin interface, from the
/// comma-separated `PACUARE_DATA_ADMINS` env var.
pub fn data_admin_emails() -> Vec<String> {
    let config = laravel::config();
    config
        .section::<Pacuare>()
        .data_admins
        .clone()
        .unwrap_or_default()
        .split(',')
        .map(|email| email.trim().to_lowercase())
        .filter(|email| !email.is_empty())
        .collect()
}

/// Whether this email may use the data-admin interface on the admin
/// subdomain. Checked on top of normal sign-in: being an authorized admin
/// is not enough, the email must also be listed in `PACUARE_DATA_ADMINS`.
pub fn is_data_admin(email: &str) -> bool {
    data_admin_emails()
        .iter()
        .any(|allowed| allowed == &email.to_lowercase())
}

/// The email the dev sign-in acts as.
pub fn dev_email() -> String {
    let config = laravel::config();
    config
        .section::<Pacuare>()
        .dev_email
        .clone()
        .filter(|email| !email.trim().is_empty())
        .unwrap_or_else(|| "aleks@rutins.com".to_owned())
}
