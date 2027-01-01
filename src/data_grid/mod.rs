//! Port of Bagisto's DataGrid package (`Webkul\DataGrid`): admin listings that filter, sort,
//! paginate and export a query, answering the grid component with a JSON payload.

pub mod action;
pub mod column;
pub mod export;
mod row;

use std::collections::HashMap;
use std::sync::{LazyLock, PoisonError, RwLock};

use laravel::db::{Builder, Condition};
use laravel::event::Event;
use laravel::validation::{Field, Message, Rule, RuleError, Rules, ValidationRule};
use serde_json::{Map, Value, json};

use crate::http::input::Submitted;

pub use row::GridRow;

pub use action::{Action, ActionArray, ActionDefinition, Computed, MassAction, MassActionDefinition};
pub use column::{
    Column, ColumnDefinition, ColumnType, DateRangeOption, FilterType, InvalidColumn, InvalidColumnExpression,
    InvalidColumnType, Row,
};
pub use export::DataGridExport;

/// A grid's own parts: the query, columns, actions and mass actions a `DataGrid` subclass
/// declares.
pub trait Grid: Send + Sync + 'static {
    /// The grid's class, which the payload's encrypted `id` and the event names carry.
    fn class(&self) -> &'static str {
        std::any::type_name::<Self>()
    }

    /// `$primaryColumn`.
    fn primary_column(&self) -> &'static str {
        "id"
    }

    /// `prepareQueryBuilder()`.
    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder;

    /// `prepareColumns()`.
    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()>;

    /// `prepareActions()`.
    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        let _ = grid;
        Ok(())
    }

    /// `prepareMassActions()`.
    fn prepare_mass_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        let _ = grid;
        Ok(())
    }

    /// The page of a grid that answers the request elsewhere than from its query's filters, sort
    /// and pagination (`processRequest()` overridden, as the Elasticsearch product grid does):
    /// the prepared query then holds exactly the page's rows.
    fn answered_page(&self) -> Option<AnsweredPage> {
        None
    }
}

/// The total, page size and page a grid answered its request with itself.
#[derive(Clone, Copy, Debug)]
pub struct AnsweredPage {
    pub total: u64,
    pub per_page: u64,
    pub current_page: u64,
}

/// The settings and parts a grid builds up (`DataGrid`'s properties).
pub struct GridState {
    pub primary_column: String,
    pub sort_column: Option<String>,
    pub sort_order: String,
    pub items_per_page: u32,
    pub per_page_options: Vec<u32>,
    pub columns: Vec<Column>,
    pub actions: Vec<Action>,
    pub mass_actions: Vec<MassAction>,
    pub exportable: bool,
    pub export_file_name: String,
    pub export_file_extension: String,
    /// The events the grid's synchronous parts raised (`columns.add.after`, ...), dispatched by
    /// the grid in order once the part returns.
    pending_events: Vec<String>,
}

impl Default for GridState {
    fn default() -> Self {
        Self {
            primary_column: "id".to_owned(),
            sort_column: None,
            sort_order: "desc".to_owned(),
            items_per_page: 10,
            per_page_options: vec![10, 20, 30, 40, 50],
            columns: Vec::new(),
            actions: Vec::new(),
            mass_actions: Vec::new(),
            exportable: false,
            export_file_name: String::new(),
            export_file_extension: "csv".to_owned(),
            pending_events: Vec::new(),
        }
    }
}

impl GridState {
    /// `addColumn($column)`.
    pub fn add_column(&mut self, column: ColumnDefinition) -> laravel::Result<()> {
        self.raise("columns.add.before");
        self.columns.push(Column::resolve_type(column)?);
        self.raise("columns.add.after");
        Ok(())
    }

    /// `addAction($action)`: an action without an index is named `action_<n>`.
    pub fn add_action(&mut self, action: ActionDefinition) {
        self.raise("actions.add.before");
        self.actions.push(Action {
            index: action.index.unwrap_or_default(),
            icon: action.icon.unwrap_or_else(|| json!("")),
            title: action.title.unwrap_or(Computed::Value(Value::Null)),
            method: action.method.unwrap_or_default(),
            url: action.url.unwrap_or(Computed::Value(Value::Null)),
            condition: action.condition,
        });
        self.raise("actions.add.after");
    }

