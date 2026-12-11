use app::models::{AppAuthorizedUser, AppRole, AuthorizedUser, Role, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn member(email: &str) -> laravel::Result<User> {
    let user = create!(User {
        name: "Test Member",
        email,
        email_verified_at: laravel::now(),
        password: None::<laravel::hash::PasswordHash>,
        provider: Some(laravel::auth::social::Provider::GOOGLE),
        provider_id: format!("google-{email}"),
    })
    .await?;

    create!(AuthorizedUser {
        email,
        role: Role::Member,
        added_by: Some("test".to_owned()),
    })
    .await?;

    // App-level access is separate from the scaffold: test personas also
    // need an app row (as regular users) to reach the dashboard at all.
    create!(AppAuthorizedUser {
        email,
        role: AppRole::User,
        added_by: Some("test".to_owned()),
    })
    .await?;

    Ok(user)
}

async fn admin(email: &str) -> laravel::Result<User> {
    let user = member(email).await?;
    let mut authorized = AuthorizedUser::find(email.to_owned()).await?.unwrap();
    laravel::model::update!(authorized { role: Role::Admin }).await?;
    Ok(user)
}

#[laravel::test]
async fn guests_see_the_sign_in_page(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Home")
        .has("user")
        .equals("user", json!(null));
}

#[laravel::test]
async fn guests_are_redirected_from_settings(app: Application) {
    app.get("/settings").await.assert_redirect_to("/");
}

#[laravel::test]
async fn guests_cannot_drive_notebook_actions(app: Application) {
    app.post("/notebook/provision").await.assert_redirect_to("/");
    app.post("/notebook/reset").await.assert_redirect_to("/");
    app.post("/notebook/update").await.assert_redirect_to("/");
    app.post("/notebook/destroy").await.assert_redirect_to("/");
}

#[laravel::test]
async fn members_see_settings_without_the_admin_section(app: Application) -> laravel::Result<()> {
    let user = member("member@example.com").await?;

    app.get("/settings")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings")
        .equals("authorizedUsers", json!(null))
        .equals("user.email", "member@example.com")
        .equals("user.role", "user");

    Ok(())
}

#[laravel::test]
async fn revoked_users_look_signed_out_everywhere(app: Application) -> laravel::Result<()> {
    // A signed-in guard user with no app_authorized_users row must be
    // treated as signed out: home shows the sign-in page, protected
    // routes bounce.
    let user = create!(User {
        name: "Revoked Person",
        email: "revoked@example.com",
        email_verified_at: laravel::now(),
        password: None::<laravel::hash::PasswordHash>,
        provider: Some(laravel::auth::social::Provider::GOOGLE),
        provider_id: "google-revoked".to_owned(),
    })
    .await?;

    app.get("/")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Home")
        .equals("user", json!(null));

    app.get("/settings").acting_as(&user).await.assert_redirect_to("/");

    Ok(())
}

#[laravel::test]
async fn space_scaffold_membership_alone_grants_no_app_access(app: Application) -> laravel::Result<()> {
    // Even a scaffold admin with no app-level row looks signed out
    // everywhere on the app: the scaffold is for future space sharing,
    // not app access.
    let user = create!(User {
        name: "Scaffold Only",
        email: "scaffold-only@example.com",
        email_verified_at: laravel::now(),
        password: None::<laravel::hash::PasswordHash>,
        provider: Some(laravel::auth::social::Provider::GOOGLE),
        provider_id: "google-scaffold-only".to_owned(),
    })
    .await?;

    create!(AuthorizedUser {
        email: "scaffold-only@example.com",
        role: Role::Admin,
        added_by: Some("test".to_owned()),
    })
    .await?;

    app.get("/")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Home")
        .equals("user", json!(null));

    app.get("/settings").acting_as(&user).await.assert_redirect_to("/");

    Ok(())
}

#[laravel::test]
async fn dev_sign_in_acts_as_the_seeded_admin(app: Application) -> laravel::Result<()> {
    app.post("/auth/dev-login").await.assert_redirect_to("/");

    // The dev login caches a Google-shaped profile row for the dev admin
    // (the seeded authorized admin), stamped with the login time. The
    // test client does not carry cookies between separate calls, so the
    // signed-in rendering itself is covered by the `acting_as` tests.
    let user = User::first_where(User::email.eq("aleks@rutins.com"))
        .await?
        .expect("dev user cached");
    assert!(user.last_login_at.is_some());

    let authorized = AuthorizedUser::find("aleks@rutins.com".to_owned())
        .await?
        .expect("dev admin authorized");
    assert_eq!(authorized.role, Role::Admin);

    let app_authorized = AppAuthorizedUser::find("aleks@rutins.com".to_owned())
        .await?
        .expect("dev app admin authorized");
    assert_eq!(app_authorized.role, AppRole::Admin);

    Ok(())
}

#[laravel::test]
async fn admins_manage_the_authorized_list(app: Application) -> laravel::Result<()> {
    let admin = admin("boss@example.com").await?;

    app.post("/admin/users")
        .acting_as(&admin)
        .form([("email", "New.Person@Example.com"), ("role", "member")])
        .await
        .assert_redirect_to("/settings");

    // Emails are stored lowercased, stamped with who added them.
    let added = AuthorizedUser::find("new.person@example.com".to_owned())
        .await?
        .expect("user was added");
    assert_eq!(added.role, Role::Member);
    assert_eq!(added.added_by.as_deref(), Some("boss@example.com"));

    app.post("/admin/users/new.person%40example.com/role")
        .acting_as(&admin)
        .form([("role", "admin")])
        .await
        .assert_redirect_to("/settings");

    let promoted = AuthorizedUser::find("new.person@example.com".to_owned())
        .await?
        .expect("user still authorized");
    assert_eq!(promoted.role, Role::Admin);

    app.post("/admin/users/new.person%40example.com/remove")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/settings");

    assert!(
        AuthorizedUser::find("new.person@example.com".to_owned())
            .await?
            .is_none(),
        "user was removed"
    );

    Ok(())
}

#[laravel::test]
async fn admins_cannot_remove_or_demote_themselves(app: Application) -> laravel::Result<()> {
    let admin = admin("boss@example.com").await?;

    app.post("/admin/users/boss%40example.com/remove")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/settings");

    app.post("/admin/users/boss%40example.com/role")
        .acting_as(&admin)
        .form([("role", "member")])
        .await
        .assert_redirect_to("/settings");

    let still = AuthorizedUser::find("boss@example.com".to_owned())
        .await?
        .expect("admin still authorized");
    assert_eq!(still.role, Role::Admin);

    Ok(())
}

#[laravel::test]
async fn members_cannot_manage_the_authorized_list(app: Application) -> laravel::Result<()> {
    let member = member("member@example.com").await?;

    app.post("/admin/users")
        .acting_as(&member)
        .form([("email", "someone@example.com"), ("role", "admin")])
        .await
        .assert_forbidden();

    assert!(AuthorizedUser::find("someone@example.com".to_owned()).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn adding_an_user_with_an_invalid_email_shows_an_error(app: Application) -> laravel::Result<()> {
    let admin = admin("boss@example.com").await?;

    app.post("/admin/users")
        .acting_as(&admin)
        .from("/settings")
        .form([("email", "not-an-email"), ("role", "member")])
        .await
        .assert_redirect_back_with_errors(&["email"]);

    Ok(())
}

#[laravel::test]
async fn logout_signs_the_user_out(app: Application) -> laravel::Result<()> {
    let user = member("member@example.com").await?;

    app.post("/auth/logout").acting_as(&user).await.assert_redirect_to("/");

    app.get("/settings").await.assert_redirect_to("/");

    Ok(())
}
