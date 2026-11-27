use sentry::integrations::tracing as sentry_tracing;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

pub fn init() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .with(tracing_subscriber::fmt::layer().json().with_ansi(false))
        .with(sentry_tracing::layer().event_filter(|metadata| {
            if *metadata.level() == tracing::Level::ERROR {
                sentry_tracing::EventFilter::Event
            } else {
                sentry_tracing::EventFilter::Ignore
            }
        }))
        .init();
}
