//! `Webkul\Shop\Http\Controllers\Customer\CustomerController`: the account page, the profile
//! (shown, edited and deleted) and the customer's reviews.

use crate::support::views::composed as view;
use laravel::http::UploadedFile;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest, ValidationError};
use serde_json::{Value, json};

use super::super::input;
use super::signed_in_customer;
use crate::customer::accounts::have_active_orders;
use crate::customer::events::{CustomerPasswordUpdated, CustomerUpdated};
use crate::http::validation::{Mimes, check, forget_blank_fields, validate};
use crate::models::core::SubscribersList;
use crate::models::customer::Customer;
use crate::models::product::ProductReview;
use crate::product::data::is_empty;
use crate::shop::mail::customer::customer_view_data;
use crate::support::core::{self, config::display};
use crate::support::routes;
use crate::support::translator::trans;
use crate::support::views::pagination::pagination_data;
use crate::support::views::product_image::with_base_image;

/// The customer as the account views read the model: with its `name` and `image_url`.
async fn customer_data(customer: &Customer) -> laravel::Result<Value> {
    let mut data = customer_view_data(customer)?;
    data["image_url"] = match customer.image.as_deref().filter(|image| !image.is_empty()) {
        Some(image) => json!(laravel::storage::url(image).await?),
        None => Value::Null,
    };

    Ok(data)
}

/// `shop.customers.account.index`.
pub async fn account() -> laravel::Result<Response> {
    Ok(view("shop.customers.account.index", ()).into_response())
}

/// `shop.customers.account.profile.index`.
pub async fn index(session: Session) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;

    Ok(view(
        "shop.customers.account.profile.index",
        json!({ "customer": customer_data(&customer).await? }),
    )
    .into_response())
}

/// `shop.customers.account.profile.edit`.
pub async fn edit(session: Session) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;

    Ok(view(
        "shop.customers.account.profile.edit",
        json!({ "customer": customer_data(&customer).await? }),
    )
    .into_response())
}

/// The profile images the form uploads as `image[]`, validated as `image.*`.
#[laravel::input]
pub struct ProfileImages {
    image: Option<Vec<Option<UploadedFile>>>,
}

impl ValidatesRequest for ProfileImages {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    /// `image.*`: `mimes:bmp,jpeg,jpg,png,webp`, named by the profile image label.
    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(rules
            .nullable("image")
            .nullable_items("image")
            .each_value("image", [Rule::custom(Mimes(&["bmp", "jpeg", "jpg", "png", "webp"]))])
            .item_label(
                "image",
                trans("shop::app.components.layouts.account.profile-image", &[]),
            ))
    }
}

