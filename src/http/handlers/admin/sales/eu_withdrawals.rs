//! Port of `Webkul\Admin\Http\Controllers\Sales\EUWithdrawalController`.

use laravel::mail;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Map, Value, json};

use crate::admin::data_grids::sales::eu_withdrawals::EUWithdrawalDataGrid;
use crate::eu_withdrawal::WithdrawalStatus;
use crate::http::handlers::admin::settings::datagrid;
use crate::models::customer::Customer;
use crate::models::eu_withdrawal::Withdrawal;
use crate::models::sales::Order;
use crate::models::user::Admin;
use crate::shop::mail::customer::WithdrawalConfirmation;
use crate::support::core::Core;
use crate::support::translator::{self, trans};
use crate::support::views::core_object::channel_json;
use crate::support::{core, php, routes};

/// `$timestamp->format('d M Y, H:i T')`, null for no timestamp.
fn formatted(timestamp: Option<Timestamp>) -> Value {
    timestamp
        .and_then(|timestamp| php::parse_date(&timestamp.to_string()))
        .map_or(Value::Null, |date| json!(php::date("d M Y, H:i T", &date)))
}

/// The admin of the id, as `declinedBy` and `refundedBy` load them.
async fn admin(id: Option<u32>) -> laravel::Result<Value> {
    Ok(match id {
        Some(id) => serde_json::to_value(Admin::find(id).await?)?,
        None => Value::Null,
    })
}

/// The withdrawal with its `order`, `customer`, `channel`, `declinedBy` and `refundedBy`, its
/// timestamps formatted and the class of its status badge.
async fn withdrawal_data(core: &Core, withdrawal: &Withdrawal) -> laravel::Result<Value> {
    let mut data = match serde_json::to_value(withdrawal)? {
        Value::Object(data) => data,
        _ => Map::new(),
    };

    data.insert(
        "order".to_owned(),
        serde_json::to_value(Order::find(withdrawal.order_id).await?)?,
    );
    data.insert(
        "customer".to_owned(),
        match withdrawal.customer_id {
            Some(customer_id) => serde_json::to_value(Customer::find(customer_id).await?)?,
            None => Value::Null,
        },
    );
    data.insert(
        "channel".to_owned(),
        core.all_channels()
            .iter()
            .find(|channel| channel.id == withdrawal.channel_id)
            .map_or(Value::Null, |channel| channel_json(core, channel)),
    );
    data.insert("declinedBy".to_owned(), admin(withdrawal.declined_by_user_id).await?);
    data.insert("refundedBy".to_owned(), admin(withdrawal.refunded_by_user_id).await?);

    for (key, timestamp) in [
        ("received_at", Some(withdrawal.received_at)),
        ("confirmation_sent_at", withdrawal.confirmation_sent_at),
        ("declined_at", withdrawal.declined_at),
        ("refunded_at", withdrawal.refunded_at),
        ("final_confirmation_sent_at", withdrawal.final_confirmation_sent_at),
    ] {
        data.insert(format!("{key}_formatted"), formatted(timestamp));
    }

    data.insert(
        "status_badge".to_owned(),
        json!(match withdrawal.status.as_str() {
            WithdrawalStatus::RECEIVED => "bg-amber-100 text-amber-800 dark:bg-amber-900/40 dark:text-amber-200",
            WithdrawalStatus::REFUNDED =>
                "bg-emerald-100 text-emerald-800 dark:bg-emerald-900/40 dark:text-emerald-200",
            WithdrawalStatus::DECLINED => "bg-red-100 text-red-800 dark:bg-red-900/40 dark:text-red-200",
            _ => "bg-gray-100 text-gray-800 dark:bg-gray-700 dark:text-gray-200",
        }),
    );

    Ok(Value::Object(data))
}

fn back_to(id: u64) -> laravel::Result<Redirect> {
    Ok(Redirect::to(routes::url(
        "admin.sales.eu_withdrawals.view",
        vec![id.into()],
    )?))
}

/// The id of the admin signed in.
fn admin_id() -> Option<u32> {
    core::try_current().and_then(|core| core.admin()).map(|admin| admin.id)
}

/// `admin.sales.eu_withdrawals.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(EUWithdrawalDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.sales.eu-withdrawals.index", json!({})).into_response())
}

