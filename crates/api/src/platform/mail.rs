// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Outgoing email. Sending happens in the background: a request never waits on the mail server,
//! and "we sent you a link" takes the same time whether an account exists or not.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use lettre::message::Mailbox;
use lettre::message::header::ContentType;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use serde_json::{Value, json};
use zeroize::Zeroizing;

/// How long one send may take before it counts as failed (and is logged).
const SEND_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Clone, Debug)]
pub struct Mail {
    pub to: String,
    pub subject: String,
    pub body: String,
}

#[derive(Clone)]
pub enum Mailer {
    Smtp {
        transport: AsyncSmtpTransport<Tokio1Executor>,
        from: String,
    },
    /// Cloudflare Email Sending's HTTPS API (`POST /accounts/{id}/email/sending/send`).
    Cloudflare {
        client: reqwest::Client,
        endpoint: String,
        token: Arc<Zeroizing<String>>,
        from: Mailbox,
    },
    /// Development: the mail goes to the log.
    Log,
    /// Tests: the mail is kept for the test to read.
    Memory(Arc<Mutex<Vec<Mail>>>),
}

impl Mailer {
    pub fn smtp(url: &str, from: String) -> anyhow::Result<Self> {
        from.parse::<lettre::message::Mailbox>()
            .map_err(|error| anyhow::anyhow!("PORTAL_MAIL_FROM is not an address: {error}"))?;
        let transport = AsyncSmtpTransport::<Tokio1Executor>::from_url(url)?
            .timeout(Some(SEND_TIMEOUT))
            .build();
        Ok(Self::Smtp { transport, from })
    }

    pub fn cloudflare(
        account_id: &str,
        token: &Zeroizing<String>,
        from: String,
    ) -> anyhow::Result<Self> {
        let from: Mailbox = from
            .parse()
            .map_err(|error| anyhow::anyhow!("PORTAL_MAIL_FROM is not an address: {error}"))?;
        let client = reqwest::Client::builder().timeout(SEND_TIMEOUT).build()?;
        Ok(Self::Cloudflare {
            client,
            endpoint: format!(
                "https://api.cloudflare.com/client/v4/accounts/{account_id}/email/sending/send"
            ),
            token: Arc::new(token.clone()),
            from,
        })
    }

    pub fn send(&self, mail: Mail) {
        match self {
            Self::Smtp { transport, from } => {
                let transport = transport.clone();
                let from = from.clone();
                tokio::spawn(async move {
                    let message = match build(&from, &mail) {
                        Ok(mailbox) => mailbox,
                        Err(error) => {
                            tracing::warn!(%error, "an email could not be built");
                            return;
                        }
                    };
                    match transport.send(message).await {
                        Ok(_) => tracing::info!(subject = %mail.subject, "email sent"),
                        Err(error) => {
                            tracing::error!(%error, subject = %mail.subject, "an email failed to send")
                        }
                    }
                });
            }
            Self::Cloudflare {
                client,
                endpoint,
                token,
                from,
            } => {
                let (client, endpoint, token) = (client.clone(), endpoint.clone(), token.clone());
                let body = cloudflare_body(from, &mail);
                tokio::spawn(async move {
                    // One retry, for a network failure or a 5xx.
                    for attempt in 1..=2 {
                        match send_cloudflare(&client, &endpoint, &token, &body).await {
                            Ok(()) => {
                                tracing::info!(subject = %mail.subject, "email sent");
                                return;
                            }
                            Err((error, retry)) if retry && attempt == 1 => {
                                tracing::warn!(%error, subject = %mail.subject, "an email failed to send; trying again");
                                tokio::time::sleep(Duration::from_secs(2)).await;
                            }
                            Err((error, _)) => {
                                tracing::error!(%error, subject = %mail.subject, "an email failed to send");
                                return;
                            }
                        }
                    }
                });
            }
            Self::Log => {
                tracing::info!(to = %mail.to, subject = %mail.subject, body = %mail.body, "email (not sent: no SMTP)")
            }
            Self::Memory(sent) => sent
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(mail),
        }
    }
}

fn cloudflare_body(from: &Mailbox, mail: &Mail) -> Value {
    json!({
        "from": { "address": from.email.to_string(), "name": from.name },
        "to": [mail.to],
        "subject": mail.subject,
        "text": mail.body,
    })
}

/// Err: what went wrong, and whether trying again may help.
async fn send_cloudflare(
    client: &reqwest::Client,
    endpoint: &str,
    token: &str,
    body: &Value,
) -> Result<(), (String, bool)> {
    let response = client
        .post(endpoint)
        .bearer_auth(token)
        .json(body)
        .send()
        .await
        .map_err(|error| (format!("could not reach Cloudflare: {error}"), true))?;
    let status = response.status();
    let answer: Value = response.json().await.unwrap_or(Value::Null);
    if status.is_success() && answer["success"] != Value::Bool(false) {
        return Ok(());
    }
    // Cloudflare's errors name the problem (for example an unauthorised sender); they carry no secrets.
    Err((
        format!("Cloudflare answered {status}: {}", answer["errors"]),
        status.is_server_error(),
    ))
}

fn build(from: &str, mail: &Mail) -> anyhow::Result<Message> {
    Ok(Message::builder()
        .from(from.parse()?)
        .to(mail.to.parse()?)
        .subject(&mail.subject)
        .header(ContentType::TEXT_PLAIN)
        .body(mail.body.clone())?)
}

pub fn verify_email(link: &str) -> (String, String) {
    (
        "Confirm your ROME VI email".into(),
        format!(
            "Confirm this address for your ROME VI account:\n\n{link}\n\n\
             The link works once and expires in 24 hours. If you did not ask for this, ignore this email."
        ),
    )
}

pub fn reset_password(link: &str) -> (String, String) {
    (
        "Reset your ROME VI password".into(),
        format!(
            "Someone asked to reset the password of the ROME VI account with this email:\n\n{link}\n\n\
             The link works once and expires in 1 hour. If it was not you, ignore this email: \
             your password stays as it is."
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cloudflare_request_names_the_sender_and_recipient() {
        let from: Mailbox = "ROME VI <no-reply@mail.romevi.net>".parse().unwrap();
        let (subject, body) = verify_email("https://portal.romevi.net/verify-email?token=abc");
        let mail = Mail {
            to: "player@example.com".into(),
            subject,
            body,
        };
        let request = cloudflare_body(&from, &mail);
        assert_eq!(
            request["from"],
            json!({ "address": "no-reply@mail.romevi.net", "name": "ROME VI" })
        );
        assert_eq!(request["to"], json!(["player@example.com"]));
        assert_eq!(request["subject"], "Confirm your ROME VI email");
        assert!(
            request["text"]
                .as_str()
                .unwrap()
                .contains("verify-email?token=abc")
        );
    }
}
