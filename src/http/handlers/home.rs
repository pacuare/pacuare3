use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{Space, User};
use crate::services::auth::{SpaceView, resolve_app_user};

#[laravel::query]
pub struct HomeQuery {
    pub error: Option<String>,
}

/// The signed-out page and the signed-in notebook home, in one: signed-out
/// visitors (including users whose access has been revoked) see the sign-in
/// card; signed-in users see their notebook state.
#[laravel::auth::page(login)]
pub async fn index(auth: Auth<User>, Query(query): Query<HomeQuery>) -> laravel::Result<Page> {
    let app_user = match auth.user().await? {
        Some(user) => resolve_app_user(&user).await?,
        None => None,
    };

    let space = match &app_user {
        Some(user) => Space::first_where(Space::owner_id.eq(user.id))
            .await?
            .map(|space| SpaceView::from(&space)),
        None => None,
    };

    Ok(inertia::render(
        "Home",
        props! {
            space,
            error => query.error,
        },
    ))
}
