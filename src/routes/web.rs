use laravel::auth::Authenticate;
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{admin, auth, google, home, notebook, notebook_proxy, settings};
use crate::http::middleware::{ensure_admin, ensure_authorized};

pub fn routes(route: &mut Router) {
    route.get("/", home::index);

    route.get("/auth/{provider}/redirect", google::redirect);
    route.get("/auth/{provider}/callback", google::callback);
    route.post("/auth/logout", auth::logout);
    route.post("/auth/dev-login", auth::dev_login);

    route.middleware((Authenticate, ensure_authorized)).group(|route| {
        route.prefix("/notebook").group(|route| {
            route.post("/provision", notebook::provision);
            route.post("/reset", notebook::reset);
            route.post("/update", notebook::update);
            route.post("/destroy", notebook::destroy);
        });

        route.get("/settings", settings::index);

        route.prefix("/admin").middleware(ensure_admin).group(|route| {
            route.post("/users", admin::add_user);
            route.post("/users/{email}/role", admin::set_role);
            route.post("/users/{email}/remove", admin::remove_user);
        });
    });

    // The embedded marimo iframe (`/notebook/app/*`): proxied to the user's
    // own space container. Deliberately outside CSRF protection -- marimo's
    // own requests carry the space Bearer token (injected server-side), not
    // a Laravel token. Auth is resolved from the session inside the handler.
    route
        .prefix("/notebook/app")
        .without_middleware::<PreventRequestForgery>()
        .group(|route| {
            for_route(route);
        });

    route.fallback(async || laravel::abort(404));
}

fn for_route(route: &mut Router) {
    route.get("", notebook_proxy::handle);
    route.get("/{*rest}", notebook_proxy::handle);
    route.post("", notebook_proxy::handle);
    route.post("/{*rest}", notebook_proxy::handle);
    route.put("", notebook_proxy::handle);
    route.put("/{*rest}", notebook_proxy::handle);
    route.patch("", notebook_proxy::handle);
    route.patch("/{*rest}", notebook_proxy::handle);
    route.delete("", notebook_proxy::handle);
    route.delete("/{*rest}", notebook_proxy::handle);
}
