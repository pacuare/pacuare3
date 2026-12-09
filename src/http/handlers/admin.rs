use laravel::auth::Authenticated;
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::http::handlers::settings;
use crate::models::{AuthorizedUser, Role, User};

// Stacked behind `Authenticate` + `ensure_authorized` + `ensure_admin`.

#[laravel::input]
#[validate(authenticated)]
pub struct AddUser {
    #[validate(required, email)]
    #[transform(lowercase)]
    pub email: String,
    pub role: Role,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SetRole {
    pub role: Role,
}

pub async fn add_user(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<AddUser>,
) -> laravel::Result<Redirect> {
    let email = form.email.to_lowercase();

    match AuthorizedUser::find(email.clone()).await? {
        Some(mut existing) => {
            update!(existing { role: form.role }).await?;
        }
        None => {
            create!(AuthorizedUser {
                email: &email,
                role: form.role,
                added_by: Some(user.email.clone()),
            })
            .await?;
        }
    }

    Ok(redirect!(settings::index).with("message", format!("Added {email} as {}.", form.role.label())))
}

pub async fn set_role(
    Authenticated(user): Authenticated<User>,
    Params(email): Params<String>,
    Valid(form): Valid<SetRole>,
) -> laravel::Result<Redirect> {
    let target_email = email.to_lowercase();

    if target_email == user.email && form.role != Role::Admin {
        return Ok(redirect!(settings::index).with("message", "You cannot remove your own admin role."));
    }

    if let Some(mut target) = AuthorizedUser::find(target_email.clone()).await? {
        update!(target { role: form.role }).await?;
    }

    Ok(redirect!(settings::index).with("message", format!("Updated {target_email} to {}.", form.role.label())))
}

pub async fn remove_user(
    Authenticated(user): Authenticated<User>,
    Params(email): Params<String>,
) -> laravel::Result<Redirect> {
    let target_email = email.to_lowercase();

    if target_email == user.email {
        return Ok(redirect!(settings::index).with("message", "You cannot remove yourself from the authorized list."));
    }

    if let Some(target) = AuthorizedUser::find(target_email.clone()).await? {
        target.delete().await?;
    }

    Ok(redirect!(settings::index).with("message", format!("Removed {target_email}.")))
}
