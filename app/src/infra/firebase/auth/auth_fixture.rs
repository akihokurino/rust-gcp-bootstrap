use super::{Adapter, Client};
use crate::infra::jwks::seed_cached_key;
use google_cloud_auth::credentials::{
    AccessToken, AccessTokenCredentialsProvider, CacheableResource, CredentialsProvider,
};
use google_cloud_auth::errors::CredentialsError;
use std::sync::Arc;

#[derive(Debug)]
struct UnusedCredentials;

impl CredentialsProvider for UnusedCredentials {
    async fn headers(
        &self,
        _: http::Extensions,
    ) -> Result<CacheableResource<http::HeaderMap>, CredentialsError> {
        panic!("user ID token verification must not use OAuth credentials")
    }

    async fn universe_domain(&self) -> Option<String> {
        None
    }
}

impl AccessTokenCredentialsProvider for UnusedCredentials {
    async fn access_token(&self) -> Result<AccessToken, CredentialsError> {
        panic!("user ID token verification must not use OAuth credentials")
    }
}

pub(super) const REJECTED_CLAIMS: &[(&str, &str)] = &[("sub", "alice/bob"), ("sub", "..")];

pub(super) fn adapter() -> (Adapter, String, &'static str) {
    let project = "demo-rust-gcp-bootstrap";
    let client = Client::new(
        reqwest::Client::builder().no_proxy().build().unwrap(),
        UnusedCredentials.into(),
    );
    let mut adapter = Adapter::new(project.into(), vec![], client);
    adapter.jwks = Arc::new(seed_cached_key(
        serde_json::from_str(include_str!(
            "../../../../tests/fixtures/test-only-rsa.jwk.json"
        ))
        .unwrap(),
    ));
    (
        adapter,
        "https://securetoken.google.com/demo-rust-gcp-bootstrap".into(),
        project,
    )
}
