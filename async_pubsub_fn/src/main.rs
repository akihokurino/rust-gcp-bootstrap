use actix_web::{App, HttpResponse, HttpServer, error, web};
use app::domain::types::task::AsyncTaskPayload;
use base64::Engine;
use serde::Deserialize;

#[derive(Deserialize)]
struct PushEnvelope {
    message: Message,
}

#[derive(Deserialize)]
struct Message {
    data: String,
}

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

async fn handle(request: web::Json<PushEnvelope>) -> actix_web::Result<HttpResponse> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&request.message.data)
        .map_err(error::ErrorBadRequest)?;
    let task: AsyncTaskPayload = serde_json::from_slice(&bytes).map_err(error::ErrorBadRequest)?;
    tracing::info!("Task name: {}", task.name);
    Ok(HttpResponse::NoContent().finish())
}
