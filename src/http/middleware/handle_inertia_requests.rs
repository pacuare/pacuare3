use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

use crate::models::User;
use crate::services::auth::{dev_auth_enabled, resolve_app_user};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        // Re-verified against `app_authorized_users` on every request, so a
        // revoked user immediately looks signed out.
        let user: Option<User> = request.user().await?;
        let app_user = match &user {
            Some(user) => resolve_app_user(user).await?,
            None => None,
        };

        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            message => request.session().ok().and_then(|session| session.get::<String>("message")),
            sqlResult => request.session().ok().and_then(|session| {
                session
                    .get::<String>("sqlResult")
                    .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok())
            }),
            sqlError => request.session().ok().and_then(|session| session.get::<String>("sqlError")),
            user => app_user,
            devAuth => dev_auth_enabled(),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
