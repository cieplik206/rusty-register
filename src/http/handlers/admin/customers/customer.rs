//! Port of `Webkul\Admin\Http\Controllers\Customers\CustomerController`.

use laravel::db::{self, Values, col};
use laravel::mail;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::civil;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde_json::{Map, Value, json};

use crate::admin::data_grids::customers::customer::CustomerDataGrid;
use crate::admin::data_grids::customers::view::{InvoiceDataGrid, OrderDataGrid, ReviewDataGrid};
use crate::admin::mail::NewCustomerNotification;
use crate::data_grid::GridResponse;
use crate::events::{CustomerCreated, CustomerDeleted, CustomerNoteCreated, CustomerUpdated};
use crate::http::auth::customer::SESSION_KEY;
use crate::http::handlers::admin::catalog::{MassDestroyRequest, MassUpdateRequest, request_all};
use crate::http::handlers::admin::settings::datagrid;
use crate::http::validation::forget_blank_fields;
use crate::models::customer::{Customer, CustomerAddress, CustomerGroup, CustomerNote};
use crate::models::product::ProductReview;
use crate::models::sales::{Invoice, Order};
use crate::support::core::config::{display, is_truthy};
use crate::support::core::repositories::fill;
use crate::support::core::rules::PhoneNumber;
use crate::support::translator::trans;
use crate::support::views::core_object::channel_json;
use crate::support::views::countries::share_countries;
use crate::support::{core, php, routes, storage};

/// The columns of a customer the store and update requests may set.
const FILLABLE: &[&str] = &[
    "first_name",
    "last_name",
    "gender",
    "email",
    "date_of_birth",
    "phone",
    "customer_group_id",
    "channel_id",
    "status",
    "is_suspended",
];

/// `$customer->name`.
pub fn customer_name(customer: &Customer) -> String {
    format!(
        "{} {}",
        php::ucfirst(&customer.first_name),
        php::ucfirst(&customer.last_name)
    )
}

/// `$customer->toArray()`: the columns with the `image_url` it appends.
pub fn customer_data(customer: &Customer) -> laravel::Result<Map<String, Value>> {
    let mut data = match serde_json::to_value(customer)? {
        Value::Object(data) => data,
        _ => Map::new(),
    };

    data.insert(
        "image_url".to_owned(),
        customer
            .image
            .as_deref()
            .map_or(Value::Null, |image| json!(storage::url(image))),
    );

    Ok(data)
}

/// `request()->only($keys)` of the present keys, with `Customer`'s mutators turning an empty
/// `phone` or `date_of_birth` into null.
fn only(keys: &[&str]) -> Values {
    let mut input = request_all();

    for key in ["phone", "date_of_birth"] {
        if input.get(key).is_some_and(|value| value == "") {
            input.insert(key.to_owned(), Value::Null);
        }
    }

    fill::fillable(&Value::Object(input), keys)
}

/// The groups a customer may be put in: every group but `guest`.
async fn assignable_groups() -> laravel::Result<Vec<CustomerGroup>> {
    CustomerGroup::query()
        .filter(CustomerGroup::code.ne("guest"))
        .get()
        .await
}

/// The sum of `base_grand_total_invoiced` over the customer's orders that are neither canceled nor
/// closed, as `sum()` returns it: the database's decimal, or `0` when there is none.
async fn revenue(customer_id: u32) -> laravel::Result<Value> {
    let sum = db::table("orders")
        .filter(col("customer_id").eq(customer_id))
        .filter(col("status").is_not_in([Order::STATUS_CANCELED, Order::STATUS_CLOSED]))
        .sum::<Decimal>("base_grand_total_invoiced")
        .await?;

    Ok(sum.map_or(json!(0), |sum| json!(sum.to_string())))
}

/// `$customerRepository->haveActiveOrders($customer)`: an order of the customer is pending or
/// processing.
async fn have_active_orders(customer_id: u32) -> laravel::Result<bool> {
    Order::query()
        .filter(Order::customer_id.eq(customer_id))
        .filter(Order::status.is_in([Order::STATUS_PENDING, Order::STATUS_PROCESSING]))
        .exists()
        .await
}

