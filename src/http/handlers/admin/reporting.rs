//! Port of `Webkul\Admin\Http\Controllers\Reporting`: the sales, customers and products reports.

use laravel::inertia::Page;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::admin::reporting::facade::{CUSTOMER_TYPES, PRODUCT_TYPES, Reporting, SALES_TYPES};
use crate::admin::reporting::query;
use crate::support::core::sanitizer::sanitize_spreadsheet_value;
use crate::support::php;

/// `Reporting\Controller::EXPORT_FORMATS`.
const EXPORT_FORMATS: &[&str] = &["csv", "xls", "xlsx"];

/// Which controller a report belongs to.
#[derive(Clone, Copy)]
pub enum Entity {
    Sales,
    Customers,
    Products,
}

impl Entity {
    fn name(self) -> &'static str {
        match self {
            Self::Sales => "sales",
            Self::Customers => "customers",
            Self::Products => "products",
        }
    }

    fn types(self) -> &'static [&'static str] {
        match self {
            Self::Sales => SALES_TYPES,
            Self::Customers => CUSTOMER_TYPES,
            Self::Products => PRODUCT_TYPES,
        }
    }

    async fn report(self, reporting: &Reporting, kind: &str, as_table: bool) -> laravel::Result<Option<Value>> {
        match self {
            Self::Sales => reporting.sales(kind, as_table).await,
            Self::Customers => reporting.customers(kind, as_table).await,
            Self::Products => reporting.products(kind, as_table).await,
        }
    }
}

/// `index()`: the entity's reporting page.
async fn index(entity: Entity) -> laravel::Result<Page> {
    let reporting = Reporting::new().await?;

    Ok(crate::admin_ui::page(
        &format!("admin.reporting.{}.index", entity.name()),
        dates(&reporting, json!({})),
    ))
}

/// `view()`: the page of one report, once its type is known.
async fn show(entity: Entity) -> laravel::Result<Page> {
    let kind = query("type").unwrap_or_default();
    laravel::abort_if(!entity.types().contains(&kind.as_str()), 404)?;

    let reporting = Reporting::new().await?;

    Ok(crate::admin_ui::page(
        "admin.reporting.view",
        dates(&reporting, json!({ "entity": entity.name() })),
    ))
}

/// The window's `startDate` and `endDate`, as the views format them.
fn dates(reporting: &Reporting, mut data: Value) -> Value {
    data["startDate"] = json!(php::date("Y-m-d", reporting.sale.start_date()));
    data["endDate"] = json!(php::date("Y-m-d", reporting.sale.end_date()));
    data
}

/// `stats()` and `viewStats()`: the report of the requested type, as a graph or a table.
async fn stats(entity: Entity, as_table: bool) -> laravel::Result<Json<Value>> {
    let reporting = Reporting::new().await?;

    let kind = query("type").unwrap_or_default();
    let statistics = entity.report(&reporting, &kind, as_table).await?.or_abort(404)?;

    Ok(Json(json!({
        "statistics": statistics,
        "date_range": reporting.date_range(),
    })))
}

/// `export()`: the report's table as a download named after its type and format.
async fn export(entity: Entity) -> laravel::Result<Response> {
    let reporting = Reporting::new().await?;

    let kind = query("type").unwrap_or_default();
    let report = entity.report(&reporting, &kind, true).await?.or_abort(404)?;

    let format = query("format")
        .filter(|format| EXPORT_FORMATS.contains(&format.as_str()))
        .unwrap_or_else(|| EXPORT_FORMATS[0].to_owned());

    Ok(spreadsheet(&report).into_response().with_headers([
        ("content-type", "text/csv; charset=UTF-8".to_owned()),
        (
            "content-disposition",
            format!("attachment; filename=\"{kind}.{format}\""),
        ),
    ]))
}

/// `ReportingExport::collection()`: the column labels, then each record's values under them, as
/// CSV.
fn spreadsheet(report: &Value) -> String {
    let columns = report["columns"].as_array().cloned().unwrap_or_default();
    let records: Vec<Value> = match &report["records"] {
        Value::Array(records) => records.clone(),
        Value::Object(records) => records.values().cloned().collect(),
        _ => Vec::new(),
    };

    let mut csv = csv_line(columns.iter().map(|column| column["label"].clone()));
    for record in &records {
        csv.push_str(&csv_line(columns.iter().map(|column| {
            let key = column["key"].as_str().unwrap_or_default();

            sanitize_spreadsheet_value(record.get(key).cloned().unwrap_or(Value::Null))
        })));
    }

    csv
}

/// One CSV line, quoting fields as `fputcsv` does.
fn csv_line(fields: impl Iterator<Item = Value>) -> String {
    let fields: Vec<String> = fields
        .map(|field| {
            let text = crate::support::core::config::display(&field);
            if text.contains([',', '"', '\n', '\r', ' ', '\t']) {
                format!("\"{}\"", text.replace('"', "\"\""))
            } else {
                text
            }
        })
        .collect();

    format!("{}\n", fields.join(","))
}

/// The handlers of one entity's routes.
macro_rules! entity_handlers {
    ($module:ident, $entity:expr) => {
        pub mod $module {
            use super::*;

            /// `index()`.
            pub async fn index() -> laravel::Result<Page> {
                super::index($entity).await
            }

            /// `stats()`.
            pub async fn stats() -> laravel::Result<Json<Value>> {
                super::stats($entity, false).await
            }

            /// `view()`.
            pub async fn view() -> laravel::Result<Page> {
                super::show($entity).await
            }

            /// `viewStats()`.
            pub async fn view_stats() -> laravel::Result<Json<Value>> {
                super::stats($entity, true).await
            }

            /// `export()`.
            pub async fn export() -> laravel::Result<Response> {
                super::export($entity).await
            }
        }
    };
}

entity_handlers!(sales, Entity::Sales);
entity_handlers!(customers, Entity::Customers);
entity_handlers!(products, Entity::Products);
