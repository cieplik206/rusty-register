//! The `smtp` mailer of Laravel's `config/mail.php`, which Bagisto sends through by default:
//! `MAIL_HOST`, `MAIL_PORT`, `MAIL_USERNAME`, `MAIL_PASSWORD` and `MAIL_EHLO_DOMAIN`. The
//! framework ships no SMTP transport, so this one speaks the protocol over a plain TCP connection.

use std::time::Duration;

use laravel::config::Env;
use laravel::config::mail::{Mail, MailerConfig};
use laravel::mail::{Email, SentMessage, Transport};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

/// The mailer and transport driver name.
pub const DRIVER: &str = "smtp";

/// How long the transport waits for the server, as Symfony's `default_socket_timeout`.
const TIMEOUT: Duration = Duration::from_secs(60);

/// The `smtp` mailer's settings.
#[derive(Debug, Clone)]
pub struct SmtpSettings {
    pub scheme: Option<String>,
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub local_domain: String,
}

impl SmtpSettings {
    /// The settings `config/mail.php` reads from the environment.
    pub fn from_env(env: &Env) -> Self {
        let filled = |key: &str| env.get::<String>(key).filter(|value| !value.is_empty());

        Self {
            scheme: filled("MAIL_SCHEME"),
            host: filled("MAIL_HOST").unwrap_or_else(|| "127.0.0.1".to_owned()),
            port: env.get::<u16>("MAIL_PORT").unwrap_or(2525),
            username: filled("MAIL_USERNAME"),
            password: filled("MAIL_PASSWORD"),
            local_domain: filled("MAIL_EHLO_DOMAIN").unwrap_or_else(|| {
                let url = filled("APP_URL").unwrap_or_else(|| "http://localhost".to_owned());

                url.split("://")
                    .nth(1)
                    .and_then(|rest| rest.split(['/', ':']).next())
                    .filter(|host| !host.is_empty())
                    .unwrap_or("localhost")
                    .to_owned()
            }),
        }
    }
}

/// Adds the `smtp` mailer to the mail configuration.
pub fn configure(mail: &mut Mail, env: &Env) {
    mail.add_mailer(
        DRIVER,
        MailerConfig::custom(DRIVER).settings(SmtpSettings::from_env(env)),
    );
}

/// Sends email to an SMTP server.
pub struct SmtpTransport {
    pub settings: SmtpSettings,
}

impl Transport for SmtpTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let settings = &self.settings;

        if settings.scheme.as_deref() == Some("smtps") || settings.port == 465 {
            return Err(laravel::Error::msg("SMTP over TLS is not supported."));
        }

        if settings.username.is_some() {
            return Err(laravel::Error::msg(
                "SMTP authentication needs TLS, which is not supported.",
            ));
        }

        let mime = email.to_mime().await?;

        let stream = tokio::time::timeout(TIMEOUT, TcpStream::connect((settings.host.as_str(), settings.port)))
            .await
            .map_err(|_| connection_error(settings, "timed out"))?
            .map_err(|error| connection_error(settings, &error.to_string()))?;

        let mut session = Session {
            stream: BufReader::new(stream),
        };

        session.expect(220).await?;
        session.command(&format!("EHLO {}", settings.local_domain), 250).await?;
        session
            .command(&format!("MAIL FROM:<{}>", email.from().email()), 250)
            .await?;

        for recipient in email.to().iter().chain(email.cc()).chain(email.bcc()) {
            session
                .command(&format!("RCPT TO:<{}>", recipient.email()), 250)
                .await?;
        }

        session.command("DATA", 354).await?;
        session.write(&dot_stuffed(&mime)).await?;
        session.command(".", 250).await?;
        session.command("QUIT", 221).await?;

        Ok(SentMessage::new(email.id()))
    }
}

/// Symfony's `Connection could not be established with host "…:…"` error.
fn connection_error(settings: &SmtpSettings, reason: &str) -> laravel::Error {
    laravel::Error::msg(format!(
        "Connection could not be established with host \"{}:{}\": {reason}",
        settings.host, settings.port
    ))
}

/// The message as the `DATA` command sends it: CRLF line endings, a leading dot doubled, and a
/// final line break.
fn dot_stuffed(mime: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(mime).replace("\r\n", "\n");
    let mut data = Vec::with_capacity(mime.len() + 64);

    for line in text.split('\n') {
        if line.starts_with('.') {
            data.push(b'.');
        }
        data.extend_from_slice(line.as_bytes());
        data.extend_from_slice(b"\r\n");
    }

    data
}

struct Session {
    stream: BufReader<TcpStream>,
}

impl Session {
    async fn write(&mut self, bytes: &[u8]) -> laravel::Result<()> {
        tokio::time::timeout(TIMEOUT, self.stream.get_mut().write_all(bytes))
            .await
            .map_err(|_| laravel::Error::msg("The SMTP server timed out."))??;

        Ok(())
    }

    async fn command(&mut self, command: &str, code: u16) -> laravel::Result<()> {
        self.write(format!("{command}\r\n").as_bytes()).await?;

        self.expect(code).await
    }

    /// Reads a (multi-line) reply and checks its code.
    async fn expect(&mut self, code: u16) -> laravel::Result<()> {
        let mut reply = String::new();

        loop {
            let mut line = String::new();
            let read = tokio::time::timeout(TIMEOUT, self.stream.read_line(&mut line))
                .await
                .map_err(|_| laravel::Error::msg("The SMTP server timed out."))??;

            if read == 0 {
                return Err(laravel::Error::msg("The SMTP server closed the connection."));
            }

            reply.push_str(&line);

            if line.as_bytes().get(3) != Some(&b'-') {
                break;
            }
        }

        if reply.get(..3).and_then(|status| status.parse::<u16>().ok()) == Some(code) {
            return Ok(());
        }

        Err(laravel::Error::msg(format!(
            "Expected response code \"{code}\" but got \"{}\".",
            reply.trim_end()
        )))
    }
}
