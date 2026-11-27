use actix_web::{App, HttpResponse, HttpServer, web};
use app::domain::types::task::AsyncTaskPayload;

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    let app = app::app().await.map_err(std::io::Error::other)?;
    let _sentry = app.error_notifier.init();
    app::init_log();
    HttpServer::new(|| {
        App::new()
            .app_data(web::JsonConfig::default().limit(256 * 1024))
            .route("/", web::post().to(handle))
    })
    .bind(("0.0.0.0", app.env.port))?
    .run()
    .await
}

async fn handle(task: web::Json<AsyncTaskPayload>) -> HttpResponse {
    tracing::info!("Task name: {}", task.name);
    HttpResponse::NoContent().finish()
}