/// `admin.sales.eu_withdrawals.view`.
pub async fn show(Params(id): Params<u64>) -> laravel::Result<Response> {
    let withdrawal = Withdrawal::find_or_fail(id).await?;
    let core = core::current();

    Ok(crate::admin_ui::page(
        "admin.sales.eu-withdrawals.view",
        json!({ "withdrawal": withdrawal_data(&core, &withdrawal).await? }),
    )
    .into_response())
}

#[laravel::input]
#[validate(anyone)]
pub struct Decline {
    #[validate(required, max_length(500))]
    declined_reason: String,
}

/// `admin.sales.eu_withdrawals.decline`: declined, any refund recorded before cleared.
pub async fn decline(
    session: Session,
    Params(id): Params<u64>,
    Valid(form): Valid<Decline>,
) -> laravel::Result<Redirect> {
    let mut withdrawal = Withdrawal::find_or_fail(id).await?;

    update!(withdrawal {
        status: WithdrawalStatus::DECLINED.to_owned(),
        declined_at: Some(laravel::now().timestamp()),
        declined_reason: Some(form.declined_reason),
        declined_by_user_id: admin_id(),
        refunded_at: None::<Timestamp>,
        refunded_by_user_id: None::<u32>,
        refund_note: None::<String>,
    })
    .await?;

    session.flash("success", trans("admin::app.eu-withdrawal.flash.declined", &[]));

    back_to(id)
}

#[laravel::input]
#[validate(anyone)]
pub struct MarkRefunded {
    #[validate(max_length(500))]
    refund_note: Option<String>,
}

/// `admin.sales.eu_withdrawals.mark_refunded`: refunded, any decline recorded before cleared.
pub async fn mark_refunded(
    session: Session,
    Params(id): Params<u64>,
    Valid(form): Valid<MarkRefunded>,
) -> laravel::Result<Redirect> {
    let mut withdrawal = Withdrawal::find_or_fail(id).await?;

    update!(withdrawal {
        status: WithdrawalStatus::REFUNDED.to_owned(),
        refunded_at: Some(laravel::now().timestamp()),
        refund_note: form.refund_note,
        refunded_by_user_id: admin_id(),
        declined_at: None::<Timestamp>,
        declined_reason: None::<String>,
        declined_by_user_id: None::<u32>,
    })
    .await?;

    session.flash("success", trans("admin::app.eu-withdrawal.flash.refunded", &[]));

    back_to(id)
}

/// `sendConfirmation()`: the confirmation mailed now, in the locale the customer withdrew in.
async fn send_confirmation(withdrawal: &Withdrawal) -> laravel::Result<()> {
    let previous_locale = translator::locale();
    translator::set_locale(withdrawal.locale.clone());

    let result = match WithdrawalConfirmation::new(withdrawal).await {
        Ok(confirmation) => mail::send(confirmation).await.map(|_| ()),
        Err(error) => Err(error),
    };

    translator::set_locale(previous_locale);

    result
}

/// `admin.sales.eu_withdrawals.resend_confirmation`: a final confirmation once the withdrawal is
/// settled, keeping the first `confirmation_sent_at` as the evidence of the original delivery.
pub async fn resend_confirmation(session: Session, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    let mut withdrawal = Withdrawal::find_or_fail(id).await?;

    let is_terminal = [WithdrawalStatus::REFUNDED, WithdrawalStatus::DECLINED].contains(&withdrawal.status.as_str());

    match send_confirmation(&withdrawal).await {
        Ok(()) => {
            if is_terminal {
                update!(withdrawal {
                    confirmation_error: None::<String>,
                    final_confirmation_sent_at: Some(laravel::now().timestamp()),
                })
                .await?;
            } else if withdrawal.confirmation_sent_at.is_none() {
                update!(withdrawal {
                    confirmation_error: None::<String>,
                    confirmation_sent_at: Some(laravel::now().timestamp()),
                })
                .await?;
            } else {
                update!(withdrawal {
                    confirmation_error: None::<String>,
                })
                .await?;
            }

            session.flash(
                "success",
                trans("admin::app.eu-withdrawal.flash.confirmation-resent", &[]),
            );
        }
        Err(error) => {
            update!(withdrawal {
                confirmation_error: Some(error.to_string().chars().take(500).collect::<String>()),
            })
            .await?;

            session.flash(
                "error",
                trans("admin::app.eu-withdrawal.flash.confirmation-failed", &[]),
            );
        }
    }

    back_to(id)
}
