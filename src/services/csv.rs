use serde_json::Value;

/// Encodes one CSV field, quoting it when it contains a comma, quote, or
/// newline. Numbers and booleans use their plain display form; nested JSON
/// values are encoded as JSON text.
fn encode_field(value: &Value) -> String {
    let text = match value {
        Value::Null => String::new(),
        Value::Bool(true) => "true".to_owned(),
        Value::Bool(false) => "false".to_owned(),
        Value::Number(number) => number.to_string(),
        Value::String(text) => text.clone(),
        Value::Array(_) | Value::Object(_) => value.to_string(),
    };

    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text
    }
}

/// Encodes a table export as CSV with a header row, ending in a newline.
pub fn to_csv(columns: &[String], rows: &[Vec<Value>]) -> String {
    let mut lines: Vec<String> = Vec::with_capacity(rows.len() + 1);
    lines.push(
        columns
            .iter()
            .map(|column| encode_field(&Value::String(column.clone())))
            .collect::<Vec<_>>()
            .join(","),
    );

    for row in rows {
        lines.push(row.iter().map(encode_field).collect::<Vec<_>>().join(","));
    }

    format!("{}\n", lines.join("\n"))
}
