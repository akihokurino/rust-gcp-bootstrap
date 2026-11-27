use actix_web::HttpServer;

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    let app = match app::app().await {
        Ok(res) => res,
        Err(err) => {
            panic!("Failed to initialize app: {:?}", err);
        }
    };

    let _sentry = app.error_notifier.init();
    app::init_log();

    let port = app.env.port;
    let host = if app.env.is_local_development() {
        "127.0.0.1"
    } else {
        "0.0.0.0"
    };
    let application = api::Application::new(app.clone()).await;
    let app_factory = move || application.build();

    HttpServer::new(app_factory).bind((host, port))?.run().await
}
