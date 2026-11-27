use crate::AppResult;
use crate::errors::Kind::Internal;
use google_cloud_auth::credentials::AccessTokenCredentials;
use serde_json::Value;
use std::time::Duration;

pub mod auth;

#[derive(Clone)]
pub struct Client {
    http_client: reqwest::Client,
    credentials: AccessTokenCredentials,
}

impl Client {
    pub fn new(http_client: reqwest::Client, credentials: AccessTokenCredentials) -> Self {
        Self {
            http_client,
            credentials,
        }
    }

    async fn post(&self, url: &str, body: &Value, retries: u32) -> AppResult<reqwest::Response> {
        for attempt in 0..=retries {
            let access_token = self
                .credentials
                .access_token()
                .await
                .map_err(Internal.from_srcf())?;
            let result = self
                .http_client
                .post(url)
                .query(&[("alt", "json")])
                .bearer_auth(access_token.token)
                .json(body)
                .send()
                .await;
            let retry = match &result {
                Ok(response) => {
                    response.status().is_server_error() || response.status().as_u16() == 429
                }
                Err(_) => true,
            };
            if !retry || attempt == retries {
                return result.map_err(Internal.from_srcf());
            }
            tokio::time::sleep(Duration::from_millis(400 * 2u64.pow(attempt))).await;
        }
        unreachable!()
    }
}
