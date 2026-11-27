mod rollback;
mod stubs;

use crate::env::Env;
use crate::infra::firestore::{self, order, order_detail, user};
use std::net::SocketAddr;
use std::sync::Arc;

pub async fn application() -> crate::App {
    let endpoint: SocketAddr = std::env::var("FIRESTORE_EMULATOR_HOST")
        .expect("run mise run test:integration")
        .parse()
        .expect("invalid Firestore emulator address");
    assert!(
        endpoint.ip().is_loopback(),
        "Firestore tests require a local emulator"
    );
    let env = Env {
        port: 0,
        cors_allowed_origins: vec!["https://app.example.test".into()],
        google_project_id: "demo-rust-gcp-bootstrap".into(),
        firebase_project_id: String::new(),
        firestore_database_id: "(default)".into(),
        admin_emails: vec![],
        storage_bucket: String::new(),
        resize_images: false,
        pubsub_topic: String::new(),
        cloud_tasks_queue: String::new(),
        cloud_tasks_handler_url: String::new(),
        cloud_tasks_invoker_service_account: String::new(),
        sync_task_url: String::new(),
        from_email_address: String::new(),
        sendgrid_api_key: String::new(),
        sentry_dsn: None,
        local_development: false,
    };
    let db = firestore::new(&env).await.unwrap();
    let services = Arc::new(stubs::Services);
    let auth = Arc::new(stubs::Auth);
    crate::App {
        env,
        error_notifier: Arc::new(crate::infra::sentry::Adapter::new(
            sentry::Client::from_config(sentry::ClientOptions::default()),
            true,
        )),
        admin_auth: auth.clone(),
        user_auth: auth,
        storage: Some(services.clone()),
        mail: services.clone(),
        pubsub_task_queue: services.clone(),
        cloud_tasks_queue: services.clone(),
        remote_function: services,
        user_repository: Arc::new(user::Repository::new(db.clone())),
        order_repository: Arc::new(order::Repository::new(db.clone())),
        order_detail_repository: Arc::new(rollback::RejectDetail(order_detail::Repository::new(
            db.clone(),
        ))),
        firestore: db,
        image_cdn: None,
    }
}

pub async fn stored_detail_names(app: &crate::App) -> Vec<String> {
    app.order_detail_repository
        .find(crate::adapter::DbConn::Db)
        .await
        .unwrap()
        .into_iter()
        .map(|detail| detail.product_name.to_string())
        .collect()
}
