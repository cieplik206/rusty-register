//! Port of `Webkul\Shop\Listeners\EUWithdrawal\SendConfirmation`: the confirmation of a recorded
//! withdrawal, sent at once in the withdrawal's locale, and its outcome kept on the record.

use laravel::event::{Event, listener};
use laravel::mail;
use laravel::model::update;

use super::mail::customer::WithdrawalConfirmation;
use crate::eu_withdrawal::service::WithdrawalReceived;
use crate::support::translator;

/// `WithdrawalReceived` → `SendConfirmation::handle`.
#[listener]
pub async fn send_withdrawal_confirmation(event: Event<WithdrawalReceived>) -> laravel::Result<()> {
    let mut withdrawal = event.withdrawal.clone();

    let previous_locale = translator::locale();
    translator::set_locale(withdrawal.locale.clone());

    let sent = async { mail::send(WithdrawalConfirmation::new(&withdrawal).await?).await }.await;

    let outcome = match sent {
        Ok(_) => {
            update!(withdrawal {
                confirmation_sent_at: Some(laravel::now()),
                confirmation_error: None::<String>,
            })
            .await
        }
        Err(error) => {
            tracing::error!(
                withdrawal_id = withdrawal.id,
                uuid = %withdrawal.uuid,
                error = %error,
                "EU withdrawal confirmation email failed"
            );

            update!(withdrawal {
                confirmation_error: Some(error.to_string().chars().take(500).collect::<String>()),
            })
            .await
        }
    };

    translator::set_locale(previous_locale);

    outcome.map(|_| ())
}
