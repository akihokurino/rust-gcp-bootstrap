use crate::AppResult;
use crate::adapter::Mail;
use crate::domain::types::email::Email;
use crate::errors::Kind::Internal;
use async_trait::async_trait;
use serde_json::json;

pub struct Adapter {
    http: reqwest::Client,
    from: String,
    api_key: String,
}

impl Adapter {
    pub fn new(http: reqwest::Client, from: String, api_key: String) -> Self {
        Self {
            http,
            from,
            api_key,
        }
    }
}

#[async_trait]
impl Mail for Adapter {
    async fn send_text(&self, to: Email, subject: &str, text: &str) -> AppResult<()> {
        if self.api_key.is_empty() || self.from.is_empty() {
            return Err(Internal.with("SENDGRID_API_KEY and FROM_EMAIL_ADDRESS are required"));
        }
        self.http
            .post("https://api.sendgrid.com/v3/mail/send")
            .bearer_auth(&self.api_key)
            .json(
                &json!({"personalizations": [{"to": [{"email": to.to_string()}]}],
                "from": {"email": self.from}, "subject": subject,
                "content": [{"type": "text/plain", "value": text}]}),
            )
            .send()
            .await
            .map_err(Internal.from_srcf())?
            .error_for_status()
            .map_err(Internal.from_srcf())?;
        Ok(())
    }
}
