//! Plain-text email over SMTP + STARTTLS (`[email]`), used for Leaf charging alerts.

use std::time::Duration;

use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::header::ContentType,
    transport::smtp::authentication::Credentials,
};
use tvdash_core::config::EmailConfig;

const TIMEOUT: Duration = Duration::from_secs(20);

/// Builds the message without sending it (kept separate so it can be tested offline).
pub fn build(cfg: &EmailConfig, subject: &str, body: &str) -> Result<Message, String> {
    let from = cfg.sender().parse().map_err(|e| format!("bad from address: {e}"))?;
    let to = cfg.to.trim().parse().map_err(|e| format!("bad to address: {e}"))?;
    Message::builder()
        .from(from)
        .to(to)
        .subject(subject)
        .header(ContentType::TEXT_PLAIN)
        .body(body.to_owned())
        .map_err(|e| format!("couldn't build email: {e}"))
}

/// Sends one email. Errors come back as a short message for a toast / log.
pub async fn send(cfg: &EmailConfig, subject: &str, body: &str) -> Result<(), String> {
    if !cfg.is_configured() {
        return Err("email isn't set up".into());
    }
    let msg = build(cfg, subject, body)?;
    let mailer = AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(cfg.smtp_host.trim())
        .map_err(|e| format!("SMTP setup failed: {e}"))?
        .port(cfg.smtp_port)
        .credentials(Credentials::new(cfg.username.trim().to_owned(), cfg.password.clone()))
        .timeout(Some(TIMEOUT))
        .build();
    mailer.send(msg).await.map(|_| ()).map_err(|e| format!("SMTP send failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> EmailConfig {
        EmailConfig {
            username: "sender@example.com".into(),
            password: "app-password".into(),
            to: "me@example.org".into(),
            ..EmailConfig::default()
        }
    }

    #[test]
    fn builds_plain_text_message() {
        let msg = build(&cfg(), "Leaf: 5 minutes left", "Body").unwrap();
        let raw = String::from_utf8(msg.formatted()).unwrap();
        assert!(raw.contains("From: sender@example.com"));
        assert!(raw.contains("To: me@example.org"));
        assert!(raw.contains("Subject: Leaf: 5 minutes left"));
        assert!(raw.contains("Body"));
    }

    #[test]
    fn rejects_bad_address() {
        let mut c = cfg();
        c.to = "not an address".into();
        assert!(build(&c, "s", "b").is_err());
    }

    #[tokio::test]
    async fn send_refuses_when_not_configured() {
        let err = send(&EmailConfig::default(), "s", "b").await.unwrap_err();
        assert_eq!(err, "email isn't set up");
    }
}
