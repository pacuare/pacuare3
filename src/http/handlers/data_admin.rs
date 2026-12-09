use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::services::data_admin::{
    SqlOutcome, import_sql as run_import, list_tables, run_sql as execute_sql, table_page,
};

// Stacked behind `Authenticate` + `ensure_data_admin` on the admin
// subdomain, so only env-listed admins ever reach these actions.

const PER_PAGE: u32 = 25;

#[laravel::query]
pub struct IndexQuery {
    pub table: Option<String>,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u32,
}

pub async fn index(Query(query): Query<IndexQuery>) -> laravel::Result<Page> {
    let tables = list_tables().await?;

    let selected = select_table(query.table.as_deref(), &tables);
    let (columns, rows, total, error) = match table_page(&selected, query.page, PER_PAGE).await {
        Ok((columns, rows, total)) if !selected.is_empty() => (columns, rows, total, None),
        Ok(_) => (Vec::new(), Vec::new(), 0, None),
        Err(error) => (Vec::new(), Vec::new(), 0, Some(error.to_string())),
    };

    Ok(inertia::render(
        "DataAdmin",
        props! {
            tables,
            selectedTable => selected,
            columns,
            rows,
            total,
            page => query.page,
            perPage => PER_PAGE,
            error,
        },
    ))
}

fn select_table(requested: Option<&str>, tables: &[crate::services::data_admin::TableInfo]) -> String {
    if let Some(name) = requested
        && tables.iter().any(|table| table.name == name)
    {
        return name.to_owned();
    }
    if tables.iter().any(|table| table.name == "pacuare_raw") {
        return "pacuare_raw".to_owned();
    }
    tables.first().map(|table| table.name.clone()).unwrap_or_default()
}

#[laravel::input]
#[validate(authenticated)]
pub struct RunSql {
    #[validate(required, max_length(100_000))]
    pub sql: String,
}

pub async fn run_sql(Valid(form): Valid<RunSql>) -> laravel::Result<Redirect> {
    match execute_sql(&form.sql).await {
        Ok(SqlOutcome::Rows(result)) => {
            let payload = json!({
                "columns": result.columns,
                "rows": result.rows,
                "affected": null,
            });
            Ok(Redirect::back().with("sqlResult", payload.to_string()))
        }
        Ok(SqlOutcome::Affected(count)) => {
            let payload = json!({
                "columns": [],
                "rows": [],
                "affected": count,
            });
            Ok(Redirect::back().with("sqlResult", payload.to_string()))
        }
        Err(error) => Ok(Redirect::back().with("sqlError", error.to_string())),
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct ImportSql {
    pub sql: Option<String>,
    pub sql_file: Option<UploadedFile>,
}

pub async fn import_sql(Valid(form): Valid<ImportSql>) -> laravel::Result<Redirect> {
    let script = match form.sql_file {
        Some(file) => String::from_utf8_lossy(&file.bytes().await?).into_owned(),
        None => form.sql.unwrap_or_default(),
    };

    match run_import(&script).await {
        Ok(count) => Ok(Redirect::back().with("message", format!("Imported {count} statements."))),
        Err(error) => Ok(Redirect::back().with("sqlError", format!("Import failed: {error}"))),
    }
}
