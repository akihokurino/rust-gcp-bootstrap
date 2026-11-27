use crate::AppResult;
use crate::errors::Kind::Internal;

#[derive(Clone)]
pub struct Env {
    pub port: u16,
    pub cors_allowed_origins: Vec<String>,
    pub google_project_id: String,
    pub firebase_project_id: String,
    pub firestore_database_id: String,
    pub admin_emails: Vec<String>,
    pub storage_bucket: String,
    pub resize_images: bool,
    pub pubsub_topic: String,
    pub cloud_tasks_queue: String,
    pub cloud_tasks_handler_url: String,
    pub cloud_tasks_invoker_service_account: String,
    pub sync_task_url: String,
    pub from_email_address: String,
    pub sendgrid_api_key: String,
    pub sentry_dsn: Option<String>,
    pub(crate) local_development: bool,
}

impl Env {
    pub fn new() -> AppResult<Self> {
        let value = |key| std::env::var(key).unwrap_or_default();
        let google_project_id = value("GOOGLE_CLOUD_PROJECT");
        if google_project_id.is_empty() {
            return Err(Internal.with("GOOGLE_CLOUD_PROJECT is required"));
        }
        let local_development = cfg!(debug_assertions)
            && value("ENV") == "local"
            && std::env::var_os("K_SERVICE").is_none()
            && std::env::var_os("CLOUD_RUN_JOB").is_none();
        if !local_development && std::env::var_os("FIRESTORE_EMULATOR_HOST").is_some() {
            return Err(Internal.with("FIRESTORE_EMULATOR_HOST requires local development"));
        }
        let list = |key| {
            value(key)
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_owned)
                .collect()
        };
        let port = match std::env::var("PORT") {
            Ok(port) => port.parse().map_err(Internal.from_srcf())?,
            Err(_) => 8080,
        };
        Ok(Self {
            port,
            cors_allowed_origins: list("CORS_ALLOWED_ORIGINS"),
            firebase_project_id: std::env::var("FIREBASE_PROJECT_ID")
                .ok()
                .filter(|id| !id.is_empty())
                .unwrap_or_else(|| google_project_id.clone()),
            google_project_id,
            firestore_database_id: std::env::var("FIRESTORE_DATABASE_ID")
                .ok()
                .filter(|id| !id.is_empty())
                .unwrap_or_else(|| "(default)".into()),
            admin_emails: list("ADMIN_EMAILS"),
            storage_bucket: value("STORAGE_BUCKET"),
            resize_images: value("RESIZE_IMAGES") == "true",
            pubsub_topic: value("PUBSUB_TOPIC"),
            cloud_tasks_queue: value("CLOUD_TASKS_QUEUE"),
            cloud_tasks_handler_url: value("CLOUD_TASKS_HANDLER_URL"),
            cloud_tasks_invoker_service_account: value("CLOUD_TASKS_INVOKER_SERVICE_ACCOUNT"),
            sync_task_url: value("SYNC_TASK_URL"),
            from_email_address: value("FROM_EMAIL_ADDRESS"),
            sendgrid_api_key: value("SENDGRID_API_KEY"),
            sentry_dsn: std::env::var("SENTRY_DSN")
                .ok()
                .filter(|dsn| !dsn.is_empty()),
            local_development,
        })
    }

    pub fn is_local_development(&self) -> bool {
        self.local_development
    }
}
