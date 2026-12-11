//! Port of `Webkul\DataTransfer\Helpers\Importers\Customer\Importer` and its `Storage`.

use std::collections::HashMap;
use std::sync::LazyLock;

use laravel::db::{self, Values, col};
use serde_json::{Value, json};

use super::{Base, Row, batch_rows, pluck_text, summary, update_batch};
use crate::data_grid::GridRow;
use crate::data_transfer::error::sprintf;
use crate::data_transfer::import::STATE_PROCESSED;
use crate::data_transfer::source::php_string;
use crate::data_transfer::validator::{self, Rule};
use crate::models::data_transfer::ImportBatch;
use crate::support::core;
use crate::support::core::repositories::{RepositoryEntityUpdated, fill};
use crate::support::translator::trans;

/// The class `config('importers.customers.importer')` names.
pub const CLASS: &str = "Webkul\\DataTransfer\\Helpers\\Importers\\Customer\\Importer";

const CUSTOMER_REPOSITORY: &str = "Webkul\\Customer\\Repositories\\CustomerRepository";

pub const ERROR_EMAIL_NOT_FOUND_FOR_DELETE: &str = "email_not_found_to_delete";
pub const ERROR_DUPLICATE_EMAIL: &str = "duplicated_email";
pub const ERROR_DUPLICATE_PHONE: &str = "duplicated_phone";
pub const ERROR_INVALID_CUSTOMER_GROUP_CODE: &str = "customer_group_code_not_found";

/// `$messages`.
pub const MESSAGES: [(&str, &str); 4] = [
    (
        ERROR_EMAIL_NOT_FOUND_FOR_DELETE,
        "data_transfer::app.importers.customers.validation.errors.email-not-found",
    ),
    (
        ERROR_DUPLICATE_EMAIL,
        "data_transfer::app.importers.customers.validation.errors.duplicate-email",
    ),
    (
        ERROR_DUPLICATE_PHONE,
        "data_transfer::app.importers.customers.validation.errors.duplicate-phone",
    ),
    (
        ERROR_INVALID_CUSTOMER_GROUP_CODE,
        "data_transfer::app.importers.customers.validation.errors.invalid-customer-group",
    ),
];

/// `$validColumnNames`.
pub const VALID_COLUMN_NAMES: [&str; 7] = [
    "email",
    "customer_group_code",
    "first_name",
    "last_name",
    "phone",
    "gender",
    "date_of_birth",
];

/// `fileUniqueColumns()`.
pub const FILE_UNIQUE_COLUMNS: [(&str, &str); 2] = [("email", ERROR_DUPLICATE_EMAIL), ("phone", ERROR_DUPLICATE_PHONE)];

/// `Customer::$fillable`, the columns `CustomerRepository::update()` assigns.
const FILLABLE: [&str; 15] = [
    "first_name",
    "last_name",
    "gender",
    "date_of_birth",
    "email",
    "phone",
    "password",
    "api_token",
    "token",
    "customer_group_id",
    "channel_id",
    "subscribed_to_news_letter",
    "status",
    "is_verified",
    "is_suspended",
];

/// A customer group as `CustomerGroupRepository::all()` lists it.
struct CustomerGroup {
    id: i64,
    code: Value,
}

/// The customer importer's state: the groups, the emails and phones the file has used, and the
/// customers that exist (`Storage`).
pub struct Customers {
    customer_groups: Vec<CustomerGroup>,
    emails: Vec<Value>,
    phones: Vec<Value>,
    storage: HashMap<String, i64>,
}

impl Customers {
    /// `__construct()`, with `initCustomerGroups()`.
    pub async fn new() -> laravel::Result<Self> {
        let customer_groups = db::table("customer_groups")
            .select([col("id"), col("code")])
            .order_by(col("id").asc())
            .get::<GridRow>()
            .await?
            .into_iter()
            .map(|GridRow(row)| CustomerGroup {
                id: row.get("id").and_then(Value::as_i64).unwrap_or_default(),
                code: row.get("code").cloned().unwrap_or(Value::Null),
            })
            .collect();

        Ok(Self {
            customer_groups,
            emails: Vec::new(),
            phones: Vec::new(),
            storage: HashMap::new(),
        })
    }

    /// `prepareForValidation()`: `Storage::init()`.
    pub async fn prepare_for_validation(&mut self) -> laravel::Result<()> {
        self.storage.clear();

        self.load(&[]).await
    }

    /// `Storage::load($emails)`: the ids of the customers with the emails, or of every customer.
    async fn load(&mut self, emails: &[String]) -> laravel::Result<()> {
        let mut query = db::table("customers").select([col("id"), col("email")]);

        if !emails.is_empty() {
            query = query.filter(col("email").is_in(emails));
        }

        for GridRow(row) in query.get::<GridRow>().await? {
            self.storage.insert(
                php_string(row.get("email").unwrap_or(&Value::Null)),
                row.get("id").and_then(Value::as_i64).unwrap_or_default(),
            );
        }

        Ok(())
    }

