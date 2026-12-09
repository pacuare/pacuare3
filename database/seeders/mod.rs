use laravel::db::seeder;
use laravel::model::create;

use crate::models::{AuthorizedUser, Role};

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    // The seed migration already grants this admin; keep the seeder
    // idempotent so `db:seed` can be re-run safely.
    let email = "aleks@rutins.com";

    if AuthorizedUser::find(email).await?.is_none() {
        create!(AuthorizedUser {
            email,
            role: Role::Admin,
            added_by: Some("system".to_owned()),
        })
        .await?;
    }

    Ok(())
}
