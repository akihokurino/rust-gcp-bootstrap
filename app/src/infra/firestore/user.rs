use crate::AppResult;
use crate::adapter::DbConn;
use crate::domain::user::{Id, User, UserRepository};
use crate::errors::Kind::Internal;
use async_trait::async_trait;
use firestore::{FirestoreDb, jiff::Timestamp};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::time::SystemTime;

const COLLECTION: &str = "users";

#[derive(Deserialize, Serialize)]
struct Dao {
    id: String,
    name: String,
    birthdate: crate::domain::types::time::Date,
    gender: String,
    #[serde(with = "firestore::serialize_as_timestamp")]
    created_at: Timestamp,
    #[serde(with = "firestore::serialize_as_timestamp")]
    updated_at: Timestamp,
}

impl TryFrom<Dao> for User {
    type Error = String;

    fn try_from(value: Dao) -> Result<Self, Self::Error> {
        Ok(Self {
            id: value.id.into(),
            name: value.name.try_into()?,
            birthdate: value.birthdate,
            gender: value.gender.try_into()?,
            created_at: SystemTime::from(value.created_at).into(),
            updated_at: SystemTime::from(value.updated_at).into(),
        })
    }
}

impl TryFrom<User> for Dao {
    type Error = firestore::jiff::Error;

    fn try_from(value: User) -> Result<Self, Self::Error> {
        Ok(Self {
            id: value.id.into(),
            name: value.name.into(),
            birthdate: value.birthdate,
            gender: value.gender.into(),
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
impl UserRepository for Repository {
    async fn find(&self, db: DbConn<'_, '_>) -> AppResult<Vec<User>> {
        sorted(super::list(&self.db, &db, COLLECTION).await?)
    }

    async fn get(&self, db: DbConn<'_, '_>, id: &Id) -> AppResult<User> {
        let value: Dao = super::get(&self.db, &db, COLLECTION, id.as_str()).await?;
        value.try_into().map_err(Internal.withf())
    }

    async fn get_multi(&self, db: DbConn<'_, '_>, ids: Vec<&Id>) -> AppResult<Vec<User>> {
        let ids = ids.into_iter().map(|id| id.as_str()).collect();
        sorted(super::get_multi(&self.db, &db, COLLECTION, ids).await?)
    }

    async fn insert(&self, db: DbConn<'_, '_>, value: User) -> AppResult<()> {
        let value: Dao = value.try_into().map_err(Internal.from_srcf())?;
        super::insert(&self.db, db, COLLECTION, &value.id, &value).await
    }

    async fn update(&self, db: DbConn<'_, '_>, value: User) -> AppResult<()> {
        let value: Dao = value.try_into().map_err(Internal.from_srcf())?;
        super::update(&self.db, db, COLLECTION, &value.id, &value).await
    }

    async fn delete(&self, db: DbConn<'_, '_>, id: &Id) -> AppResult<()> {
        super::delete(&self.db, db, COLLECTION, id.as_str()).await
    }
}

fn sorted(mut values: Vec<Dao>) -> AppResult<Vec<User>> {
    values.sort_by_key(|value| Reverse(value.created_at));
    values
        .into_iter()
        .map(|value| value.try_into().map_err(Internal.withf()))
        .collect()
}