    /// `isEmailExist($email)`.
    fn is_email_exist(&self, email: &Value) -> bool {
        self.storage.contains_key(&php_string(email))
    }

    fn group(&self, code: &Value) -> Option<&CustomerGroup> {
        self.customer_groups
            .iter()
            .find(|group| loosely_equal(&group.code, code))
    }

    /// `captureValidationState()`.
    pub fn capture_validation_state(&self) -> Value {
        json!({ "emails": self.emails, "phones": self.phones })
    }

    /// `restoreValidationState($state)`.
    pub fn restore_validation_state(&mut self, state: &Value) {
        self.emails = state["emails"].as_array().cloned().unwrap_or_default();
        self.phones = state["phones"].as_array().cloned().unwrap_or_default();
    }

    /// `validateRow($rowData, $rowNumber)`.
    pub fn validate_row(&mut self, base: &mut Base, row: &Row, row_number: i64) -> bool {
        if base.already_validated(row_number) {
            return !base.errors.is_row_invalid(row_number);
        }

        let null = Value::Null;
        let field = |key: &str| row.get(key).unwrap_or(&null);

        if base.is_delete() {
            if !self.is_email_exist(field("email")) {
                base.skip_row(row_number, ERROR_EMAIL_NOT_FOUND_FOR_DELETE, None, None);

                return false;
            }

            return true;
        }

        if self.group(field("customer_group_code")).is_none() {
            base.skip_row(
                row_number,
                ERROR_INVALID_CUSTOMER_GROUP_CODE,
                Some("customer_group_code"),
                None,
            );

            return false;
        }

        static DATE: LazyLock<regex::Regex> =
            LazyLock::new(|| regex::Regex::new(r"^\d{4}-\d{2}-\d{2}$").expect("valid pattern"));

        let rules = [
            ("customer_group_code", vec![Rule::Required]),
            ("first_name", vec![Rule::Required, Rule::String, Rule::Max(255.0)]),
            ("last_name", vec![Rule::Required, Rule::String, Rule::Max(255.0)]),
            (
                "gender",
                vec![
                    Rule::Required,
                    Rule::In(vec!["Male".to_owned(), "Female".to_owned(), "Other".to_owned()]),
                ],
            ),
            ("email", vec![Rule::Required, Rule::Email, Rule::Max(255.0)]),
            (
                "date_of_birth",
                vec![
                    Rule::Required,
                    Rule::DateFormat("Y-m-d"),
                    Rule::Before("today"),
                    Rule::Regex(&DATE),
                ],
            ),
            ("phone", vec![Rule::Nullable, Rule::Max(255.0), phone_number()]),
        ];

        for failure in validator::validate(row, &rules) {
            base.skip_row(
                row_number,
                &failure.code,
                Some(&failure.attribute),
                Some(&failure.message),
            );
        }

        let email = field("email").clone();

        if !self.emails.iter().any(|seen| loosely_equal(seen, &email)) {
            self.emails.push(email);
        } else {
            let message = sprintf(&trans(message_key(ERROR_DUPLICATE_EMAIL), &[]), &[&php_string(&email)]);

            base.skip_row(row_number, ERROR_DUPLICATE_EMAIL, Some("email"), Some(&message));
        }

        let phone = field("phone").clone();

        if !self.phones.iter().any(|seen| loosely_equal(seen, &phone)) {
            if crate::data_transfer::source::php_truthy(&phone) {
                self.phones.push(phone);
            }
        } else {
            let message = sprintf(&trans(message_key(ERROR_DUPLICATE_PHONE), &[]), &[&php_string(&phone)]);

            base.skip_row(row_number, ERROR_DUPLICATE_PHONE, Some("phone"), Some(&message));
        }

        !base.errors.is_row_invalid(row_number)
    }

    /// `importBatch($batch)`.
    pub async fn import_batch(&mut self, base: &mut Base, batch: &ImportBatch) -> laravel::Result<()> {
        if base.is_delete() {
            self.delete_customers(base, batch).await?;
        } else {
            self.save_customers_data(base, batch).await?;
        }

        update_batch(batch, STATE_PROCESSED, Some(summary(base))).await
    }

    /// `deleteCustomers($batch)`.
    async fn delete_customers(&mut self, base: &mut Base, batch: &ImportBatch) -> laravel::Result<()> {
        let rows = batch_rows(batch);

        self.load(&pluck_text(&rows, "email")).await?;

        let mut ids: Vec<i64> = Vec::new();

        for row in &rows {
            let email = row.get("email").unwrap_or(&Value::Null);

            if let Some(id) = self.storage.get(&php_string(email))
                && !ids.contains(id)
            {
                ids.push(*id);
            }
        }

        base.deleted_items_count = ids.len() as i64;

        db::table("customers").filter(col("id").is_in(&ids)).delete().await?;

        Ok(())
    }

