use super::Client;
use crate::adapter::{AdminAuth, UserAuth, UserPrincipal};
use crate::errors::Kind::{Forbidden, Internal, NotFound, Unauthorized};
use crate::infra::jwks::Jwks;
use crate::{AppResult, domain};
use async_trait::async_trait;
use jsonwebtoken::{DecodingKey, Validation};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

#[derive(Clone)]
pub struct Adapter {
    client: Client,
    jwks: Arc<Jwks>,
    project_id: String,
    admin_emails: Vec<String>,
}

impl Adapter {
    pub fn new(project_id: String, admin_emails: Vec<String>, client: Client) -> Self {
        Self {
            client,
            jwks: Arc::new(Jwks::new(
                "https://www.googleapis.com/service_accounts/v1/jwk/securetoken@system.gserviceaccount.com".into(),
            )),
            project_id,
            admin_emails,
        }
    }

    async fn account(&self, id: &str) -> AppResult<Account> {
        let result = self
            .client
            .post(
                &format!(
                    "https://identitytoolkit.googleapis.com/v1/projects/{}/accounts:lookup",
                    self.project_id
                ),
                &json!({"localId": [id]}),
                2,
            )
            .await?
            .error_for_status()
            .map_err(Internal.from_srcf())?;
        let accounts: Accounts = result.json().await.map_err(Internal.from_srcf())?;
        accounts
            .users
            .into_iter()
            .find(|user| user.local_id == id)
            .ok_or_else(|| NotFound.default())
    }

    async fn admin(&self, id: &str) -> AppResult<domain::admin_user::User> {
        let account = self.account(id).await?;
        let email = account
            .email
            .filter(|email| {
                !account.disabled
                    && account.email_verified
                    && self
                        .admin_emails
                        .iter()
                        .any(|admin| admin.eq_ignore_ascii_case(email))
            })
            .ok_or_else(|| Forbidden.default())?;
        Ok(domain::admin_user::User {
            id: id.into(),
            email: email.try_into().map_err(Internal.withf())?,
        })
    }
}

#[async_trait]
impl UserAuth for Adapter {
    async fn verify(&self, token: &str) -> AppResult<domain::user::Id> {
        let header = jsonwebtoken::decode_header(token).map_err(Unauthorized.from_srcf())?;
        if header.alg != jsonwebtoken::Algorithm::RS256 {
            return Err(Unauthorized.default());
        }
        let kid = header.kid.ok_or_else(|| Unauthorized.default())?;
        let jwk = self.jwks.get(&kid).await?;
        let mut validation = Validation::new(jsonwebtoken::Algorithm::RS256);
        validation.set_audience(&[&self.project_id]);
        validation.set_issuer(&[format!(
            "https://securetoken.google.com/{}",
            self.project_id
        )]);
        validation.set_required_spec_claims(&["exp", "aud", "iss", "sub"]);
        validation.leeway = 0;
        let key = DecodingKey::from_rsa_components(&jwk.n, &jwk.e).map_err(Internal.from_srcf())?;
        let claims = jsonwebtoken::decode::<Claims>(token, &key, &validation)
            .map_err(Unauthorized.from_srcf())?
            .claims;
        let now = jsonwebtoken::get_current_timestamp();
        if claims.sub.is_empty()
            || claims.sub.chars().count() > 128
            || claims.sub.contains('/')
            || matches!(claims.sub.as_str(), "." | "..")
            || claims.iat > now
            || claims.auth_time > now
        {
            return Err(Unauthorized.default());
        }
        Ok(claims.sub.into())
    }

    async fn get(&self, id: &domain::user::Id) -> AppResult<UserPrincipal> {
        let account = self.account(id.as_str()).await?;
        if account.disabled {
            return Err(Unauthorized.default());
        }
        Ok(UserPrincipal {
            uid: Some(account.local_id),
            email: account.email,
            provider_ids: account
                .provider_user_info
                .into_iter()
                .map(|provider| provider.provider_id)
                .collect(),
            last_login_at: account.last_login_at.and_then(|value| value.parse().ok()),
        })
    }

    async fn delete(&self, id: &domain::user::Id) -> AppResult<()> {
        self.client
            .post(
                &format!(
                    "https://identitytoolkit.googleapis.com/v1/projects/{}/accounts:delete",
                    self.project_id
                ),
                &json!({"localId": id.as_str()}),
                0,
            )
            .await?
            .error_for_status()
            .map_err(Internal.from_srcf())?;
        Ok(())
    }
}

#[async_trait]
impl AdminAuth for Adapter {
    async fn verify(&self, token: &str) -> AppResult<domain::admin_user::User> {
        let id = UserAuth::verify(self, token).await?;
        self.admin(id.as_str()).await
    }

    async fn get(&self, id: &domain::admin_user::Id) -> AppResult<domain::admin_user::User> {
        self.admin(id.as_str()).await
    }
}

#[derive(Deserialize)]
struct Accounts {
    #[serde(default)]
    users: Vec<Account>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Account {
    local_id: String,
    email: Option<String>,
    #[serde(default)]
    disabled: bool,
    #[serde(default)]
    email_verified: bool,
    #[serde(default)]
    provider_user_info: Vec<Provider>,
    last_login_at: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Provider {
    provider_id: String,
}

#[derive(Deserialize)]
struct Claims {
    sub: String,
    iat: u64,
    auth_time: u64,
}

#[cfg(test)]
#[path = "../auth_contract.rs"]
mod tests;

#[cfg(test)]
mod auth_fixture;
