use crate::AppResult;
use crate::adapter::{HeadObjectResponse, Storage as ObjectStorage};
use crate::domain::types::asset_key::AssetKey;
use crate::errors::Kind::{BadRequest, Internal};
use async_trait::async_trait;
use bytes::{Bytes, BytesMut};
use google_cloud_auth::{credentials, signer::Signer};
use google_cloud_storage::builder::storage::SignedUrlBuilder;
use google_cloud_storage::client::{Storage, StorageControl};
use http::{Method, Uri};
use std::time::Duration;

pub struct Adapter {
    client: Storage,
    control: StorageControl,
    signer: Signer,
    bucket: String,
}

impl Adapter {
    pub async fn from_config(bucket: &str) -> AppResult<Option<Self>> {
        if bucket.is_empty() {
            return Ok(None);
        }
        let client = Storage::builder()
            .build()
            .await
            .map_err(Internal.from_srcf())?;
        let control = StorageControl::builder()
            .build()
            .await
            .map_err(Internal.from_srcf())?;
        let signer = credentials::Builder::default()
            .build_signer()
            .map_err(Internal.from_srcf())?;
        Ok(Some(Self {
            client,
            control,
            signer,
            bucket: bucket.to_owned(),
        }))
    }

    fn bucket_name(&self) -> String {
        format!("projects/_/buckets/{}", self.bucket)
    }

    pub(super) async fn signed_url(&self, name: &str, method: Method) -> AppResult<Uri> {
        SignedUrlBuilder::for_object(self.bucket_name(), name)
            .with_method(method)
            .with_expiration(Duration::from_secs(3600))
            .sign_with(&self.signer)
            .await
            .map_err(Internal.from_srcf())?
            .parse()
            .map_err(Internal.from_srcf())
    }

    pub(super) async fn read(&self, name: &str, limit: usize) -> AppResult<(i64, Bytes)> {
        let mut reader = self
            .client
            .read_object(self.bucket_name(), name)
            .send()
            .await
            .map_err(Internal.from_srcf())?;
        let generation = reader.object().generation;
        let mut body = BytesMut::new();
        while let Some(chunk) = reader
            .next()
            .await
            .transpose()
            .map_err(Internal.from_srcf())?
        {
            if chunk.len() > limit.saturating_sub(body.len()) {
                return Err(BadRequest.with("Object is too large"));
            }
            body.extend_from_slice(&chunk);
        }
        Ok((generation, body.freeze()))
    }

    pub(super) async fn write(&self, name: &str, body: Bytes, content_type: &str) -> AppResult<()> {
        self.client
            .write_object(self.bucket_name(), name, body)
            .set_content_type(content_type)
            .send_buffered()
            .await
            .map_err(Internal.from_srcf())?;
        Ok(())
    }
}

#[async_trait]
impl ObjectStorage for Adapter {
    async fn presign_for_upload(&self, key: &AssetKey) -> AppResult<Uri> {
        self.signed_url(key.as_ref(), Method::PUT).await
    }

    async fn presign_for_get(&self, key: &AssetKey) -> AppResult<Uri> {
        self.signed_url(key.as_ref(), Method::GET).await
    }

    async fn download_object(&self, key: &AssetKey) -> AppResult<Bytes> {
        self.read(key.as_ref(), usize::MAX)
            .await
            .map(|(_, body)| body)
    }

    async fn head_object(&self, key: &AssetKey) -> AppResult<HeadObjectResponse> {
        self.control
            .get_object()
            .set_bucket(self.bucket_name())
            .set_object(key.as_ref().as_str())
            .send()
            .await
            .map_err(Internal.from_srcf())?;
        Ok(HeadObjectResponse {
            gcs_path: format!("gs://{}/{}", self.bucket, key),
        })
    }

    async fn copy_object(&self, src_key: &AssetKey, dest_key: &AssetKey) -> AppResult<()> {
        let mut token = String::new();
        loop {
            let response = self
                .control
                .rewrite_object()
                .set_source_bucket(self.bucket_name())
                .set_source_object(src_key.as_ref().as_str())
                .set_destination_bucket(self.bucket_name())
                .set_destination_name(dest_key.as_ref().as_str())
                .set_rewrite_token(token)
                .send()
                .await
                .map_err(Internal.from_srcf())?;
            if response.done {
                return Ok(());
            }
            token = response.rewrite_token;
            if token.is_empty() {
                return Err(Internal.with("Missing GCS rewrite token"));
            }
        }
    }

    async fn delete_object(&self, key: &AssetKey) -> AppResult<()> {
        self.control
            .delete_object()
            .set_bucket(self.bucket_name())
            .set_object(key.as_ref().as_str())
            .send()
            .await
            .map_err(Internal.from_srcf())?;
        Ok(())
    }
}
