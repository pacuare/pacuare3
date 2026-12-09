use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::http::handlers::{home, settings};
use crate::models::User;
use crate::services::docker::{SpaceOwner, destroy_user_space, provision_user_space, update_user_space};

// Routes here are stacked behind `Authenticate` + `ensure_authorized`, so
// the user is always set and still authorized. Provisioning is synchronous,
// like the spec: the container is created and seeded before the redirect.

pub async fn provision(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let owner = SpaceOwner::from(&user);

    match provision_user_space(&owner).await {
        Ok(()) => Ok(redirect!(home::index).with("message", "Your notebook is ready.")),
        Err(error) => {
            tracing::error!(error = %error, email = %user.email, "failed to set up notebook");
            Ok(redirect!(home::index).with("message", format!("Failed to set up your notebook: {error}")))
        }
    }
}

pub async fn reset(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let owner = SpaceOwner::from(&user);

    match provision_user_space(&owner).await {
        Ok(()) => {
            Ok(redirect!(settings::index)
                .with("message", "Your notebook has been reset with a fresh copy of the data."))
        }
        Err(error) => Ok(redirect!(settings::index).with("message", format!("Failed to reset your notebook: {error}"))),
    }
}

pub async fn update(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let owner = SpaceOwner::from(&user);

    match update_user_space(&owner).await {
        Ok(()) => {
            Ok(redirect!(settings::index).with("message", "Your notebook has been updated to the latest version."))
        }
        Err(error) => {
            Ok(redirect!(settings::index).with("message", format!("Failed to update your notebook: {error}")))
        }
    }
}

pub async fn destroy(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let owner = SpaceOwner::from(&user);
    destroy_user_space(&owner).await?;

    Ok(redirect!(settings::index).with("message", "Your notebook has been deleted."))
}
