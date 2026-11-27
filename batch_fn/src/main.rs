#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app = app::app().await?;
    let _sentry = app.error_notifier.init();
    app::init_log();
    let payload = std::env::var("TASK_PAYLOAD").unwrap_or_else(|_| "{}".into());
    let payload: serde_json::Value = serde_json::from_str(&payload)?;
    tracing::info!("Batch task started with payload: {:?}", payload);
    Ok(())
}
