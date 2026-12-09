use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // A user's personal Docker-backed sandbox: one container running marimo,
    // backed by one volume holding its SQLite database and notebook code.
    tx.schema()
        .create("spaces", |table| {
            table.id();
            table
                .foreign_id("owner_id")
                .references("users")
                .cascade_on_delete();
            table.string("name").unique();
            table
                .enumeration("status", ["provisioning", "ready", "error", "deleted"])
                .default("provisioning");
            // The running container backing this space, if any.
            table.string("container_id").nullable();
            // Address of the space's container on the Docker network, e.g.
            // `http://172.19.0.5:8080` -- what the notebook proxy dials.
            table.string("notebook_url").nullable();
            // marimo's own access token, generated at provision time and
            // passed to the container via env.
            table.string("notebook_token").nullable();
            table.text("last_error").nullable();
            table.timestamps();

            table.unique("owner_id");
        })
        .await
}
