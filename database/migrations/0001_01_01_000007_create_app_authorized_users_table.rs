use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // App-wide access list: who may sign in at all, and whether they may
    // also reach the admin dashboard on the admin subdomain. Managed only
    // from that dashboard. Separate from `authorized_users`, the
    // space-sharing scaffold, which grants no app access.
    tx.schema()
        .create("app_authorized_users", |table| {
            table.string("email").primary();
            table.enumeration("role", ["user", "admin"]).default("user");
            table.string("added_by").nullable();
            table.timestamps();
        })
        .await
}
