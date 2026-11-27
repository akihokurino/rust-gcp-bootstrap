use crate::adapter::{
    AdminAuth, ErrorNotifier, ImageCdn, Mail, RemoteFunction, Storage, TaskQueue, UserAuth,
};
use crate::domain::order::OrderRepository;
use crate::domain::order::detail::OrderDetailRepository;
use crate::domain::user::UserRepository;
use crate::errors::{AppError, Kind::Internal};
use crate::infra::{cloud_tasks, firebase, image_optimizer, sendgrid, storage};
use sentry::types::Dsn;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::OnceCell;

pub mod adapter;
pub mod domain;
mod env;
pub mod errors;
mod infra;
pub mod jwt;
pub mod util;

#[cfg(feature = "integration-tests")]
#[doc(hidden)]
pub mod test_support;

pub type AppResult<T> = Result<T, AppError>;

#[derive(Clone)]
pub struct App {
    pub env: env::Env,
    pub storage: Option<Arc<dyn Storage>>,
    pub mail: Arc<dyn Mail>,
    pub error_notifier: Arc<dyn ErrorNotifier>,
    pub admin_auth: Arc<dyn AdminAuth>,
    pub pubsub_task_queue: Arc<dyn TaskQueue>,
    pub cloud_tasks_queue: Arc<dyn TaskQueue>,
    pub remote_function: Arc<dyn RemoteFunction>,
    pub firestore: firestore::FirestoreDb,
    pub user_repository: Arc<dyn UserRepository>,
    pub order_repository: Arc<dyn OrderRepository>,
    pub order_detail_repository: Arc<dyn OrderDetailRepository>,
    pub image_cdn: Option<Arc<dyn ImageCdn>>,
    pub user_auth: Arc<dyn UserAuth>,
}

impl std::fmt::Debug for App {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("App").finish_non_exhaustive()
    }
}

static APP: OnceCell<App> = OnceCell::const_new();

pub async fn app() -> AppResult<&'static App> {
    APP.get_or_try_init(async || {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let env = env::Env::new()?;
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(Internal.from_srcf())?;
        let credentials = google_cloud_auth::credentials::Builder::default()
            .with_scopes(["https://www.googleapis.com/auth/cloud-platform"])
            .build_access_token_credentials()
            .map_err(Internal.from_srcf())?;
        let client = firebase::Client::new(http.clone(), credentials.clone());
        let auth = Arc::new(firebase::auth::Adapter::new(
            env.firebase_project_id.clone(),
            env.admin_emails.clone(),
            client,
        ));
        let firestore = infra::firestore::new(&env).await?;
        let storage = storage::Adapter::from_config(&env.storage_bucket)
            .await?
            .map(Arc::new);
        let image_cdn = storage
            .as_ref()
            .filter(|_| env.resize_images)
            .map(|storage| {
                Arc::new(image_optimizer::Adapter::new(storage.clone())) as Arc<dyn ImageCdn>
            });
        let dsn = env
            .sentry_dsn
            .as_deref()
            .map(str::parse::<Dsn>)
            .transpose()
            .map_err(Internal.from_srcf())?;
        let mut sentry_options = sentry::ClientOptions::default();
        sentry_options.dsn = dsn;
        let error_notifier = Arc::new(infra::sentry::Adapter::new(
            sentry::Client::from_config(sentry::apply_defaults(sentry_options)),
            env.is_local_development(),
        ));
        adapter::set_global_error_notifier(error_notifier.clone());
        Ok(App {
            storage: storage.map(|value| value as Arc<dyn Storage>),
            mail: Arc::new(sendgrid::Adapter::new(
                http.clone(),
                env.from_email_address.clone(),
                env.sendgrid_api_key.clone(),
            )),
            error_notifier,
            pubsub_task_queue: Arc::new(cloud_tasks::PubSub::new(
                http.clone(),
                credentials.clone(),
            )),
            cloud_tasks_queue: Arc::new(cloud_tasks::Queue::new(
                http.clone(),
                credentials,
                env.cloud_tasks_handler_url.clone(),
                env.cloud_tasks_invoker_service_account.clone(),
            )),
            remote_function: Arc::new(cloud_tasks::CloudRun::new(http)),
            admin_auth: auth.clone(),
            user_auth: auth,
            user_repository: Arc::new(infra::firestore::user::Repository::new(firestore.clone())),
            order_repository: Arc::new(infra::firestore::order::Repository::new(firestore.clone())),
            order_detail_repository: Arc::new(infra::firestore::order_detail::Repository::new(
                firestore.clone(),
            )),
            firestore,
            image_cdn,
            env,
        })
    })
    .await
}

pub fn init_log() {
    infra::log::init();
}