    /// `addMassAction($massAction)`.
    pub fn add_mass_action(&mut self, mass_action: MassActionDefinition) {
        self.raise("mass_actions.add.before");
        self.mass_actions.push(MassAction {
            icon: mass_action.icon.unwrap_or_default(),
            title: mass_action.title.unwrap_or_default(),
            method: mass_action.method.unwrap_or_default(),
            url: mass_action.url.unwrap_or(Value::Null),
            options: mass_action.options.unwrap_or_default(),
        });
        self.raise("mass_actions.add.after");
    }

    /// `addFilter($datagridColumn, $queryColumn)`: filter and sort the column on another query
    /// column.
    pub fn add_filter(&mut self, datagrid_column: &str, query_column: &str) {
        self.raise("filters.add.before");
        if let Some(column) = self.columns.iter_mut().find(|column| column.index() == datagrid_column) {
            column.set_column_name(query_column);
        }
        self.raise("filters.add.after");
    }

    fn raise(&mut self, stage: &str) {
        self.pending_events.push(stage.to_owned());
    }
}

/// A grid and its state (`Webkul\DataGrid\DataGrid`).
pub struct DataGrid {
    grid: Box<dyn Grid>,
    pub state: GridState,
    query_builder: Option<Builder>,
    paginator: Option<Page>,
}

/// What `LengthAwarePaginator::toArray()` gives the payload.
struct Page {
    records: Vec<Row>,
    total: u64,
    per_page: u64,
    current_page: u64,
}

/// What `process()` answers: the JSON payload, or the export to download instead of paginating
/// (`Excel::download`).
pub enum GridResponse {
    Json(Value),
    Download(Box<ExportDownload>),
}

/// The spreadsheet `process()` hands to the browser.
pub struct ExportDownload {
    pub file_name: String,
    pub export: DataGridExport,
}

/// `datagrid.<snake cased grid>.<stage>` events (`prepare.before`, `columns.add.after`,
/// `process_request.after`, ...), named as Bagisto dispatches them.
#[derive(Event, Debug, Clone)]
pub struct DataGridEvent {
    pub name: String,
}

impl DataGrid {
    pub fn new(grid: impl Grid) -> Self {
        let state = GridState {
            primary_column: grid.primary_column().to_owned(),
            ..GridState::default()
        };

        Self {
            grid: Box::new(grid),
            state,
            query_builder: None,
            paginator: None,
        }
    }

    pub fn grid(&self) -> &dyn Grid {
        self.grid.as_ref()
    }

    /// `setItemsPerPage($itemsPerPage)`.
    pub fn set_items_per_page(&mut self, items_per_page: u32) {
        self.state.items_per_page = items_per_page;
    }

    /// `setPerPageOptions($perPageOptions)`.
    pub fn set_per_page_options(&mut self, options: Vec<u32>) {
        self.state.per_page_options = options;
    }

    /// `prepareColumns()`.
    pub fn prepare_columns(&mut self) -> laravel::Result<()> {
        self.grid.prepare_columns(&mut self.state)
    }

    /// `getColumns()`.
    pub fn columns(&self) -> &[Column] {
        &self.state.columns
    }

    /// `getQueryBuilder()`.
    pub fn query_builder(&self) -> Option<&Builder> {
        self.query_builder.as_ref()
    }

    /// `isExportable()`.
    pub fn is_exportable(&self) -> bool {
        self.state.exportable
    }

    /// `getExportFileNameWithExtension()`.
    pub fn export_file_name_with_extension(&self) -> String {
        format!("{}.{}", self.state.export_file_name, self.state.export_file_extension)
    }

    /// `getExporter()`.
    pub fn exporter(&self) -> DataGridExport {
        let query = self
            .query_builder
            .clone()
            .unwrap_or_else(|| self.grid.prepare_query_builder(&mut GridState::default()));

        DataGridExport {
            query,
            columns: self.state.columns.clone(),
        }
    }

