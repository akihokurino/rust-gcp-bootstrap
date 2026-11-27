use crate::{
    AppResult,
    adapter::DbConn,
    env::Env,
    errors::Kind::{Duplicate, Internal, NotFound},
};
use firestore::errors::FirestoreError;
use firestore::{
    FirestoreConsistencySelector, FirestoreDb, FirestoreDbOptions, FirestoreWritePrecondition,
};
use futures::TryStreamExt;
use serde::{Serialize, de::DeserializeOwned};
use std::time::Duration;

pub mod order;
pub mod order_detail;
pub mod user;

pub async fn new(env: &Env) -> AppResult<FirestoreDb> {
    FirestoreDb::with_options(
        FirestoreDbOptions::new(env.google_project_id.clone())
            .with_database_id(env.firestore_database_id.clone())
            .with_request_timeout(Duration::from_secs(10)),
    )
    .await
    .map_err(Internal.from_srcf())
}

pub(super) fn read_db(db: &FirestoreDb, conn: &DbConn<'_, '_>) -> FirestoreDb {
    match conn {
        DbConn::Db => db.clone(),
        DbConn::Tx(tx) => db.clone_with_consistency_selector(
            FirestoreConsistencySelector::Transaction(tx.transaction_id().clone()),
        ),
    }
}

pub(super) async fn insert<T: Serialize + DeserializeOwned + Send + Sync>(
    db: &FirestoreDb,
    conn: DbConn<'_, '_>,
    collection: &str,
    id: &str,
    value: &T,
) -> AppResult<()> {
    match conn {
        DbConn::Db => {
            let _: T = db
                .fluent()
                .insert()
                .into(collection)
                .document_id(id)
                .object(value)
                .execute()
                .await
                .map_err(|error| match error {
                    FirestoreError::DataConflictError(_) => Duplicate.from_src(error),
                    _ => Internal.from_src(error),
                })?;
        }
        DbConn::Tx(tx) => {
            db.fluent()
                .update()
                .in_col(collection)
                .precondition(FirestoreWritePrecondition::Exists(false))
                .document_id(id)
                .object(value)
                .add_to_transaction(tx)
                .map_err(Internal.from_srcf())?;
        }
    }
    Ok(())
}

pub(super) async fn update<T: Serialize + DeserializeOwned + Send + Sync>(
    db: &FirestoreDb,
    conn: DbConn<'_, '_>,
    collection: &str,
    id: &str,
    value: &T,
) -> AppResult<()> {
    let write = db
        .fluent()
        .update()
        .in_col(collection)
        .precondition(FirestoreWritePrecondition::Exists(true))
        .document_id(id)
        .object(value);
    match conn {
        DbConn::Db => {
            let _: T = write.execute().await.map_err(Internal.from_srcf())?;
        }
        DbConn::Tx(tx) => {
            write.add_to_transaction(tx).map_err(Internal.from_srcf())?;
        }
    }
    Ok(())
}

pub(super) async fn delete(
    db: &FirestoreDb,
    conn: DbConn<'_, '_>,
    collection: &str,
    id: &str,
) -> AppResult<()> {
    let write = db.fluent().delete().from(collection).document_id(id);
    match conn {
        DbConn::Db => {
            write.execute().await.map_err(Internal.from_srcf())?;
        }
        DbConn::Tx(tx) => {
            write.add_to_transaction(tx).map_err(Internal.from_srcf())?;
        }
    }
    Ok(())
}

async fn get<T: DeserializeOwned + Send>(
    db: &FirestoreDb,
    conn: &DbConn<'_, '_>,
    collection: &str,
    id: &str,
) -> AppResult<T> {
    read_db(db, conn)
        .fluent()
        .select()
        .by_id_in(collection)
        .obj()
        .one(id)
        .await
        .map_err(Internal.from_srcf())?
        .ok_or_else(|| NotFound.default())
}

async fn get_multi<T: DeserializeOwned + Send>(
    db: &FirestoreDb,
    conn: &DbConn<'_, '_>,
    collection: &str,
    ids: Vec<&str>,
) -> AppResult<Vec<T>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let db = read_db(db, conn);
    db.fluent()
        .select()
        .by_id_in(collection)
        .obj()
        .batch_with_errors(ids)
        .await
        .map_err(Internal.from_srcf())?
        .map_ok(|(_, value)| value)
        .try_filter_map(|value| async { Ok(value) })
        .try_collect()
        .await
        .map_err(Internal.from_srcf())
}

async fn list<T: DeserializeOwned + Send>(
    db: &FirestoreDb,
    conn: &DbConn<'_, '_>,
    collection: &str,
) -> AppResult<Vec<T>> {
    read_db(db, conn)
        .fluent()
        .select()
        .from(collection)
        .obj()
        .query()
        .await
        .map_err(Internal.from_srcf())
}

async fn list_by<T: DeserializeOwned + Send>(
    db: &FirestoreDb,
    conn: &DbConn<'_, '_>,
    collection: &str,
    field: &str,
    values: &[&str],
) -> AppResult<Vec<T>> {
    let db = read_db(db, conn);
    let mut result = Vec::new();
    for values in values.chunks(30) {
        let mut page = db
            .fluent()
            .select()
            .from(collection)
            .filter(|q| q.field(field).is_in(values.to_vec()))
            .obj()
            .query()
            .await
            .map_err(Internal.from_srcf())?;
        result.append(&mut page);
    }
    Ok(result)
}