/// `admin.customers.customers.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        let input = Value::Object(core::current().request().input.clone());

        let GridResponse::Json(mut payload) = CustomerDataGrid::data_grid().await?.process(input).await? else {
            return datagrid(CustomerDataGrid::data_grid().await?).await;
        };

        if let Some(records) = payload["records"].as_array_mut() {
            for record in records {
                let customer_id = display(&record["customer_id"]).parse::<u32>().unwrap_or_default();
                record["revenue"] = revenue(customer_id).await?;
            }
        }

        return Ok(Json(payload).into_response());
    }

    let core = core::current();
    let channels: Vec<Value> = core
        .all_channels()
        .iter()
        .map(|channel| channel_json(&core, channel))
        .collect();

    Ok(crate::admin_ui::page(
        "admin.customers.customers.index",
        json!({ "channels": channels, "groups": assignable_groups().await? }),
    )
    .into_response())
}

#[laravel::input]
pub struct StoreCustomer {
    #[validate(required, max_length(255))]
    first_name: String,
    #[validate(required, max_length(255))]
    last_name: String,
    #[validate(required)]
    gender: String,
    #[validate(required)]
    channel_id: u32,
    #[validate(required, max_length(255))]
    email: String,
    #[validate(before_today)]
    date_of_birth: Option<civil::Date>,
    #[validate(unique(Customer::phone), PhoneNumber, max_length(255))]
    phone: Option<String>,
}

impl ValidatesRequest for StoreCustomer {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(rules.field(
            "email",
            [Rule::unique(Customer::email).filter(Customer::channel_id.eq(self.channel_id))],
        ))
    }
}

/// `admin.customers.customers.store`: a verified customer with a generated password, mailed to
/// them when the store asks for it.
pub async fn store(mut request: Request) -> laravel::Result<Response> {
    forget_blank_fields(&mut request, &["date_of_birth"]);
    request.validate::<StoreCustomer>().await?;

    let password = laravel::str::password(16);

    let id = db::table("customers")
        .insert_get_id(
            only(&FILLABLE[..8])
                .set("password", laravel::hash::make(password.clone()).await?.into_string())
                .set("is_verified", true)
                .set("created_at", laravel::now().timestamp())
                .set("updated_at", laravel::now().timestamp()),
            "id",
        )
        .await?;

    let customer = Customer::find_or_fail(u32::try_from(id).unwrap_or_default()).await?;

    if is_truthy(
        &core::current()
            .config_data("emails.general.notifications.emails.general.notifications.customer_account_credentials"),
    ) && let Err(error) = mail::queue(NewCustomerNotification {
        customer: customer.clone(),
        password,
    })
    .await
    {
        tracing::error!("{error}");
    }

    CustomerCreated {
        customer: customer.clone(),
    }
    .dispatch()
    .await?;

    Ok(Json(json!({
        "data": customer_data(&customer)?,
        "message": trans("admin::app.customers.customers.index.create.create-success", &[]),
    }))
    .into_response())
}

#[laravel::input]
pub struct UpdateCustomer {
    #[validate(required, max_length(255))]
    first_name: String,
    #[validate(required, max_length(255))]
    last_name: String,
    #[validate(required)]
    gender: String,
    #[validate(required, max_length(255))]
    email: String,
    #[validate(before_today)]
    date_of_birth: Option<civil::Date>,
    #[validate(PhoneNumber, max_length(255))]
    phone: Option<String>,
}

impl ValidatesRequest for UpdateCustomer {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let id: u32 = request
            .current_route()
            .and_then(|route| route.param("id"))
            .and_then(|id| id.parse().ok())
            .unwrap_or_default();
        let customer = Customer::find_or_fail(id).await?;

        let email = Rule::unique(Customer::email).ignore(id);
        let email = match customer.channel_id {
            Some(channel_id) => email.filter(Customer::channel_id.eq(channel_id)),
            None => email.filter(Customer::channel_id.is_null()),
        };

        Ok(rules
            .field("email", [email])
            .field("phone", [Rule::unique(Customer::phone).ignore(id)]))
    }
}

