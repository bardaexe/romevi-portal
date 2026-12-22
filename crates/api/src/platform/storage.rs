// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Object storage for asset packages and downloads: any S3-compatible service (not AWS-specific:
//! Cloudflare R2, Backblaze B2, Wasabi, MinIO), a local folder in development, memory in tests.
//!
//! With S3, a download is a short-lived signed URL, so file bytes never pass through the API.
//! Without it, the API streams the file itself.

use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use axum::http::Method;
use object_store::aws::{AmazonS3, AmazonS3Builder};
use object_store::local::LocalFileSystem;
use object_store::memory::InMemory;
use object_store::path::Path;
use object_store::signer::Signer;
use object_store::{ObjectStore, PutPayload};

use crate::platform::config::StorageConfig;

#[derive(Clone)]
pub struct Storage {
    pub store: Arc<dyn ObjectStore>,
    signer: Option<Arc<AmazonS3>>,
}

impl Storage {
    pub fn new(config: &StorageConfig) -> anyhow::Result<Self> {
        Ok(match config {
            StorageConfig::S3 {
                endpoint,
                bucket,
                region,
                access_key_id,
                secret_access_key,
            } => {
                let s3 = Arc::new(
                    AmazonS3Builder::new()
                        .with_endpoint(endpoint)
                        .with_bucket_name(bucket)
                        .with_region(region)
                        .with_access_key_id(access_key_id)
                        .with_secret_access_key(secret_access_key.as_str())
                        .with_virtual_hosted_style_request(false)
                        .build()?,
                );
                Self {
                    store: s3.clone(),
                    signer: Some(s3),
                }
            }
            StorageConfig::Local(directory) => {
                std::fs::create_dir_all(directory)?;
                Self {
                    store: Arc::new(LocalFileSystem::new_with_prefix(directory)?),
                    signer: None,
                }
            }
            StorageConfig::Memory => Self {
                store: Arc::new(InMemory::new()),
                signer: None,
            },
        })
    }

    pub async fn put(&self, key: &str, bytes: Vec<u8>) -> anyhow::Result<()> {
        self.store
            .put(&Path::parse(key)?, PutPayload::from(bytes))
            .await?;
        Ok(())
    }

    pub async fn get(&self, key: &str) -> anyhow::Result<bytes::Bytes> {
        Ok(self.store.get(&Path::parse(key)?).await?.bytes().await?)
    }

    /// How many bytes `key` holds.
    pub async fn size(&self, key: &str) -> anyhow::Result<u64> {
        Ok(self.store.head(&Path::parse(key)?).await?.size)
    }

    /// Part of a file: the bytes of `range`, which must start inside it.
    pub async fn range(&self, key: &str, range: Range<u64>) -> anyhow::Result<bytes::Bytes> {
        Ok(self.store.get_range(&Path::parse(key)?, range).await?)
    }

    pub async fn delete(&self, key: &str) -> anyhow::Result<()> {
        match self.store.delete(&Path::parse(key)?).await {
            Ok(()) | Err(object_store::Error::NotFound { .. }) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    pub async fn exists(&self, key: &str) -> anyhow::Result<bool> {
        match self.store.head(&Path::parse(key)?).await {
            Ok(_) => Ok(true),
            Err(object_store::Error::NotFound { .. }) => Ok(false),
            Err(error) => Err(error.into()),
        }
    }

    /// A URL that uploads `key` with a PUT for `ttl`, when the store can make one: release
    /// tooling sends files straight to storage, never through the API.
    pub async fn signed_put(&self, key: &str, ttl: Duration) -> anyhow::Result<Option<String>> {
        match &self.signer {
            Some(s3) => Ok(Some(
                s3.signed_url(Method::PUT, &Path::parse(key)?, ttl)
                    .await?
                    .to_string(),
            )),
            None => Ok(None),
        }
    }

    /// A URL that downloads `key` for `ttl`, when the store can make one.
    pub async fn signed_get(&self, key: &str, ttl: Duration) -> anyhow::Result<Option<String>> {
        match &self.signer {
            Some(s3) => Ok(Some(
                s3.signed_url(Method::GET, &Path::parse(key)?, ttl)
                    .await?
                    .to_string(),
            )),
            None => Ok(None),
        }
    }
}
