use laravel::auth::Authenticate;
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{admin, auth, data_admin, google, home, notebook, notebook_proxy, settings};
use crate::http::middleware::{ensure_admin, ensure_authorized, ensure_data_admin};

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

    // The admin dashboard lives on its own subdomain (wildcard DNS on
    // Laravel Cloud). Only signed-in app admins can reach it.
    let admin_host = std::env::var("PACUARE_ADMIN_HOST")
        .ok()
        .filter(|host| !host.trim().is_empty())
        .unwrap_or_else(|| "admin.pacuare.dev".to_owned());
    route.domain(admin_host.as_str()).group(|route| {
        route.middleware((Authenticate, ensure_data_admin)).group(|route| {
            route.get("/admin", data_admin::index);
            route.post("/admin/sql", data_admin::run_sql);
            route.post("/admin/import", data_admin::import_sql);
            route.post("/admin/app-users", data_admin::add_app_user);
            route.post("/admin/app-users/{email}/role", data_admin::set_app_user_role);
            route.post("/admin/app-users/{email}/remove", data_admin::remove_app_user);
        });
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