    /// `process()` against the request's input: validate it, prepare the grid, apply the
    /// requested filters, sort and pagination, and answer the payload, or the export when one is
    /// requested. Invalid parameters fail with a validation error.
    pub async fn process(&mut self, request: Value) -> laravel::Result<GridResponse> {
        self.prepare(request).await?;

        if self.is_exportable() {
            return Ok(GridResponse::Download(Box::new(ExportDownload {
                file_name: self.export_file_name_with_extension(),
                export: self.exporter(),
            })));
        }

        Ok(GridResponse::Json(self.format_data()?))
    }

    /// `prepare()`.
    async fn prepare(&mut self, request: Value) -> laravel::Result<()> {
        self.dispatch("prepare.before").await?;

        self.dispatch("columns.prepare.before").await?;
        let prepared = self.grid.prepare_columns(&mut self.state);
        self.dispatch_pending().await?;
        prepared?;
        self.dispatch("columns.prepare.after").await?;

        self.dispatch("actions.prepare.before").await?;
        let prepared = self.grid.prepare_actions(&mut self.state);
        self.dispatch_pending().await?;
        prepared?;
        self.dispatch("actions.prepare.after").await?;

        self.dispatch("mass_actions.prepare.before").await?;
        let prepared = self.grid.prepare_mass_actions(&mut self.state);
        self.dispatch_pending().await?;
        prepared?;
        self.dispatch("mass_actions.prepare.after").await?;

        self.dispatch("query_builder.prepare.before").await?;
        let query_builder = self.grid.prepare_query_builder(&mut self.state);
        self.query_builder = Some(query_builder);
        self.dispatch_pending().await?;
        self.dispatch("query_builder.prepare.after").await?;

        self.process_request(request).await?;

        self.dispatch("prepare.after").await
    }

    /// `processRequest()`.
    async fn process_request(&mut self, request: Value) -> laravel::Result<()> {
        if let Some(page) = self.grid.answered_page() {
            self.dispatch("process_request.before").await?;

            let query = self.query_builder.clone().expect("the query builder is prepared");

            let records = if page.total > 0 {
                query.get::<GridRow>().await?.into_iter().map(|row| row.0).collect()
            } else {
                Vec::new()
            };

            self.paginator = Some(Page {
                records,
                total: page.total,
                per_page: page.per_page,
                current_page: page.current_page,
            });

            return self.dispatch("process_request.after").await;
        }

        self.dispatch("process_request.before").await?;

        let requested = validated_request(request).await?;

        let filters = requested.get("filters").cloned().unwrap_or_else(|| json!({}));
        self.process_requested_filters(&filters).await?;

        let sort = requested.get("sort").cloned().unwrap_or_else(|| json!({}));
        self.process_requested_sorting(&sort).await?;

        let export = requested
            .get("export")
            .is_some_and(crate::support::core::config::is_truthy);
        if export {
            let format = requested
                .get("format")
                .map(crate::support::core::config::display)
                .unwrap_or_else(|| "csv".to_owned());
            self.process_requested_export(&format).await?;
        } else {
            let pagination = requested.get("pagination").cloned().unwrap_or_else(|| json!({}));
            self.process_requested_pagination(&pagination).await?;
        }

        self.dispatch("process_request.after").await
    }

