use laravel::auth::Auth;
use laravel::axum::response::Redirect;
use laravel::http::{Next, Request, Response, middleware};

use crate::models::User;
use crate::services::auth::{is_data_admin, resolve_app_user};

/// Named middleware for routes that need a signed-in, still-authorized
/// user. Stack after `Authenticate`: a guest never reaches this, and a
/// signed-in user whose email is no longer on the authorized list is sent
/// back to the signed-out home page -- revocation takes effect on their
/// very next request.
#[middleware]
pub async fn ensure_authorized(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    match auth.user().await? {
        Some(user) if resolve_app_user(&user).await?.is_some() => Ok(next.run(request).await),
        _ => Ok(Response::new(Redirect::to("/"))),
    }
}

/// Named middleware for admin routes. Stack after `ensure_authorized`:
/// anything but an admin is forbidden.
#[middleware]
pub async fn ensure_admin(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let is_admin = match auth.user().await? {
        Some(user) => resolve_app_user(&user)
            .await?
            .is_some_and(|app_user| app_user.role.is_admin()),
        None => false,
    };

    laravel::abort_unless(is_admin, 403)?;

    Ok(next.run(request).await)
}

/// Named middleware for the data-admin interface on the admin subdomain.
/// Stack after `Authenticate`: only signed-in users whose email is listed
/// in `PACUARE_DATA_ADMINS` get through; everyone else sees a 404 (the
/// console's existence is not advertised).
#[middleware]
pub async fn ensure_data_admin(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let allowed = match auth.user().await? {
        Some(user) => is_data_admin(&user.email),
        None => false,
    };

    laravel::abort_unless(allowed, 404)?;

    Ok(next.run(request).await)
}
