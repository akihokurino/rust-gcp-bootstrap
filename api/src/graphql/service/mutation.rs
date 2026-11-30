use crate::graphql::GraphResult;
use crate::graphql::service::AppContext;
use crate::graphql::service::AppResult;
use crate::graphql::service::AuthorizedUserId;
use crate::graphql::service::types::order::{Order, OrderPayload};
use crate::graphql::service::types::user::{Me, MePayload};
use crate::graphql::shared::auth::require_authentication;
use crate::graphql::shared::types::enum_value::Gender;
use crate::graphql::shared::types::{BoolPayload, Date};
use app::domain;
use app::domain::types::asset_key::AssetKey;
use app::errors::Kind::BadRequest;
use app::errors::Kind::Forbidden;
use app::errors::Kind::Internal;
use async_graphql::{Context, Enum, InputObject, MergedObject, Object, SimpleObject};
use rand::RngExt;

#[derive(MergedObject, Default)]
pub struct MutationRoot(DefaultMutation);

#[derive(Default)]
pub struct DefaultMutation;
#[Object(guard = "require_authentication::<AuthorizedUserId>")]
impl DefaultMutation {
    async fn pre_sign_upload(
        &self,
        ctx: &Context<'_>,
        input: PreSignUploadInput,
    ) -> GraphResult<PreSignUploadPayload> {
        let uid = ctx.verified_user_id()?;
        let app = ctx.data::<app::App>()?;

        let file_id = base_62::encode(&rand::rng().random::<[u8; 16]>());

        let key = format!("{}/{}/{}", input.path.path_string(), uid.as_str(), file_id);
        let asset_key: AssetKey = key.clone().try_into().map_err(BadRequest.withf())?;
        if !asset_key.is_owned_by(&uid) {
            return Err(Forbidden.default().into());
        }
        let url = app
            .storage
            .as_ref()
            .ok_or_else(|| Internal.with("STORAGE_BUCKET is required"))?
            .presign_for_upload(&asset_key)
            .await?;
        Ok(PreSignUploadPayload {
            file_id,
            key,
            url: url.to_string(),
        })
    }

    async fn call_async_task(&self, ctx: &Context<'_>) -> GraphResult<BoolPayload> {
        let app = ctx.data::<app::App>()?;
        if !app.env.is_local_development() {
            return Err(Forbidden.default().into());
        }
        let payload = domain::types::task::AsyncTaskPayload {
            name: "My Async Task".to_string(),
        };
        app.pubsub_task_queue
            .publish(
                serde_json::to_value(&payload).map_err(Internal.from_srcf())?,
                &app.env.pubsub_topic,
            )
            .await?;
        app.cloud_tasks_queue
            .publish(
                serde_json::to_value(&payload).map_err(Internal.from_srcf())?,
                &app.env.cloud_tasks_queue,
            )
            .await?;
        Ok(true.into())
    }

    async fn call_sync_task(&self, ctx: &Context<'_>) -> GraphResult<BoolPayload> {
        let app = ctx.data::<app::App>()?;
        if !app.env.is_local_development() {
            return Err(Forbidden.default().into());
        }
        let payload = domain::types::task::SyncTaskPayload {
            name: "My Sync Task".to_string(),
        };
        let resp_value = app
            .remote_function
            .invoke(
                serde_json::to_value(&payload).map_err(Internal.from_srcf())?,
                &app.env.sync_task_url,
            )
            .await?;
        let resp: domain::types::task::SyncTaskResponse =
            serde_json::from_value(resp_value).map_err(Internal.from_srcf())?;
        tracing::info!("Sync task response: {:?}", resp);
        Ok(true.into())
    }

    async fn user_create(
        &self,
        ctx: &Context<'_>,
        input: UserCreateInput,
    ) -> GraphResult<MePayload> {
        let uid = ctx.verified_user_id()?;
        let app = ctx.data::<app::App>()?;

        let user = domain::user::User::new(
            uid,
            input.name.try_into().map_err(BadRequest.withf())?,
            input.birthdate.0,
            input.gender.into(),
        );

        app.user_repository
            .insert(app::adapter::DbConn::Db, user.clone())
            .await?;

        Ok(Me::from(user).into())
    }