    /// `processRequestedFilters()`: `all` searches every searchable column, any other key filters
    /// the column of that index.
    async fn process_requested_filters(&mut self, requested_filters: &Value) -> laravel::Result<()> {
        self.dispatch("process_request.filters.before").await?;

        let mut query = self.query_builder.take().expect("the query builder is prepared");

        if let Value::Object(filters) = requested_filters {
            for (requested_column, requested_values) in filters {
                if requested_column == "all" {
                    let values: Vec<String> = match requested_values {
                        Value::Array(values) => values.iter().map(crate::support::core::config::display).collect(),
                        Value::Null => Vec::new(),
                        value => vec![crate::support::core::config::display(value)],
                    };

                    let searchable: Vec<&Column> = self
                        .state
                        .columns
                        .iter()
                        .filter(|column| {
                            column.searchable()
                                && !matches!(column.column_type(), ColumnType::Boolean | ColumnType::Aggregate)
                        })
                        .collect();

                    let conditions: Vec<Condition> = values
                        .iter()
                        .flat_map(|value| searchable.iter().map(move |column| column.search_condition(value)))
                        .collect();

                    if !conditions.is_empty() {
                        query = query.filter(laravel::db::any(conditions));
                    }
                    continue;
                }

                let Some(column) = self
                    .state
                    .columns
                    .iter()
                    .find(|column| column.index() == requested_column)
                else {
                    continue;
                };

                query = match column.process_filter(query.clone(), requested_values) {
                    Ok(query) => query,
                    Err(error) => {
                        self.query_builder = Some(query);
                        return Err(error);
                    }
                };
            }
        }

        self.query_builder = Some(query);

        self.dispatch("process_request.filters.after").await
    }

    /// `processRequestedSorting()`: a sortable column's query column, else the sort column, else
    /// the primary column; the requested order when it is `asc` or `desc`.
    async fn process_requested_sorting(&mut self, requested_sort: &Value) -> laravel::Result<()> {
        self.dispatch("process_request.sorting.before").await?;

        let sort_column = self
            .state
            .sort_column
            .get_or_insert_with(|| self.state.primary_column.clone())
            .clone();

        let requested_column = requested_sort.get("column").filter(|column| !column.is_null());
        let sort_column = requested_column
            .and_then(|requested| {
                let requested = crate::support::core::config::display(requested);
                self.state
                    .columns
                    .iter()
                    .find(|column| column.index() == requested && column.sortable())
            })
            .map_or(sort_column, |column| column.column_name().to_owned());

        let requested_order = requested_sort
            .get("order")
            .map(crate::support::core::config::display)
            .filter(|order| matches!(order.to_lowercase().as_str(), "asc" | "desc"));
        let sort_order = requested_order.unwrap_or_else(|| self.state.sort_order.clone());

        let expression = column::column_expression(&sort_column);
        let order = if sort_order.eq_ignore_ascii_case("asc") {
            expression.asc()
        } else {
            expression.desc()
        };

        self.query_builder = self.query_builder.take().map(|query| query.order_by(order));

        self.dispatch("process_request.sorting.after").await
    }

    /// `processRequestedPagination()`: `paginate($perPage, ['*'], 'page', $page)`.
    async fn process_requested_pagination(&mut self, requested_pagination: &Value) -> laravel::Result<()> {
        self.dispatch("process_request.paginated.before").await?;

        let per_page = requested_pagination
            .get("per_page")
            .filter(|value| !value.is_null())
            .map_or(u64::from(self.state.items_per_page), |value| {
                u64::try_from(php_int(value)).unwrap_or(0)
            });
        let page = requested_pagination
            .get("page")
            .filter(|value| !value.is_null())
            .map_or(1, php_int);

        let query = self.query_builder.clone().expect("the query builder is prepared");
        let total = query.count().await?;

        let records = if total > 0 {
            let offset = u64::try_from(page.saturating_sub(1).max(0)).unwrap_or(0) * per_page;
            query
                .limit(per_page)
                .offset(offset)
                .get::<GridRow>()
                .await?
                .into_iter()
                .map(|row| row.0)
                .collect()
        } else {
            Vec::new()
        };

        let current_page = u64::try_from(page).ok().filter(|page| *page >= 1).unwrap_or(1);

        self.paginator = Some(Page {
            records,
            total,
            per_page,
            current_page,
        });

        self.dispatch("process_request.paginated.after").await
    }

    /// `processRequestedExport()`.
    async fn process_requested_export(&mut self, extension: &str) -> laravel::Result<()> {
        self.dispatch("process_request.export.before").await?;

        self.state.exportable = true;
        self.state.export_file_name = laravel::str::random(36);
        self.state.export_file_extension = extension.to_owned();

        self.dispatch("process_request.export.after").await
    }

