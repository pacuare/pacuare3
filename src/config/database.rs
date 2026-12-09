use laravel::config::database::{ConnectionConfig, Database};
use laravel::config::{self, Env};

#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database::from_env(env);

    // The read-only data database holding the canonical `pacuare_raw` table.
    // This app only reads from it, to seed new notebook spaces.
    let data_url: String = env
        .get("DATA_DATABASE_URL")
        .unwrap_or_else(|| "sqlite://storage/app/pacuare-data.sqlite?mode=rwc".to_owned());

    database.add_connection("data", ConnectionConfig::new(data_url));

    database
}
