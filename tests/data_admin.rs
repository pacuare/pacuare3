use app::models::{AppAuthorizedUser, AppRole, User};
use app::services::data_source::export_pacuare_raw;
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

const ADMIN_HOST: &str = "admin.pacuare.dev";

async fn signed_in(email: &str, role: AppRole) -> laravel::Result<User> {
    let user = create!(User {
        name: "Console User",
        email,
        email_verified_at: laravel::now(),
        password: None::<laravel::hash::PasswordHash>,
        provider: Some(laravel::auth::social::Provider::GOOGLE),
        provider_id: format!("google-{email}"),
    })
    .await?;

    create!(AppAuthorizedUser {
        email,
        role,
        added_by: Some("test".to_owned()),
    })
    .await?;

    Ok(user)
}

/// A signed-in app admin: the `admin` role in `app_authorized_users` is
/// what grants access to the admin dashboard on the admin subdomain.
async fn data_admin() -> laravel::Result<User> {
    signed_in("data-admin@example.com", AppRole::Admin).await
}

async fn insert_turtle(turtle_id: &str) -> laravel::Result<()> {
    db::query!(
        "INSERT INTO pacuare_raw (id, date, year, turtle_id, turtle_species) VALUES ('99', '2026-01-01', 2026, {turtle_id}, 'Chelonia mydas')"
    )
    .insert()
    .await?;
    Ok(())
}

#[laravel::test]
async fn the_console_is_not_served_on_the_main_host(app: Application) -> laravel::Result<()> {
    let user = data_admin().await?;

    app.get("/admin").acting_as(&user).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn guests_are_redirected_from_the_console(app: Application) {
    app.get("/admin")
        .header("host", ADMIN_HOST)
        .await
        .assert_redirect_to("/");
}

#[laravel::test]
async fn any_app_admin_can_access_the_console_on_the_admin_host(app: Application) -> laravel::Result<()> {
    let user = signed_in("boss@example.com", AppRole::Admin).await?;

    app.get("/admin")
        .acting_as(&user)
        .header("host", ADMIN_HOST)
        .await
        .assert_ok()
        .assert_inertia()
        .component("DataAdmin");

    Ok(())
}

#[laravel::test]
async fn regular_users_get_a_404_on_the_console(app: Application) -> laravel::Result<()> {
    let user = signed_in("person@example.com", AppRole::User).await?;

    app.get("/admin")
        .acting_as(&user)
        .header("host", ADMIN_HOST)
        .await
        .assert_not_found();

    app.post("/admin/sql")
        .acting_as(&user)
        .header("host", ADMIN_HOST)
        .form([("sql", "SELECT 1")])
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn admins_manage_app_authorized_users_from_the_console(app: Application) -> laravel::Result<()> {
    let admin = data_admin().await?;

    app.post("/admin/app-users")
        .acting_as(&admin)
        .header("host", ADMIN_HOST)
        .form([("email", "New.Person@Example.com"), ("role", "user")])
        .await
        .assert_redirect();

    // Emails are stored lowercased, stamped with who added them.
    let added = AppAuthorizedUser::find("new.person@example.com".to_owned())
        .await?
        .expect("user was added");
    assert_eq!(added.role, AppRole::User);
    assert_eq!(added.added_by.as_deref(), Some("data-admin@example.com"));

    app.post("/admin/app-users/new.person%40example.com/role")
        .acting_as(&admin)
        .header("host", ADMIN_HOST)
        .form([("role", "admin")])
        .await
        .assert_redirect();

    let promoted = AppAuthorizedUser::find("new.person@example.com".to_owned())
        .await?
        .expect("user still authorized");
    assert_eq!(promoted.role, AppRole::Admin);

    // The console never lets an admin remove or demote themselves...
    app.post("/admin/app-users/data-admin%40example.com/remove")
        .acting_as(&admin)
        .header("host", ADMIN_HOST)
        .await
        .assert_redirect();

    app.post("/admin/app-users/data-admin%40example.com/role")
        .acting_as(&admin)
        .header("host", ADMIN_HOST)
        .form([("role", "user")])
        .await
        .assert_redirect();

    let still = AppAuthorizedUser::find("data-admin@example.com".to_owned())
        .await?
        .expect("admin still authorized");
    assert_eq!(still.role, AppRole::Admin);

    // ...but they can remove other people.
    app.post("/admin/app-users/new.person%40example.com/remove")
        .acting_as(&admin)
        .header("host", ADMIN_HOST)
        .await
        .assert_redirect();

    assert!(
        AppAuthorizedUser::find("new.person@example.com".to_owned())
            .await?
            .is_none(),
        "user was removed"
    );

    // Regular users cannot manage the list (they cannot even see the console).
    let regular = signed_in("person@example.com", AppRole::User).await?;

    app.post("/admin/app-users")
        .acting_as(&regular)
        .header("host", ADMIN_HOST)
        .form([("email", "someone@example.com"), ("role", "admin")])
        .await
        .assert_not_found();

    assert!(
        AppAuthorizedUser::find("someone@example.com".to_owned())
            .await?
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn data_admins_see_the_table_browser(app: Application) -> laravel::Result<()> {
    let user = data_admin().await?;
    insert_turtle("P-TEST").await?;

    app.get("/admin?table=pacuare_raw")
        .acting_as(&user)
        .header("host", ADMIN_HOST)
        .await
        .assert_ok()
        .assert_inertia()
        .component("DataAdmin")
        .equals("selectedTable", "pacuare_raw")
        .equals("rows.0.19", "P-TEST")
        .equals("total", 1);

    Ok(())
}

#[laravel::test]
async fn the_sql_command_line_executes_statements(app: Application) -> laravel::Result<()> {
    let user = data_admin().await?;

    app.post("/admin/sql")
        .acting_as(&user)
        .header("host", ADMIN_HOST)
        .form([(
            "sql",
            "INSERT INTO pacuare_raw (id, date, year, turtle_id) VALUES ('100', '2026-01-02', 2026, 'P-SQL')",
        )])
        .await
        .assert_redirect();

    let count = db::query!("SELECT COUNT(*) FROM pacuare_raw WHERE turtle_id = 'P-SQL'")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(count, 1);

    Ok(())
}

#[laravel::test]
async fn sql_import_runs_a_script(app: Application) -> laravel::Result<()> {
    let user = data_admin().await?;

    app.post("/admin/import")
        .acting_as(&user)
        .header("host", ADMIN_HOST)
        .form([
            (
                "sql",
                "INSERT INTO pacuare_raw (id, date, year, turtle_id) VALUES ('101', '2026-01-03', 2026, 'P-IMP-1');\nINSERT INTO pacuare_raw (id, date, year, turtle_id) VALUES ('102', '2026-01-04', 2026, 'P-IMP-2');",
            ),
        ])
        .await
        .assert_redirect();

    let count = db::query!("SELECT COUNT(*) FROM pacuare_raw WHERE turtle_id LIKE 'P-IMP-%'")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(count, 2);

    Ok(())
}

#[laravel::test]
async fn pacuare_raw_exports_from_the_app_database(_app: Application) -> laravel::Result<()> {
    insert_turtle("P-EXPORT").await?;

    let export = export_pacuare_raw().await?;
    assert!(export.columns.iter().any(|column| column == "turtle_id"));
    assert!(
        export.rows.iter().any(|row| row.iter().any(|cell| cell == "P-EXPORT")),
        "exported rows contain the inserted turtle"
    );

    Ok(())
}