    /// `formatData()`.
    fn format_data(&self) -> laravel::Result<Value> {
        let page = self.paginator.as_ref().expect("the grid is paginated");

        let count = page.records.len() as u64;
        let from = (count > 0).then(|| (page.current_page - 1) * page.per_page + 1);
        let to = from.map(|from| from + count - 1);
        let last_page = if page.per_page == 0 {
            1
        } else {
            page.total.div_ceil(page.per_page).max(1)
        };

        Ok(json!({
            "id": laravel::crypt::encrypt_string(self.grid.class())?,
            "columns": self.state.columns.iter().map(Column::to_array).collect::<Vec<_>>(),
            "actions": self.state.actions.iter().map(|action| action.to_array().to_json()).collect::<Vec<_>>(),
            "mass_actions": self.state.mass_actions.iter().map(MassAction::to_array).collect::<Vec<_>>(),
            "records": self.format_records(&page.records),
            "meta": {
                "primary_column": self.state.primary_column,
                "from": from,
                "to": to,
                "total": page.total,
                "per_page_options": self.state.per_page_options,
                "per_page": page.per_page,
                "current_page": page.current_page,
                "last_page": last_page,
            },
        }))
    }

    /// `formatRecords()`: each row sanitized, its dates on the shop's clock, its column closures
    /// applied, and the actions it passes attached.
    fn format_records(&self, records: &[Row]) -> Vec<Value> {
        records
            .iter()
            .map(|record| {
                let mut record = sanitize_row(record.clone());

                for column in &self.state.columns {
                    if let Some(value) = record.get_mut(column.index()) {
                        *value = column.shown(value.take());
                    }
                    if let Some(closure) = column.closure() {
                        let value = closure(&record);
                        record.insert(column.index().to_owned(), value);
                    }
                }

                let actions: Vec<Value> = self
                    .state
                    .actions
                    .iter()
                    .enumerate()
                    .filter(|(_, action)| action.is_visible(&record))
                    .map(|(index, action)| {
                        let name = if action.index.is_empty() {
                            format!("action_{}", index + 1)
                        } else {
                            action.index.clone()
                        };

                        json!({
                            "index": name,
                            "icon": action.icon,
                            "title": action.title.resolve(&record),
                            "method": action.method,
                            "url": action.url.resolve(&record),
                        })
                    })
                    .collect();

                record.insert("actions".to_owned(), Value::Array(actions));
                Value::Object(record)
            })
            .collect()
    }

    /// `dispatchEvent($eventName)`: `datagrid.<snake cased grid>.<stage>`.
    async fn dispatch(&self, stage: &str) -> laravel::Result<()> {
        DataGridEvent {
            name: format!("datagrid.{}.{stage}", self.snake_name()),
        }
        .dispatch()
        .await?;

        Ok(())
    }

    async fn dispatch_pending(&mut self) -> laravel::Result<()> {
        for stage in std::mem::take(&mut self.state.pending_events) {
            self.dispatch(&stage).await?;
        }

        Ok(())
    }

    /// `Str::snake($reflection->getShortName())`.
    fn snake_name(&self) -> String {
        let class = self.grid.class();
        let short = class.rsplit("::").next().unwrap_or(class);
        let short = short.split('<').next().unwrap_or(short);

        let mut snake = String::new();
        for (index, c) in short.chars().enumerate() {
            if c.is_uppercase() {
                if index > 0 {
                    snake.push('_');
                }
                snake.extend(c.to_lowercase());
            } else {
                snake.push(c);
            }
        }
        snake
    }
}

/// `validatedRequest()`: `filters`, `sort` and `pagination` must be arrays, `export` a boolean
/// and `format` one of the spreadsheet types, when given.
async fn validated_request(request: Value) -> laravel::Result<Map<String, Value>> {
    let input: Map<String, Value> = match request {
        Value::Object(input) => input,
        _ => Map::new(),
    };

    let mut rules = Rules::new();
    for key in ["filters", "sort", "pagination"] {
        if input.contains_key(key) {
            rules = rules.field(key, [Rule::required(), Rule::custom(IsArray)]);
        }
    }
    if input.contains_key("export") {
        rules = rules.field("export", [Rule::required(), Rule::custom(IsBoolean)]);
    }
    if input.contains_key("format") {
        rules = rules.field("format", [Rule::required(), Rule::one_of(["csv", "xls", "xlsx"])]);
    }

    rules.validate(&input).await?;

    Ok(input
        .into_iter()
        .filter(|(key, _)| matches!(key.as_str(), "filters" | "sort" | "pagination" | "export" | "format"))
        .collect())
}

