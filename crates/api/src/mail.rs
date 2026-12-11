//! Outgoing email. Sending happens in the background: a request never waits on the mail server,
//! and "we sent you a link" takes the same time whether an account exists or not.

use std::sync::{Arc, Mutex};

use lettre::message::header::ContentType;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

#[derive(Clone, Debug)]
pub struct Mail {
    pub to: String,
    pub subject: String,
    pub body: String,
}

#[derive(Clone)]
pub enum Mailer {
    Smtp { transport: AsyncSmtpTransport<Tokio1Executor>, from: String },
    /// Development: the mail goes to the log.
    Log,
    /// Tests: the mail is kept for the test to read.
    Memory(Arc<Mutex<Vec<Mail>>>),
}

impl Mailer {
    pub fn smtp(url: &str, from: String) -> anyhow::Result<Self> {
        from.parse::<lettre::message::Mailbox>()
            .map_err(|e| anyhow::anyhow!("PORTAL_MAIL_FROM is not an address: {e}"))?;
        let transport = AsyncSmtpTransport::<Tokio1Executor>::from_url(url)?.build();
        Ok(Self::Smtp { transport, from })
    }

    pub fn send(&self, mail: Mail) {
        match self {
            Self::Smtp { transport, from } => {
                let transport = transport.clone();
                let from = from.clone();
                tokio::spawn(async move {
                    let message = match build(&from, &mail) {
                        Ok(m) => m,
                        Err(error) => {
                            tracing::warn!(%error, "an email could not be built");
                            return;
                        }
                    };
                    if let Err(error) = transport.send(message).await {
                        tracing::error!(%error, subject = %mail.subject, "an email failed to send");
                    }
                });
            }
            Self::Log => tracing::info!(to = %mail.to, subject = %mail.subject, body = %mail.body, "email (not sent: no SMTP)"),
            Self::Memory(sent) => sent.lock().unwrap_or_else(|e| e.into_inner()).push(mail),
        }
    }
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
        "Confirm your LeonidaMP email".into(),
        format!(
            "Confirm this address for your LeonidaMP account:\n\n{link}\n\n\
             The link works once and expires in 24 hours. If you did not ask for this, ignore this email."
        ),
    )
}

pub fn reset_password(link: &str) -> (String, String) {
    (
        "Reset your LeonidaMP password".into(),
        format!(
            "Someone asked to reset the password of the LeonidaMP account with this email:\n\n{link}\n\n\
             The link works once and expires in 1 hour. If it was not you, ignore this email: \
             your password stays as it is."
        ),
    )
}
