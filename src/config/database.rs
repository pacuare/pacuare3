use laravel::config::database::{ConnectionConfig, Database};
use laravel::config::{self, Env};

#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database::from_env(env);

    // `from_env` only registers the default connection when DATABASE_URL
    // is set. Some environments (Laravel Cloud included) provide the
    // database through discrete DB_HOST/DB_PORT/... variables instead, or
    // name the connection differently (e.g. `pgsql`), which leaves the
    // framework default (`postgres`) undefined and every query failing
    // with "database connection `postgres` isn't defined". Always define
    // the default connection, and alias it as `postgres` when missing.
    let default_name = database.default.clone();

    if !database.connections.contains_key(&default_name) {
        let url = discrete_postgres_url(env).unwrap_or_else(|| fallback_url(&default_name));
        database.add_connection(default_name.clone(), ConnectionConfig::new(url));
    }

    if !database.connections.contains_key("postgres")
        && let Some(config) = database.connections.get(&default_name).cloned()
    {
        database.add_connection("postgres", config);
    }

    database
}

/// Builds a Postgres URL from discrete DB_HOST/DB_PORT/DB_DATABASE/
/// DB_USERNAME/DB_PASSWORD variables when present.
fn discrete_postgres_url(env: &Env) -> Option<String> {
    let host = env.get::<String>("DB_HOST")?;
    let port = env.get::<String>("DB_PORT").unwrap_or_else(|| "5432".to_owned());
    let database = env.get::<String>("DB_DATABASE").unwrap_or_else(|| "laravel".to_owned());
    let username = env
        .get::<String>("DB_USERNAME")
        .unwrap_or_else(|| "postgres".to_owned());

    Some(match env.get::<String>("DB_PASSWORD").filter(|p| !p.is_empty()) {
        Some(password) => format!("postgres://{username}:{password}@{host}:{port}/{database}"),
        None => format!("postgres://{username}@{host}:{port}/{database}"),
    })
}

fn fallback_url(connection: &str) -> String {
    if connection == "sqlite" {
        "sqlite://storage/app/database.sqlite?mode=rwc".to_owned()
    } else {
        "postgres://postgres@127.0.0.1/laravel".to_owned()
    }
}
