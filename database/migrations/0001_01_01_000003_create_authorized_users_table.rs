use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The allowlist of who may sign in, and their role. This is the single
    // source of truth for authorization.
    tx.schema()
        .create("authorized_users", |table| {
            table.string("email").primary();
            table
                .enumeration("role", ["admin", "member"])
                .default("member");
            table.string("added_by").nullable();
            table.timestamps();
        })
        .await
}
