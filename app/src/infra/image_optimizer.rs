use super::storage;
use crate::AppResult;
use crate::adapter::ImageCdn;
use crate::domain::types::{asset_key::AssetKey, image_size::ImageSize};
use crate::errors::Kind::{BadRequest, Internal};
use async_trait::async_trait;
use bytes::Bytes;
use http::{Method, Uri};
use image::imageops::FilterType;
use image::{ImageFormat, ImageReader, Limits};
use std::io::Cursor;
use std::sync::Arc;
use tokio::sync::Semaphore;

pub struct Adapter {
    storage: Arc<storage::Adapter>,
    jobs: Semaphore,
}

impl Adapter {
    pub fn new(storage: Arc<storage::Adapter>) -> Self {
        Self {
            storage,
            jobs: Semaphore::new(2),
        }
    }
}

#[async_trait]
impl ImageCdn for Adapter {
    async fn presign_for_get(&self, key: &AssetKey, size: ImageSize) -> AppResult<Uri> {
        let permit = self.jobs.acquire().await.map_err(Internal.from_srcf())?;
        let (generation, body) = self.storage.read(key.as_ref(), 16 * 1024 * 1024).await?;
        let resized = tokio::task::spawn_blocking(move || resize(body, size.width()))
            .await
            .map_err(Internal.from_srcf())??;
        drop(permit);
        let name = format!("resized/{}/{}/{}.webp", size.width(), generation, key);
        self.storage.write(&name, resized, "image/webp").await?;
        self.storage.signed_url(&name, Method::GET).await
    }
}

fn resize(body: Bytes, width: u32) -> AppResult<Bytes> {
    let mut reader = ImageReader::new(Cursor::new(body))
        .with_guessed_format()
        .map_err(BadRequest.from_srcf())?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().map_err(BadRequest.from_srcf())?;
    let width = width.min(image.width());
    let mut result = Cursor::new(Vec::new());
    image
        .resize(width, image.height(), FilterType::Triangle)
        .write_to(&mut result, ImageFormat::WebP)
        .map_err(Internal.from_srcf())?;
    Ok(Bytes::from(result.into_inner()))
}