    /// `saveCustomersData($batch)`: `prepareCustomers()` of every row, then `saveCustomers()`.
    async fn save_customers_data(&mut self, base: &mut Base, batch: &ImportBatch) -> laravel::Result<()> {
        let rows = batch_rows(batch);

        self.load(&pluck_text(&rows, "email")).await?;

        let channel_id = core::load().await?.current_channel().map(|channel| channel.id);

        let mut updates: Vec<(i64, Row)> = Vec::new();
        let mut inserts: Vec<(String, Row)> = Vec::new();

        for row in &rows {
            let group_id = self
                .group(row.get("customer_group_code").unwrap_or(&Value::Null))
                .map(|group| group.id);

            let mut attributes = row.clone();
            attributes.shift_remove("customer_group_code");
            attributes.insert("customer_group_id".to_owned(), json!(group_id));
            attributes.insert("channel_id".to_owned(), json!(channel_id));

            let email = php_string(row.get("email").unwrap_or(&Value::Null));

            match self.storage.get(&email) {
                Some(id) => match updates.iter_mut().find(|(existing, _)| existing == id) {
                    Some((_, existing)) => *existing = attributes,
                    None => updates.push((*id, attributes)),
                },
                None => match inserts.iter_mut().find(|(existing, _)| *existing == email) {
                    Some((_, existing)) => *existing = attributes,
                    None => inserts.push((email, attributes)),
                },
            }
        }

        if !updates.is_empty() {
            base.updated_items_count += updates.len() as i64;

            for (id, attributes) in updates {
                let values = fill::fillable(&Value::Object(attributes), &FILLABLE).set("updated_at", laravel::now());

                db::table("customers").filter(col("id").eq(id)).update(values).await?;

                RepositoryEntityUpdated {
                    repository: CUSTOMER_REPOSITORY,
                    id: u64::try_from(id).unwrap_or_default(),
                }
                .dispatch()
                .await?;
            }
        }

        if !inserts.is_empty() {
            base.created_items_count += inserts.len() as i64;

            let rows: Vec<Values> = inserts
                .into_iter()
                .map(|(_, attributes)| {
                    attributes
                        .iter()
                        .fold(Values::new(), |values, (column, value)| {
                            fill::set(values, column, value)
                        })
                        .set("created_at", laravel::now())
                        .set("updated_at", laravel::now())
                })
                .collect();

            db::table("customers").insert(rows).await?;
        }

        Ok(())
    }
}

/// `duplicateValueMessage($column, $value, $context)`.
pub fn duplicate_value_message(column: &str, value: &str) -> String {
    let code = if column == "email" {
        ERROR_DUPLICATE_EMAIL
    } else {
        ERROR_DUPLICATE_PHONE
    };

    sprintf(&trans(message_key(code), &[]), &[value])
}

fn message_key(code: &str) -> &'static str {
    MESSAGES
        .iter()
        .find(|(message_code, _)| *message_code == code)
        .map(|(_, key)| *key)
        .unwrap_or_default()
}

/// `new PhoneNumber`.
fn phone_number() -> Rule {
    static PATTERN: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"^\+?[\s(]*\d[\d\s.\-()]*$").expect("valid pattern"));

    Rule::Object {
        class: "Webkul\\Core\\Rules\\PhoneNumber",
        passes: |value| PATTERN.is_match(value),
        message: "core::validation.phone-number",
    }
}

/// PHP 8's loose `==` between two scalars, as `in_array()` and `where()` compare them.
pub fn loosely_equal(left: &Value, right: &Value) -> bool {
    use crate::data_transfer::validator::is_numeric;

    match (left, right) {
        (Value::Null, Value::Null) => true,
        (Value::Null, other) | (other, Value::Null) => !crate::data_transfer::source::php_truthy(other),
        (Value::Bool(flag), other) | (other, Value::Bool(flag)) => {
            *flag == crate::data_transfer::source::php_truthy(other)
        }
        (Value::String(left), Value::String(right)) => {
            if is_numeric(&Value::String(left.clone())) && is_numeric(&Value::String(right.clone())) {
                left.trim().parse::<f64>().ok() == right.trim().parse::<f64>().ok()
            } else {
                left == right
            }
        }
        (Value::Number(number), Value::String(text)) | (Value::String(text), Value::Number(number)) => {
            if is_numeric(&Value::String(text.clone())) {
                number.as_f64() == text.trim().parse::<f64>().ok()
            } else {
                php_string(&Value::Number(number.clone())) == *text
            }
        }
        (Value::Number(left), Value::Number(right)) => left.as_f64() == right.as_f64(),
        (left, right) => left == right,
    }
}
