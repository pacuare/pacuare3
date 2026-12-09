//! The data-admin console's database operations: table listing/browsing,
//! a raw SQL command line, and SQL import. Only reachable from the admin
//! subdomain by emails listed in `PACUARE_DATA_ADMINS` (see
//! `ensure_data_admin`), because arbitrary SQL runs here by design.

use laravel::db::{self, AssertSqlSafe, Driver};
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableInfo {
    pub name: String,
    pub columns: Vec<String>,
    pub row_count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SqlRowsResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
}

#[derive(Debug, Clone)]
pub enum SqlOutcome {
    Rows(SqlRowsResult),
    Affected(u64),
}

const MAX_IMPORT_BYTES: usize = 1_000_000;
const MAX_SQL_RESULT_ROWS: usize = 500;

fn quote_ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// Builds a query from a runtime SQL string. This is an admin console:
/// the SQL is the authenticated data admin's own input, vouched for here.
fn raw_query(connection: &db::Connection, sql: String) -> db::Query<'_> {
    connection.query("").__finish_template(AssertSqlSafe(sql), false)
}

fn cell_at(row: &db::Row, index: usize) -> Value {
    if let Ok(value) = row.try_get::<Value>(index) {
        return value;
    }
    if let Ok(value) = row.try_get::<i64>(index) {
        return Value::from(value);
    }
    if let Ok(value) = row.try_get::<f64>(index) {
        return serde_json::json!(value);
    }
    if let Ok(value) = row.try_get::<String>(index) {
        return Value::String(value);
    }
    if let Ok(value) = row.try_get::<bool>(index) {
        return Value::from(value);
    }
    Value::Null
}

fn rows_to_values(rows: &[db::Row]) -> SqlRowsResult {
    let columns: Vec<String> = rows
        .first()
        .map(|row| row.column_names().iter().map(|name| name.to_string()).collect())
        .unwrap_or_default();
    let rows = rows
        .iter()
        .map(|row| (0..columns.len()).map(|index| cell_at(row, index)).collect::<Vec<_>>())
        .collect();
    SqlRowsResult { columns, rows }
}

async fn table_names(connection: &db::Connection) -> laravel::Result<Vec<String>> {
    let rows = match connection.driver() {
        Driver::Sqlite => {
            db::query!(
                connection,
                "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name"
            )
            .select()
            .await?
        }
        _ => {
            db::query!(
                connection,
                "SELECT table_name FROM information_schema.tables WHERE table_schema = 'public' AND table_type = 'BASE TABLE' ORDER BY table_name"
            )
            .select()
            .await?
        }
    };

    let mut names = Vec::with_capacity(rows.len());
    for row in &rows {
        names.push(
            row.try_get::<String>("name")
                .or_else(|_| row.try_get::<String>("table_name"))?,
        );
    }
    Ok(names)
}