/// `admin.customers.customers.update`.
pub async fn update(Params(id): Params<u32>, mut request: Request) -> laravel::Result<Response> {
    Customer::find_or_fail(id).await?;

    forget_blank_fields(&mut request, &["date_of_birth"]);
    request.validate::<UpdateCustomer>().await?;

    let mut values = only(&[
        "first_name",
        "last_name",
        "gender",
        "email",
        "date_of_birth",
        "phone",
        "customer_group_id",
        "status",
        "is_suspended",
    ]);
    values = values.set("updated_at", laravel::now().timestamp());

    db::table("customers").filter(col("id").eq(id)).update(values).await?;

    let customer = Customer::find_or_fail(id).await?;

    CustomerUpdated {
        customer: customer.clone(),
    }
    .dispatch()
    .await?;

    let group = match customer.customer_group_id {
        Some(group_id) => CustomerGroup::find(group_id).await?,
        None => None,
    };

    Ok(Json(json!({
        "message": trans("admin::app.customers.customers.update-success", &[]),
        "data": {
            "customer": customer_data(&customer)?,
            "group": group,
        },
    }))
    .into_response())
}

/// `admin.customers.customers.delete`: refused while the customer has an order pending or
/// processing.
pub async fn destroy(session: Session, Params(id): Params<u32>) -> laravel::Result<Redirect> {
    let customer = Customer::find_or_fail(id).await?;

    if have_active_orders(customer.id).await? {
        session.flash(
            "error",
            trans("admin::app.customers.customers.delete-pending-order-error", &[]),
        );
    } else {
        db::table("customers")
            .filter(col("id").eq(customer.id))
            .delete()
            .await?;

        session.flash("success", trans("admin::app.customers.customers.delete-success", &[]));
    }

    routes::redirect("admin.customers.customers.index")
}

/// `admin.customers.customers.login_as_customer`: the storefront session becomes the customer's.
pub async fn login_as_customer(session: Session, Params(id): Params<u32>) -> laravel::Result<Redirect> {
    let customer = Customer::find_or_fail(id).await?;

    session.put(SESSION_KEY, customer.id);
    session.regenerate()?;

    session.flash(
        "success",
        trans(
            "admin::app.customers.customers.index.login-message",
            &[("customer_name", &customer_name(&customer))],
        ),
    );

    routes::redirect("shop.customers.account.profile.index")
}

#[laravel::input]
#[validate(anyone)]
pub struct StoreNote {
    #[validate(required)]
    note: String,
    customer_notified: Option<Value>,
}

/// `admin.customer.note.store`.
pub async fn store_notes(
    session: Session,
    Params(id): Params<u32>,
    Valid(form): Valid<StoreNote>,
) -> laravel::Result<Redirect> {
    let customer_notified = form.customer_notified.as_ref().is_some_and(is_truthy);

    let note = laravel::model::create!(CustomerNote {
        customer_id: id,
        note: form.note,
        customer_notified: customer_notified,
    })
    .await?;

    CustomerNoteCreated { note }.dispatch().await?;

    session.flash(
        "success",
        trans("admin::app.customers.customers.view.note-created-success", &[]),
    );

    Ok(Redirect::to(routes::url(
        "admin.customers.customers.view",
        vec![id.into()],
    )?))
}

/// `admin.customers.customers.view`: the customer with their addresses, group, orders, invoices,
/// reviews and notes, or one of the page's grids.
pub async fn show(Params(id): Params<u32>, request: Request) -> laravel::Result<Response> {
    let customer = Customer::find_or_fail(id).await?;

    if request.ajax() {
        let input = request_all();

        match input.get("type").map(display).as_deref() {
            Some("orders") => return datagrid(OrderDataGrid::data_grid(id)).await,
            Some("invoices") => return datagrid(InvoiceDataGrid::data_grid(id)).await,
            Some("reviews") => return datagrid(ReviewDataGrid::data_grid(id)).await,
            _ => {}
        }
    }

    let mut data = customer_data(&customer)?;

    let addresses = CustomerAddress::query()
        .filter(CustomerAddress::customer_id.eq(id))
        .filter(CustomerAddress::address_type.eq(CustomerAddress::ADDRESS_TYPE))
        .get()
        .await?;
    data.insert("addresses".to_owned(), serde_json::to_value(addresses)?);

    let group = match customer.customer_group_id {
        Some(group_id) => CustomerGroup::find(group_id).await?,
        None => None,
    };
    data.insert("group".to_owned(), serde_json::to_value(group)?);

    let orders = Order::query().filter(Order::customer_id.eq(id)).get().await?;
    let order_ids: Vec<u32> = orders.iter().map(|order| order.id).collect();
    data.insert("orders".to_owned(), serde_json::to_value(&orders)?);

    let invoices = if order_ids.is_empty() {
        Vec::new()
    } else {
        Invoice::query()
            .filter(Invoice::order_id.is_in(order_ids.iter().copied().map(Some)))
            .get()
            .await?
    };
    data.insert("invoices".to_owned(), serde_json::to_value(invoices)?);

    let reviews = ProductReview::query()
        .filter(ProductReview::customer_id.eq(i32::try_from(id).unwrap_or_default()))
        .get()
        .await?;
    data.insert("reviews".to_owned(), serde_json::to_value(reviews)?);

    let notes = CustomerNote::query()
        .filter(CustomerNote::customer_id.eq(id))
        .get()
        .await?;
    data.insert("notes".to_owned(), serde_json::to_value(notes)?);

    data.insert("revenue".to_owned(), revenue(id).await?);

    share_countries().await?;

    Ok(crate::admin_ui::page(
        "admin.customers.customers.view",
        json!({ "customer": data, "groups": assignable_groups().await? }),
    )
    .into_response())
}

