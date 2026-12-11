//! Port of `Webkul\Admin\Http\Controllers\DataGrid\DataGridController`, which
//! `Webkul\Shop\Http\Controllers\DataGridController` repeats line for line for the customer's
//! grids (`shop.customer.datagrid.look_up`).

use laravel::prelude::*;
use laravel::validation::Validate;
use serde_json::Value;

use crate::data_grid::datagrid;
use crate::support::core;

/// `lookUp()`'s rules.
#[derive(Validate)]
struct LookUp {
    #[validate(required)]
    datagrid_id: Option<String>,
    #[validate(required)]
    column: Option<String>,
    #[validate(required, min_length(2))]
    search: Option<String>,
}

/// `admin.datagrid.look_up` and `shop.customer.datagrid.look_up`: the grid the encrypted `datagrid_id` names, and its column `column`.
///
/// Bagisto then reads the column's `options`, which `Webkul\DataGrid\Column` no longer has, so a
/// column that exists fails there as it does in PHP (an undefined property).
pub async fn look_up() -> laravel::Result<Response> {
    let core = core::current();
    let input = &core.request().input;
    let params = LookUp {
        datagrid_id: text(input.get("datagrid_id")),
        column: text(input.get("column")),
        search: text(input.get("search")),
    };

    params.validate().await?;

    let class = laravel::crypt::decrypt_string(params.datagrid_id.as_deref().unwrap_or_default())?;
    let mut grid = datagrid(&class)?;

    grid.prepare_columns()?;

    let column = params.column.as_deref().unwrap_or_default();

    grid.columns()
        .iter()
        .find(|candidate| candidate.index() == column)
        .or_abort(404)?;

    Err(laravel::Error::msg(
        "Undefined property: Webkul\\DataGrid\\Column::$options",
    ))
}

/// A query value as the string the validator sees.
fn text(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    }
}
