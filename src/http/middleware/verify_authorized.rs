use laravel::auth::Auth;
use laravel::axum::response::Redirect;
use laravel::http::{Next, Request, Response, middleware};

use crate::models::AuthorizedUser;
use crate::models::User;
use crate::services::auth::resolve_app_user;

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

/// Named middleware for the space-sharing scaffold's management routes.
/// Stack after `ensure_authorized`: anything but an admin *of the
/// scaffold* (`authorized_users`) is forbidden. This says nothing about
/// app-wide access -- that is `ensure_authorized` / `ensure_data_admin`.
#[middleware]
pub async fn ensure_admin(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let is_admin = match auth.user().await? {
        Some(user) => AuthorizedUser::find(user.email.clone())
            .await?
            .is_some_and(|authorized| authorized.role.is_admin()),
        None => false,
    };

    laravel::abort_unless(is_admin, 403)?;

    Ok(next.run(request).await)
}

/// Named middleware for the admin dashboard on the admin subdomain.
/// Stack after `Authenticate`: only signed-in app admins (the `admin`
/// role in `app_authorized_users`) get through; regular app users -- and
/// everyone else -- see a 404 (the console's existence is not advertised).
#[middleware]
pub async fn ensure_data_admin(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let is_admin = match auth.user().await? {
        Some(user) => resolve_app_user(&user)
            .await?
            .is_some_and(|app_user| app_user.role.is_admin()),
        None => false,
    };

    laravel::abort_unless(is_admin, 404)?;

    Ok(next.run(request).await)
}
