use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // A cache of Google profile data for people who have signed in. Not the
    // source of truth for authorization -- see `authorized_users`.
    tx.schema()
        .create("users", |table| {
            table.id();
            table.string("name");
            table.string("email").unique();
            table.timestamp("email_verified_at").nullable();
            table.string("password").nullable();
            table.remember_token();
            table.string("provider").nullable();
            table.string("provider_id").nullable();
            table.string("picture_url").nullable();
            table.timestamp("last_login_at").nullable();
            table.timestamps();

            table.unique(["provider", "provider_id"]);
        })
        .await?;

    tx.schema()
        .create("sessions", |table| {
            table.string("id").primary();
            table.big_integer("user_id").nullable().index();
            table.string("ip_address").length(45).nullable();
            table.text("user_agent").nullable();
            table.long_text("payload");
            table.timestamp("last_activity").index();
        })
        .await
}