/// `admin.customers.customers.search`: ten customers a page whose email or name holds the query,
/// newest first, as `LengthAwarePaginator::toArray()`.
pub async fn search() -> laravel::Result<Json<Value>> {
    let input = request_all();
    let query = routes::urldecode(&display(input.get("query").unwrap_or(&Value::Null)));
    let like = format!("%{query}%");

    let matches = || {
        Customer::query().filter(
            col("email").like(like.clone())
                | col("first_name").like(like.clone())
                | col("last_name").like(like.clone()),
        )
    };

    let per_page = 10_u64;
    let current_page = input
        .get("page")
        .and_then(|page| display(page).parse::<u64>().ok())
        .filter(|page| *page > 0)
        .unwrap_or(1);

    let total = matches().count().await?;
    let customers = matches()
        .order_by(Customer::created_at.desc())
        .offset((current_page - 1) * per_page)
        .limit(per_page)
        .get()
        .await?;

    let mut data = Vec::with_capacity(customers.len());

    for customer in &customers {
        data.push(Value::Object(customer_data(customer)?));
    }

    let last_page = total.div_ceil(per_page).max(1);
    let (from, to) = if data.is_empty() {
        (Value::Null, Value::Null)
    } else {
        (
            json!((current_page - 1) * per_page + 1),
            json!((current_page - 1) * per_page + data.len() as u64),
        )
    };

    Ok(Json(json!({
        "current_page": current_page,
        "data": data,
        "from": from,
        "last_page": last_page,
        "per_page": per_page,
        "to": to,
        "total": total,
    })))
}

/// `admin.customers.customers.mass_update`: the status of every customer named.
pub async fn mass_update(Valid(form): Valid<MassUpdateRequest>) -> laravel::Result<Json<Value>> {
    for id in form.indices {
        db::table("customers")
            .filter(col("id").eq(id))
            .update(fill::set(Values::new(), "status", &form.value).set("updated_at", laravel::now().timestamp()))
            .await?;

        if let Some(customer) = Customer::find(id).await? {
            CustomerUpdated { customer }.dispatch().await?;
        }
    }

    Ok(Json(json!({
        "message": trans("admin::app.customers.customers.index.datagrid.update-success", &[]),
    })))
}

/// `admin.customers.customers.mass_delete`: none is deleted while any of them has an order pending
/// or processing.
pub async fn mass_destroy(Valid(form): Valid<MassDestroyRequest>) -> laravel::Result<Response> {
    let customers = Customer::query()
        .filter(Customer::id.is_in(form.indices.iter().copied()))
        .get()
        .await?;

    for customer in &customers {
        if have_active_orders(customer.id).await? {
            return Ok((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "message": trans("admin::app.customers.customers.index.datagrid.order-pending", &[]),
                })),
            )
                .into_response());
        }
    }

    for customer in customers {
        db::table("customers")
            .filter(col("id").eq(customer.id))
            .delete()
            .await?;

        CustomerDeleted { customer }.dispatch().await?;
    }

    Ok(Json(json!({
        "message": trans("admin::app.customers.customers.index.datagrid.delete-success", &[]),
    }))
    .into_response())
}
