use crate::domain::admin_user;
use crate::domain::types::asset_key::AssetKey;
use crate::domain::types::email::Email;
use crate::domain::types::image_size::ImageSize;
use crate::errors::AppError;
pub use crate::infra::sentry::InitGuard as ErrorNotifierGuard;
use crate::{AppResult, domain};
use async_trait::async_trait;
use bytes::Bytes;
use http::Uri;
use serde::Serialize;
use std::sync::{Arc, OnceLock};

pub enum DbConn<'a, 'db> {
    Db,
    Tx(&'a mut firestore::FirestoreTransaction<'db>),
}

#[derive(Debug)]
pub struct HeadObjectResponse {
    pub gcs_path: String,
}

#[async_trait]
pub trait Storage: Send + Sync {
    async fn presign_for_upload(&self, key: &AssetKey) -> AppResult<Uri>;
    async fn presign_for_get(&self, key: &AssetKey) -> AppResult<Uri>;
    async fn download_object(&self, key: &AssetKey) -> AppResult<Bytes>;
    async fn head_object(&self, key: &AssetKey) -> AppResult<HeadObjectResponse>;
    async fn copy_object(&self, src_key: &AssetKey, dest_key: &AssetKey) -> AppResult<()>;
    async fn delete_object(&self, key: &AssetKey) -> AppResult<()>;
}

#[async_trait]
pub trait TaskQueue: Send + Sync {
    async fn publish(&self, input: serde_json::Value, target: &str) -> AppResult<()>;
}

#[async_trait]
pub trait RemoteFunction: Send + Sync {
    async fn invoke(&self, input: serde_json::Value, url: &str) -> AppResult<serde_json::Value>;
}

#[async_trait]
pub trait AdminAuth: Send + Sync {
    async fn verify(&self, token: &str) -> AppResult<admin_user::User>;
    async fn get(&self, id: &admin_user::Id) -> AppResult<admin_user::User>;
}

#[async_trait]
pub trait UserAuth: Send + Sync {
    async fn verify(&self, token: &str) -> AppResult<domain::user::Id>;
    async fn get(&self, id: &domain::user::Id) -> AppResult<UserPrincipal>;
    async fn delete(&self, id: &domain::user::Id) -> AppResult<()>;
}
#[derive(Debug, Clone, Default, Serialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UserPrincipal {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    pub email: Option<String>,
    pub provider_ids: Vec<String>,
    pub last_login_at: Option<i64>,
}
impl UserPrincipal {
    pub fn has_any_id(&self) -> bool {
        self.uid.is_some()
    }

    pub fn user_id(&self) -> Option<domain::user::Id> {
        self.uid
            .as_ref()
            .map(|v| domain::user::Id::from(v.as_str()))
    }
}

#[async_trait]
pub trait ImageCdn: Send + Sync {
    async fn presign_for_get(&self, key: &AssetKey, size: ImageSize) -> AppResult<Uri>;
}

#[async_trait]
pub trait Mail: Send + Sync {
    async fn send_text(&self, to: Email, subject: &str, text: &str) -> AppResult<()>;
}

pub trait ErrorNotifier: Send + Sync {
    fn init(&self) -> ErrorNotifierGuard;
    fn send(&self, err: AppError);
}

static GLOBAL_ERROR_NOTIFIER: OnceLock<Arc<dyn ErrorNotifier>> = OnceLock::new();

pub fn set_global_error_notifier(notifier: Arc<dyn ErrorNotifier>) {
    let _ = GLOBAL_ERROR_NOTIFIER.set(notifier);
}

pub fn notify_error(err: &AppError) {
    if let Some(notifier) = GLOBAL_ERROR_NOTIFIER.get() {
        notifier.send(err.clone());
    }
}
