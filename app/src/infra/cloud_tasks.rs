use crate::AppResult;
use crate::adapter::{RemoteFunction, TaskQueue};
use crate::errors::Kind::{BadRequest, Internal};
use async_trait::async_trait;
use base64::Engine;
use google_cloud_auth::credentials::AccessTokenCredentials;
use reqwest::{Client, Url};
use serde_json::{Value, json};

pub struct PubSub {
    http: Client,
    auth: AccessTokenCredentials,
}

impl PubSub {
    pub fn new(http: Client, auth: AccessTokenCredentials) -> Self {
        Self { http, auth }
    }
}

#[async_trait]
impl TaskQueue for PubSub {
    async fn publish(&self, input: Value, target: &str) -> AppResult<()> {
        let ["projects", project, "topics", topic] = target.split('/').collect::<Vec<_>>()[..]
        else {
            return Err(Internal.with("PUBSUB_TOPIC must be projects/PROJECT/topics/TOPIC"));
        };
        let url = endpoint(
            "https://pubsub.googleapis.com",
            &[
                "v1",
                "projects",
                project,
                "topics",
                &format!("{topic}:publish"),
            ],
        )?;
        let body = json!({"messages": [{"data": encode_payload(&input)?}]});
        post_google(&self.http, &self.auth, url, &body).await
    }
}

pub struct Queue {
    http: Client,
    auth: AccessTokenCredentials,
    target_url: String,
    invoker_email: String,
}

impl Queue {
    pub fn new(
        http: Client,
        auth: AccessTokenCredentials,
        target_url: String,
        invoker_email: String,
    ) -> Self {
        Self {
            http,
            auth,
            target_url,
            invoker_email,
        }
    }
}

#[async_trait]
impl TaskQueue for Queue {
    async fn publish(&self, input: Value, target: &str) -> AppResult<()> {
        let ["projects", project, "locations", region, "queues", queue] =
            target.split('/').collect::<Vec<_>>()[..]
        else {
            return Err(Internal
                .with("CLOUD_TASKS_QUEUE must be projects/PROJECT/locations/REGION/queues/QUEUE"));
        };
        if !self.invoker_email.contains('@') {
            return Err(Internal.with("CLOUD_TASKS_INVOKER_SERVICE_ACCOUNT is required"));
        }
        let (target_url, audience) = cloud_run_url(&self.target_url)?;
        let url = endpoint(
            "https://cloudtasks.googleapis.com",
            &[
                "v2",
                "projects",
                project,
                "locations",
                region,
                "queues",
                queue,
                "tasks",
            ],
        )?;
        let body = json!({"task": {"httpRequest": {
            "httpMethod": "POST",
            "url": target_url.as_str(),
            "headers": {"Content-Type": "application/json"},
            "body": encode_payload(&input)?,
            "oidcToken": {"serviceAccountEmail": self.invoker_email, "audience": audience}
        }}});
        post_google(&self.http, &self.auth, url, &body).await
    }
}

pub struct CloudRun {
    http: Client,
}

impl CloudRun {
    pub fn new(http: Client) -> Self {
        Self { http }
    }
}

#[async_trait]
impl RemoteFunction for CloudRun {
    async fn invoke(&self, input: Value, url: &str) -> AppResult<Value> {
        let (url, audience) = cloud_run_url(url)?;
        let credentials = google_cloud_auth::credentials::idtoken::Builder::new(audience)
            .build()
            .map_err(Internal.from_srcf())?;
        let token = credentials.id_token().await.map_err(Internal.from_srcf())?;
        self.http
            .post(url)
            .bearer_auth(token)
            .json(&input)
            .send()
            .await
            .map_err(Internal.from_srcf())?
            .error_for_status()
            .map_err(Internal.from_srcf())?
            .json()
            .await
            .map_err(Internal.from_srcf())
    }
}

fn cloud_run_url(url: &str) -> AppResult<(Url, String)> {
    let url = Url::parse(url).map_err(Internal.from_srcf())?;
    if url.scheme() != "https"
        || url.query().is_some()
        || url.fragment().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(Internal.with("Expected a private Cloud Run HTTPS service URL"));
    }
    let audience = url.origin().ascii_serialization();
    Ok((url, audience))
}

fn endpoint(base: &str, segments: &[&str]) -> AppResult<Url> {
    if segments
        .iter()
        .any(|segment| segment.is_empty() || matches!(*segment, "." | ".."))
    {
        return Err(BadRequest.default());
    }
    let mut url = Url::parse(base).map_err(Internal.from_srcf())?;
    url.path_segments_mut()
        .map_err(|_| Internal.default())?
        .extend(segments);
    Ok(url)
}

fn encode_payload(input: &Value) -> AppResult<String> {
    let bytes = serde_json::to_vec(input).map_err(Internal.from_srcf())?;
    if bytes.len() > 90_000 {
        return Err(BadRequest.with("Task payload is too large"));
    }
    Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
}

async fn post_google(
    http: &Client,
    auth: &AccessTokenCredentials,
    url: Url,
    body: &Value,
) -> AppResult<()> {
    let access_token = auth.access_token().await.map_err(Internal.from_srcf())?;
    http.post(url)
        .bearer_auth(access_token.token)
        .json(body)
        .send()
        .await
        .map_err(Internal.from_srcf())?
        .error_for_status()
        .map_err(Internal.from_srcf())?;
    Ok(())
}