    async fn user_update(
        &self,
        ctx: &Context<'_>,
        input: UserUpdateInput,
    ) -> GraphResult<MePayload> {
        let uid = ctx.verified_user_id()?;
        let app = ctx.data::<app::App>()?;

        let mut tx = app
            .firestore
            .begin_transaction()
            .await
            .map_err(Internal.from_srcf())?;
        let user = app
            .user_repository
            .get(app::adapter::DbConn::Tx(&mut tx), &uid)
            .await?;
        let user = user.update(
            input.name.try_into().map_err(BadRequest.withf())?,
            input.birthdate.0,
            input.gender.into(),
        );
        app.user_repository
            .update(app::adapter::DbConn::Tx(&mut tx), user.clone())
            .await?;
        tx.commit().await.map_err(Internal.from_srcf())?;

        Ok(Me::from(user).into())
    }

    async fn user_delete(&self, ctx: &Context<'_>) -> GraphResult<BoolPayload> {
        let uid = ctx.verified_user_id()?;
        let app = ctx.data::<app::App>()?;

        let mut tx = app
            .firestore
            .begin_transaction()
            .await
            .map_err(Internal.from_srcf())?;
        let user = app
            .user_repository
            .get(app::adapter::DbConn::Tx(&mut tx), &uid)
            .await?;
        let orders = app
            .order_repository
            .find_by_user(app::adapter::DbConn::Tx(&mut tx), &user.id)
            .await?;
        if !orders.is_empty() {
            return Err(Forbidden.with("Cannot delete a user with orders").into());
        }
        app.user_repository
            .delete(app::adapter::DbConn::Tx(&mut tx), &user.id)
            .await?;
        tx.commit().await.map_err(Internal.from_srcf())?;

        Ok(true.into())
    }

    async fn order_create(
        &self,
        ctx: &Context<'_>,
        input: OrderCreateInput,
    ) -> GraphResult<OrderPayload> {
        let uid = ctx.verified_user_id()?;
        let app = ctx.data::<app::App>()?;

        let mut tx = app
            .firestore
            .begin_transaction()
            .await
            .map_err(Internal.from_srcf())?;
        let me = app
            .user_repository
            .get(app::adapter::DbConn::Tx(&mut tx), &uid)
            .await?;
        let order = domain::order::Order::new(&me);
        let details = input
            .details
            .into_iter()
            .map(|d| {
                let name: domain::order::detail::Name =
                    match d.name.try_into().map_err(BadRequest.withf()) {
                        Ok(name) => name,
                        Err(_) => {
                            return Err(BadRequest.with("Invalid product name"));
                        }
                    };
                Ok(domain::order::detail::Detail::new(&order, name, d.quantity))
            })
            .collect::<AppResult<Vec<domain::order::detail::Detail>>>()?;
        app.order_repository
            .insert(app::adapter::DbConn::Tx(&mut tx), order.clone())
            .await?;
        for detail in details {
            app.order_detail_repository
                .insert(app::adapter::DbConn::Tx(&mut tx), detail)
                .await?;
        }
        tx.commit().await.map_err(Internal.from_srcf())?;

        Ok(Order::from(order).into())
    }
}

#[derive(InputObject)]
struct UserCreateInput {
    pub name: String,
    pub birthdate: Date,
    pub gender: Gender,
}

#[derive(InputObject)]
struct UserUpdateInput {
    pub name: String,
    pub birthdate: Date,
    pub gender: Gender,
}

#[derive(InputObject)]
struct OrderCreateInput {
    #[graphql(validator(max_items = 100))]
    pub details: Vec<OrderDetailCreateInput>,
}

#[derive(InputObject)]
struct OrderDetailCreateInput {
    pub name: String,
    pub quantity: u32,
}

#[derive(InputObject)]
struct PreSignUploadInput {
    pub path: PreSignUploadPath,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Enum)]
enum PreSignUploadPath {
    Asset,
    Temp,
}

impl PreSignUploadPath {
    pub fn path_string(&self) -> String {
        match self {
            PreSignUploadPath::Asset => "asset".to_string(),
            PreSignUploadPath::Temp => "tmp".to_string(),
        }
    }
}

#[derive(SimpleObject)]
struct PreSignUploadPayload {
    pub file_id: String,
    pub key: String,
    pub url: String,
}