/// Laravel's `array` rule.
struct IsArray;

impl ValidationRule for IsArray {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.map(Submitted::of) {
            Some(Submitted::Array(_) | Submitted::Object(_)) | None => Ok(()),
            Some(_) => Err(field.reject(Message::new(crate::support::translator::trans("validation.array", &[])))),
        }
    }
}

/// Laravel's `boolean` rule: `true`, `false`, `1`, `0`, `"1"` and `"0"`.
struct IsBoolean;

impl ValidationRule for IsBoolean {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let accepted = match field.value.map(Submitted::of) {
            None | Some(Submitted::Bool(_)) => true,
            Some(Submitted::Number(number)) => matches!(number.to_string().as_str(), "0" | "1"),
            Some(Submitted::String(text)) => matches!(text, "0" | "1"),
            Some(_) => false,
        };

        if accepted {
            Ok(())
        } else {
            Err(field.reject(Message::new(crate::support::translator::trans(
                "validation.boolean",
                &[],
            ))))
        }
    }
}

/// PHP's `(int)` of a request value.
fn php_int(value: &Value) -> i64 {
    match value {
        Value::Number(number) => number
            .as_i64()
            .unwrap_or_else(|| number.as_f64().unwrap_or_default() as i64),
        Value::String(text) => {
            let text = text.trim();
            let (sign, digits) = match text.strip_prefix('-') {
                Some(rest) => (-1, rest),
                None => (1, text),
            };
            let digits: String = digits.chars().take_while(char::is_ascii_digit).collect();
            digits.parse::<i64>().map_or(0, |number| sign * number)
        }
        Value::Bool(flag) => i64::from(*flag),
        _ => 0,
    }
}

/// `sanitizeRow($row)`: strip the tags of every string the row holds, inside arrays as well.
pub fn sanitize_row(row: Row) -> Row {
    row.into_iter()
        .map(|(column, value)| {
            let value = match value {
                Value::String(text) => Value::String(crate::support::php::strip_tags(&text)),
                Value::Array(_) => sanitize_value(value),
                other => other,
            };
            (column, value)
        })
        .collect()
}

/// `sanitizeValue($value)`: strip the tags of the strings an array holds, at every depth.
fn sanitize_value(value: Value) -> Value {
    match value {
        Value::String(text) => Value::String(crate::support::php::strip_tags(&text)),
        Value::Array(items) => Value::Array(items.into_iter().map(sanitize_value).collect()),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, value)| (key, sanitize_value(value)))
                .collect(),
        ),
        other => other,
    }
}

/// `Webkul\DataGrid\Exceptions\InvalidDataGridException`.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct InvalidDataGrid(pub String);

/// Make a grid resolvable by its class through [`datagrid`] (PHP resolves any `DataGrid`
/// subclass from the container).
pub fn register(class: &'static str, make: fn() -> DataGrid) {
    REGISTRY
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(class, make);
}

/// The `datagrid($class)` helper: the grid of a registered class, or [`InvalidDataGrid`].
pub fn datagrid(class: &str) -> laravel::Result<DataGrid> {
    let make = REGISTRY
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(class)
        .copied();

    match make {
        Some(make) => Ok(make()),
        None => Err(InvalidDataGrid(format!("'{class}' must extend the 'Webkul\\DataGrid\\DataGrid' class.")).into()),
    }
}

/// The grid classes [`datagrid`] resolves, like the container resolves `DataGrid` subclasses.
static REGISTRY: LazyLock<RwLock<HashMap<&'static str, MakeGrid>>> = LazyLock::new(Default::default);

type MakeGrid = fn() -> DataGrid;