pub async fn table_columns(connection: &db::Connection, table: &str) -> laravel::Result<Vec<String>> {
    match connection.driver() {
        Driver::Sqlite => {
            let sql = format!(
                "SELECT name FROM pragma_table_info({}) ORDER BY cid",
                quote_ident(table)
            );
            let rows = raw_query(connection, sql).select().await?;
            let mut columns = Vec::with_capacity(rows.len());
            for row in &rows {
                columns.push(row.try_get::<String>("name")?);
            }
            Ok(columns)
        }
        _ => {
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

async fn table_row_count(connection: &db::Connection, table: &str) -> laravel::Result<i64> {
    let sql = format!("SELECT COUNT(*) FROM {}", quote_ident(table));
    let count = raw_query(connection, sql).scalar::<i64>().await?;
    Ok(count.unwrap_or(0))
}

/// Every table in the app database with its columns and row count.
pub async fn list_tables() -> laravel::Result<Vec<TableInfo>> {
    let connection = db::default_connection()?;
    let mut tables = Vec::new();
    for name in table_names(&connection).await? {
        let columns = table_columns(&connection, &name).await?;
        let row_count = table_row_count(&connection, &name).await?;
        tables.push(TableInfo {
            name,
            columns,
            row_count,
        });
    }
    Ok(tables)
}

/// One page of a table's rows. The table name is validated against the
/// live table list before it is quoted into SQL.
pub async fn table_page(table: &str, page: u32, per_page: u32) -> laravel::Result<(Vec<String>, Vec<Vec<Value>>, i64)> {
    let connection = db::default_connection()?;
    if !table_names(&connection).await?.iter().any(|name| name == table) {
        return Err(laravel::Error::msg(format!("Unknown table: {table}")));
    }

    let columns = table_columns(&connection, table).await?;
    let total = table_row_count(&connection, table).await?;
    let offset = (page.saturating_sub(1) as u64) * per_page as u64;
    let sql = format!(
        "SELECT * FROM {} LIMIT {} OFFSET {}",
        quote_ident(table),
        per_page,
        offset
    );
    let rows = raw_query(&connection, sql).select().await?;

    let values = rows
        .iter()
        .map(|row| {
            columns
                .iter()
                .map(|column| crate::services::data_source::cell_value(row, column))
                .collect::<Vec<_>>()
        })
        .collect();

    Ok((columns, values, total))
}

fn is_read_statement(sql: &str) -> bool {
    let first = sql.split_whitespace().next().unwrap_or_default().to_ascii_uppercase();
    matches!(
        first.as_str(),
        "SELECT" | "WITH" | "PRAGMA" | "SHOW" | "EXPLAIN" | "VALUES"
    )
}

/// Runs one SQL statement from the command line: reads return their rows
/// (capped), anything else returns the affected-row count.
pub async fn run_sql(sql: &str) -> laravel::Result<SqlOutcome> {
    let connection = db::default_connection()?;
    let trimmed = sql.trim().trim_end_matches(';').trim();
    if trimmed.is_empty() {
        return Err(laravel::Error::msg("Enter a SQL statement."));
    }

    if is_read_statement(trimmed) {
        // Cap the result client-side by only ever fetching a bounded
        // window through iterators over the statement's own rows.
        let rows = raw_query(&connection, trimmed.to_owned()).select().await?;
        let total = rows.len();
        let capped: Vec<db::Row> = rows.into_iter().take(MAX_SQL_RESULT_ROWS).collect();
        let mut result = rows_to_values(&capped);
        if total > MAX_SQL_RESULT_ROWS {
            result
                .columns
                .push(format!("(+{} more rows)", total - MAX_SQL_RESULT_ROWS));
        }
        return Ok(SqlOutcome::Rows(result));
    }

    let result = raw_query(&connection, trimmed.to_owned()).statement().await?;
    Ok(SqlOutcome::Affected(result.rows_affected()))
}

/// Splits a SQL script into statements on semicolons outside strings and
/// comments.
pub fn split_statements(script: &str) -> Vec<String> {
    let mut statements = Vec::new();
    let mut current = String::new();
    let mut chars = script.chars().peekable();
    let mut in_single = false;
    let mut in_double = false;
    let mut in_line_comment = false;
    let mut in_block_comment = false;

    while let Some(ch) = chars.next() {
        if in_line_comment {
            current.push(ch);
            if ch == '\n' {
                in_line_comment = false;
            }
            continue;
        }
        if in_block_comment {
            current.push(ch);
            if ch == '*' && chars.peek() == Some(&'/') {
                current.push(chars.next().unwrap());
                in_block_comment = false;
            }
            continue;
        }
        if in_single {
            current.push(ch);
            if ch == '\'' {
                if chars.peek() == Some(&'\'') {
                    current.push(chars.next().unwrap());
                } else {
                    in_single = false;
                }
            }
            continue;
        }
        if in_double {
            current.push(ch);
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    current.push(chars.next().unwrap());
                } else {
                    in_double = false;
                }
            }
            continue;
        }

        match ch {
            '\'' => {
                in_single = true;
                current.push(ch);
            }
            '"' => {
                in_double = true;
                current.push(ch);
            }
            '-' if chars.peek() == Some(&'-') => {
                in_line_comment = true;
                current.push(ch);
            }
            '/' if chars.peek() == Some(&'*') => {
                in_block_comment = true;
                current.push(ch);
            }
            ';' => {
                let statement = current.trim().to_owned();
                if !statement.is_empty() {
                    statements.push(statement);
                }
                current.clear();
            }
            _ => current.push(ch),
        }
    }

    let statement = current.trim().to_owned();
    if !statement.is_empty() {
        statements.push(statement);
    }
    statements
}

/// Runs a SQL script in a single transaction; returns how many statements
/// executed. Any failure rolls the whole import back.
pub async fn import_sql(script: &str) -> laravel::Result<usize> {
    if script.len() > MAX_IMPORT_BYTES {
        return Err(laravel::Error::msg(format!(
            "Import is too large ({} bytes; limit {}).",
            script.len(),
            MAX_IMPORT_BYTES
        )));
    }

    let statements = split_statements(script);
    if statements.is_empty() {
        return Err(laravel::Error::msg("Nothing to import."));
    }

    let connection = db::default_connection()?;
    let count = statements.len();
    connection
        .transaction(async |_tx| {
            for statement in &statements {
                raw_query(&connection, statement.clone()).unprepared().await?;
            }
            Ok(count)
        })
        .await
}
