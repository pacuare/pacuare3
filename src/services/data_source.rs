use laravel::db::{self, Driver};
use serde_json::Value;

/// A table export from the app database.
pub struct TableExport {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
}

/// Reads the whole `pacuare_raw` table from the app database, to seed new
/// spaces. The table is managed through the data-admin interface; this app
/// otherwise only reads it.
pub async fn export_pacuare_raw() -> laravel::Result<TableExport> {
    let connection = db::default_connection()?;
    let columns = column_names(&connection).await?;

    let rows = db::query!(connection, "SELECT * FROM pacuare_raw").select().await?;

    let mut exported = Vec::with_capacity(rows.len());
    for row in &rows {
        let mut values = Vec::with_capacity(columns.len());
        for column in &columns {
            values.push(cell_value(row, column));
        }
        exported.push(values);
    }

    Ok(TableExport {
        columns,
        rows: exported,
    })
}

/// Decodes one cell across drivers: JSON values where the driver offers
/// them, falling back through the scalar types each column might hold.
pub(crate) fn cell_value(row: &db::Row, column: &str) -> Value {
    if let Ok(value) = row.try_get::<Value>(column) {
        return value;
    }
    if let Ok(value) = row.try_get::<i64>(column) {
        return Value::from(value);
    }
    if let Ok(value) = row.try_get::<f64>(column) {
        return serde_json::json!(value);
    }
    if let Ok(value) = row.try_get::<String>(column) {
        return Value::String(value);
    }
    if let Ok(value) = row.try_get::<bool>(column) {
        return Value::from(value);
    }
    Value::Null
}

/// Column names of `pacuare_raw` in table order, driver by driver.
pub(crate) async fn column_names(connection: &db::Connection) -> laravel::Result<Vec<String>> {
    match connection.driver() {
        Driver::Sqlite => {
            let rows = db::query!(
                connection,
                "SELECT name FROM pragma_table_info('pacuare_raw') ORDER BY cid"
            )
            .select()
            .await?;
            let mut columns = Vec::with_capacity(rows.len());
            for row in &rows {
                columns.push(row.try_get::<String>("name")?);
            }
            Ok(columns)
        }
        _ => {
            let table = "pacuare_raw";
            let rows = db::query!(
                connection,
                "SELECT column_name FROM information_schema.columns WHERE table_name = {table} ORDER BY ordinal_position"
            )
            .select()
            .await?;
            let mut columns = Vec::with_capacity(rows.len());
            for row in &rows {
                columns.push(row.try_get::<String>("column_name")?);
            }
            Ok(columns)
        }
    }
}
