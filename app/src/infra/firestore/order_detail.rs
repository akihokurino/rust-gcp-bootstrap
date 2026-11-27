use crate::AppResult;
use crate::adapter::DbConn;
use crate::domain::order::detail::{Detail, Id, OrderDetailRepository};
use crate::errors::Kind::Internal;
use async_trait::async_trait;
use firestore::{FirestoreDb, jiff::Timestamp};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::time::SystemTime;

const COLLECTION: &str = "order_details";

#[derive(Deserialize, Serialize)]
struct Dao {
    id: String,
    order_id: String,
    product_name: String,
    quantity: u32,
    #[serde(with = "firestore::serialize_as_timestamp")]
    created_at: Timestamp,
    #[serde(with = "firestore::serialize_as_timestamp")]
    updated_at: Timestamp,
}

impl TryFrom<Dao> for Detail {
    type Error = String;

    fn try_from(value: Dao) -> Result<Self, Self::Error> {
        Ok(Self {
            id: value.id.into(),
            order_id: value.order_id.into(),
            product_name: value.product_name.try_into()?,
            quantity: value.quantity,
            created_at: SystemTime::from(value.created_at).into(),
            updated_at: SystemTime::from(value.updated_at).into(),
        })
    }
}

impl TryFrom<Detail> for Dao {
    type Error = firestore::jiff::Error;

    fn try_from(value: Detail) -> Result<Self, Self::Error> {
        Ok(Self {
            id: value.id.into(),
            order_id: value.order_id.into(),
            product_name: value.product_name.into(),
            quantity: value.quantity,
            created_at: SystemTime::from(value.created_at).try_into()?,
            updated_at: SystemTime::from(value.updated_at).try_into()?,
        })
    }
}

#[derive(Clone)]
pub struct Repository {
    db: FirestoreDb,
}

impl Repository {
    pub fn new(db: FirestoreDb) -> Self {
        Self { db }
    }
}

#[async_trait]
impl OrderDetailRepository for Repository {
    async fn find(&self, db: DbConn<'_, '_>) -> AppResult<Vec<Detail>> {
        sorted(super::list(&self.db, &db, COLLECTION).await?)
    }

    async fn find_by_order(
        &self,
        db: DbConn<'_, '_>,
        order_id: &crate::domain::order::Id,
    ) -> AppResult<Vec<Detail>> {
        self.get_multi_by_order(db, vec![order_id]).await
    }

    async fn get_multi_by_order(
        &self,
        db: DbConn<'_, '_>,
        ids: Vec<&crate::domain::order::Id>,
    ) -> AppResult<Vec<Detail>> {
        let ids: Vec<&str> = ids.into_iter().map(|id| id.as_str()).collect();
        let values: Vec<Dao> = super::list_by(&self.db, &db, COLLECTION, "order_id", &ids).await?;
        sorted(values)
    }

    async fn get(&self, db: DbConn<'_, '_>, id: &Id) -> AppResult<Detail> {
        let value: Dao = super::get(&self.db, &db, COLLECTION, id.as_str()).await?;
        value.try_into().map_err(Internal.withf())
    }

    async fn get_multi(&self, db: DbConn<'_, '_>, ids: Vec<&Id>) -> AppResult<Vec<Detail>> {
        let ids = ids.into_iter().map(|id| id.as_str()).collect();
        sorted(super::get_multi(&self.db, &db, COLLECTION, ids).await?)
    }

    async fn insert(&self, db: DbConn<'_, '_>, value: Detail) -> AppResult<()> {
        let value: Dao = value.try_into().map_err(Internal.from_srcf())?;
        super::insert(&self.db, db, COLLECTION, &value.id, &value).await
    }

    async fn update(&self, db: DbConn<'_, '_>, value: Detail) -> AppResult<()> {
        let value: Dao = value.try_into().map_err(Internal.from_srcf())?;
        super::update(&self.db, db, COLLECTION, &value.id, &value).await
    }

    async fn delete(&self, db: DbConn<'_, '_>, id: &Id) -> AppResult<()> {
        super::delete(&self.db, db, COLLECTION, id.as_str()).await
    }
}

fn sorted(mut values: Vec<Dao>) -> AppResult<Vec<Detail>> {
    values.sort_by_key(|value| Reverse(value.created_at));
    values
        .into_iter()
        .map(|value| value.try_into().map_err(Internal.withf()))
        .collect()
}
