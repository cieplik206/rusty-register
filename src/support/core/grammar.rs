//! Port of `db_grammar()` (`Webkul\Core\Database\Grammars\PostgresGrammar`): the SQL expressions
//! Bagisto writes per database, for PostgreSQL, the port's only database.

/// `groupConcat($column, $separator, $distinct, $orderBy)`.
pub fn group_concat(column: &str, separator: &str, distinct: bool, order_by: Option<&str>) -> String {
    let distinct = if distinct { "DISTINCT " } else { "" };
    let order_by = order_by
        .map(|order_by| format!(" ORDER BY {order_by} ASC"))
        .unwrap_or_default();

    format!("STRING_AGG({distinct}NULLIF({column}::text, ''), '{separator}'{order_by})")
}

/// `concat(...$parts)`, reading a missing part as empty text.
pub fn concat(parts: &[&str]) -> String {
    let parts: Vec<String> = parts.iter().map(|part| format!("COALESCE({part}, '')")).collect();

    format!("({})", parts.join(" || "))
}

/// `dateFormat($column, $format)`, for the MySQL format codes Bagisto passes.
pub fn date_format(column: &str, format: &str) -> String {
    let format = format.replace("%Y", "YYYY").replace("%m", "MM").replace("%d", "DD");

    format!("TO_CHAR({column}, '{format}')")
}

/// `extractDatePart($part, $column)`.
pub fn extract_date_part(part: &str, column: &str) -> String {
    let part = if part == "DAYOFYEAR" { "DOY" } else { part };

    format!("EXTRACT({part} FROM {column})::integer")
}
