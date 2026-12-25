use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor, message::Mailbox};
use std::time::Duration;

#[derive(Clone)]
pub struct Mail {
    server: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}

impl Mail {
    pub fn new(url: &str, from: &str) -> Result<Self, String> {
        Ok(Mail {
            server: AsyncSmtpTransport::<Tokio1Executor>::from_url(url)
                .map_err(|e| format!("SMTP_URL is not right: {e}"))?
                .timeout(Some(Duration::from_secs(20)))
                .build(),
            from: from
                .parse()
                .map_err(|_| "MAIL_FROM must look like GreenProof <hello@example.org>")?,
        })
    }

    pub async fn send(&self, to: &str, subject: &str, text: String) -> Result<(), String> {
        let m = Message::builder()
            .from(self.from.clone())
            .to(Mailbox::new(
                None,
                to.parse().map_err(|_| "that is not an email address")?,
            ))
            .subject(subject)
            .body(text)
            .map_err(|e| e.to_string())?;
        self.server.send(m).await.map(drop).map_err(|e| e.to_string())
    }
}
