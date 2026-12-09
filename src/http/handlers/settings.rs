use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{AuthorizedUser, Space, User};
use crate::services::auth::{AuthorizedUserView, SpaceView, resolve_app_user};

/// Stacked behind `Authenticate` + `ensure_authorized`, so the user is
/// always set and still authorized.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let app_user = resolve_app_user(&user).await?.or_abort(404)?;

    let space = Space::first_where(Space::owner_id.eq(user.id))
        .await?
        .map(|space| SpaceView::from(&space));

    let authorized_users = if app_user.role.is_admin() {
        let users = AuthorizedUser::query()
            .order_by(AuthorizedUser::created_at)
            .get()
            .await?;
        Some(users.iter().map(AuthorizedUserView::from).collect::<Vec<_>>())
    } else {
        None
    };

    Ok(inertia::render(
        "Settings",
        props! {
            space,
            authorizedUsers => authorized_users,
        },
    ))
}
