use lettre::message::header::ContentType;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

#[derive(Clone)]
pub struct SmtpMailer {
    host: String,
    port: u16,
    username: String,
    password: String,
    from: String,
}

impl SmtpMailer {
    pub fn from_env() -> Self {
        let host = std::env::var("SMTP_HOST").unwrap_or_default();
        let port = std::env::var("SMTP_PORT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(587);
        let username = std::env::var("SMTP_USERNAME").unwrap_or_default();
        let password = std::env::var("SMTP_PASSWORD").unwrap_or_default();
        let from = std::env::var("SMTP_FROM")
            .unwrap_or_else(|_| format!("OsaMusiz <{}>", username));
        Self {
            host,
            port,
            username,
            password,
            from,
        }
    }

    pub fn is_configured(&self) -> bool {
        !self.host.trim().is_empty()
            && !self.username.trim().is_empty()
            && !self.password.trim().is_empty()
    }

    pub async fn send_email_verification(
        &self,
        to_email: &str,
        username: &str,
        code: &str,
    ) -> Result<(), String> {
        if !self.is_configured() {
            return Err(
                "SMTP is not configured on the server (set SMTP_HOST, SMTP_USERNAME, SMTP_PASSWORD in .env)"
                    .to_string(),
            );
        }

        let body = format!(
            "Hi {username},\n\nYour OsaMusiz email verification code is:\n\n    {code}\n\nThis code expires in 15 minutes. If you did not request an email change, you can safely ignore this message.\n\n— OsaMusiz"
        );

        let email = Message::builder()
            .from(
                self.from
                    .parse()
                    .map_err(|e| format!("Invalid SMTP_FROM address: {e}"))?,
            )
            .to(to_email
                .parse()
                .map_err(|e| format!("Invalid destination email: {e}"))?)
            .subject("OsaMusiz — Email Verification Code")
            .header(ContentType::TEXT_PLAIN)
            .body(body)
            .map_err(|e| format!("Failed to build email: {e}"))?;

        let creds = Credentials::new(self.username.clone(), self.password.clone());
        let mailer: AsyncSmtpTransport<Tokio1Executor> =
            AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(self.host.trim())
                .map_err(|e| format!("SMTP connection error: {e}"))?
                .port(self.port)
                .credentials(creds)
                .build();

        mailer
            .send(email)
            .await
            .map_err(|e| format!("Failed to send verification email via SMTP: {e}"))?;
        Ok(())
    }
}
