use laravel::db::{self, Transaction};

/// Bootstrap app admin so the admin dashboard is reachable before anyone
/// has been added to `app_authorized_users` from it.
pub async fn migrate(_tx: &mut Transaction<'_>) -> laravel::Result<()> {
    let email = "aleks@rutins.com";
    let role = "admin";
    let added_by = "system";
    let now = laravel::now();

    let existing = db::query!("SELECT email FROM app_authorized_users WHERE email = {email}")
        .select_one()
        .await?;

    if existing.is_none() {
        db::query!(
            "INSERT INTO app_authorized_users (email, role, added_by, created_at, updated_at)
             VALUES ({email}, {role}, {added_by}, {now}, {now})"
        )
        .insert()
        .await?;
    }

    Ok(())
}