/// `ProfileRequest`: the profile of the signed in customer, whose email and phone no other
/// customer may hold (the email only on the customer's channel), and its uploaded images.
async fn validate_profile(
    request: &mut Request,
    input: &Value,
    customer: &Customer,
) -> laravel::Result<Vec<UploadedFile>> {
    let id = customer.id;
    let channel_id = customer
        .channel_id
        .map_or_else(String::new, |channel_id| channel_id.to_string());

    let email = format!("max:255|email|unique:customers,email,{id},id,channel_id,{channel_id}");
    let phone = format!("required|max:255|phone_number|unique:customers,phone,{id}");

    let mut errors = check(
        input,
        &[
            ("first_name", "required|max:255"),
            ("last_name", "required|max:255"),
            ("gender", "required|in:Other,Male,Female"),
            ("date_of_birth", "date|before:today"),
            ("email", &email),
            ("new_password", "confirmed|min:6|required_with:current_password"),
            ("new_password_confirmation", "required_with:new_password"),
            ("current_password", "required_with:new_password"),
            ("image", "array"),
            ("phone", &phone),
            ("subscribed_to_news_letter", "nullable"),
        ],
        &[],
    )
    .await?;

    // A scalar `image` already failed `array`; only a list (or uploads, which the input leaves
    // out) holds files to check.
    let mut images = Vec::new();
    if matches!(input.get("image"), None | Some(Value::Array(_) | Value::Object(_))) {
        forget_blank_fields(request, &["image"]);

        match request.validate::<ProfileImages>().await {
            Ok(uploads) => images = uploads.image.unwrap_or_default().into_iter().flatten().collect(),
            Err(ValidationError::Invalid(upload_errors)) => {
                for (field, messages) in upload_errors.errors() {
                    for message in messages {
                        errors.add(field.clone(), message.clone());
                    }
                }
            }
            Err(ValidationError::Failed(error)) => return Err(error),
        }
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok(images)
}

/// `shop.customers.account.profile.update`.
pub async fn update(session: Session, mut request: Request) -> laravel::Result<Response> {
    let input = input();
    let customer = signed_in_customer(&session).await?;

    let images = validate_profile(&mut request, &input, &customer).await?;

    let validated = |key: &str| input.get(key).filter(|value| !value.is_null());

    let mut password_changed = false;
    let mut password = customer.password.clone();

    if let Some(current_password) = validated("current_password").filter(|value| !is_empty(value)) {
        let stored = customer.password.clone().unwrap_or_default();

        if !laravel::hash::check(display(current_password), stored).await {
            session.flash(
                "warning",
                trans("shop::app.customers.account.profile.index.unmatched", &[]),
            );

            return Ok(Redirect::back().into_response());
        }

        password_changed = true;
        password = Some(
            laravel::hash::make(display(&input["new_password"]))
                .await?
                .into_string(),
        );
    }

    let date_of_birth = validated("date_of_birth")
        .filter(|value| !is_empty(value))
        .and_then(|value| display(value).parse::<laravel::time::civil::Date>().ok());
    let subscribed = validated("subscribed_to_news_letter").is_some();

    let mut customer = customer;
    let email = validated("email").map(display).or_else(|| customer.email.clone());

    update!(customer {
        first_name: display(&input["first_name"]),
        last_name: display(&input["last_name"]),
        gender: Some(display(&input["gender"])),
        date_of_birth: date_of_birth,
        email: email.clone(),
        phone: Some(display(&input["phone"])),
        password: password,
        subscribed_to_news_letter: subscribed,
    })
    .await?;

    if password_changed {
        CustomerPasswordUpdated {
            customer: customer.clone(),
        }
        .dispatch()
        .await?;
    }

    CustomerUpdated {
        customer: customer.clone(),
    }
    .dispatch()
    .await?;

    let subscription = SubscribersList::query()
        .filter(SubscribersList::email.eq(email.clone().unwrap_or_default()))
        .first()
        .await?;

    match subscription {
        Some(mut subscription) => {
            update!(subscription {
                customer_id: Some(customer.id),
                is_subscribed: subscribed,
            })
            .await?;
        }
        None if subscribed => {
            let channel_id = core::load()
                .await?
                .current_channel()
                .map(|channel| channel.id)
                .unwrap_or_default();

            create!(SubscribersList {
                email: email.unwrap_or_default(),
                customer_id: Some(customer.id),
                channel_id: channel_id,
                is_subscribed: true,
                token: Some(uniqid()),
            })
            .await?;
        }
        None => {}
    }

    // `uploadImages`: each upload replaces the stored image; without one, an `image` in the
    // form drops it.
    if !images.is_empty() {
        for image in images {
            if let Some(stored) = customer.image.clone().filter(|stored| !stored.is_empty()) {
                laravel::storage::delete(&stored).await?;
            }

            let path = image.store(format!("customer/{}", customer.id)).await?;
            update!(customer { image: Some(path) }).await?;
        }
    } else if input.get("image").is_some() {
        if let Some(image) = customer.image.clone().filter(|image| !image.is_empty()) {
            laravel::storage::delete(&image).await?;
        }

        update!(customer { image: None }).await?;
    }

    session.flash(
        "success",
        trans("shop::app.customers.account.profile.index.edit-success", &[]),
    );

    Ok(routes::redirect("shop.customers.account.profile.index")?.into_response())
}

/// `shop.customers.account.profile.destroy`: the account deleted, once the password matches and
/// no order is still open.
pub async fn destroy(session: Session) -> laravel::Result<Response> {
    let input = input();

    validate(&input, &[("password", "required")]).await?;

    let customer = signed_in_customer(&session).await?;

    let deleted = async {
        let stored = customer.password.clone().unwrap_or_default();

        if !laravel::hash::check(display(&input["password"]), stored).await {
            session.flash(
                "error",
                trans("shop::app.customers.account.profile.index.wrong-password", &[]),
            );

            return laravel::Result::<Response>::Ok(Redirect::back().into_response());
        }

        if have_active_orders(&customer).await? {
            session.flash(
                "error",
                trans("shop::app.customers.account.profile.index.order-pending", &[]),
            );

            return Ok(routes::redirect("shop.customers.account.profile.index")?.into_response());
        }

        Customer::query().filter(Customer::id.eq(customer.id)).delete().await?;

        session.flash(
            "success",
            trans("shop::app.customers.account.profile.index.delete-success", &[]),
        );

        Ok(routes::redirect("shop.customer.session.index")?.into_response())
    };

    match deleted.await {
        Ok(response) => Ok(response),
        Err(_) => {
            session.flash(
                "error",
                trans("shop::app.customers.account.profile.index.delete-failed", &[]),
            );

            Ok(routes::redirect("shop.customers.account.profile.index")?.into_response())
        }
    }
}

/// `shop.customers.account.reviews.index`: the customer's reviews, five to a page, with their
/// products.
pub async fn reviews(session: Session) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;

    let reviews = ProductReview::query()
        .filter(ProductReview::customer_id.eq(Some(customer.id as i32)))
        .with(ProductReview::product)
        .paginate(5)
        .await?;

    let mut data = Vec::with_capacity(reviews.items().len());
    for review in reviews.items() {
        let mut value = serde_json::to_value(review)?;
        if let Some(product) = review.product.try_loaded() {
            let mut product_data = serde_json::to_value(product)?;
            product_data["url_key"] = product.attribute_value("url_key").await?;
            value["product"] = with_base_image(product, product_data).await?;
        }
        data.push(value);
    }

    Ok(view(
        "shop.customers.account.reviews.index",
        json!({ "reviews": data, "reviewsPagination": pagination_data(&reviews) }),
    )
    .into_response())
}

/// `uniqid()`: the current time in microseconds, as 13 hex digits.
fn uniqid() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();

    format!("{:08x}{:05x}", now.as_secs(), now.subsec_micros())
}
