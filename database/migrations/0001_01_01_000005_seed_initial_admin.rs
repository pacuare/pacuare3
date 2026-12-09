use laravel::db::{self, Transaction};

/// Bootstrap admin so the app is usable before anyone can use the admin UI
/// to add authorized users. Additional admins can promote further users
/// from there on.
pub async fn migrate(_tx: &mut Transaction<'_>) -> laravel::Result<()> {
    let email = "aleks@rutins.com";
    let role = "admin";
    let added_by = "system";
    let now = laravel::now();

    let existing = db::query!("SELECT email FROM authorized_users WHERE email = {email}")
        .select_one()
        .await?;

    if existing.is_none() {
        db::query!(
            "INSERT INTO authorized_users (email, role, added_by, created_at, updated_at)
             VALUES ({email}, {role}, {added_by}, {now}, {now})"
        )
        .insert()
        .await?;
    }

    Ok(())
}
