use std::{process::ExitCode, sync::Arc};

use crewboard_api::{
    AppState, build_app,
    config::{Config, LogFormat},
    db,
};
use tokio::net::TcpListener;
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> ExitCode {
    let _ = dotenvy::dotenv();

    let config = match Config::from_env() {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!("configuration error: {err}");
            return ExitCode::FAILURE;
        }
    };

    init_tracing(config.log_format);

    if let Err(err) = run(config).await {
        tracing::error!(error = %err, "server exited with error");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

async fn run(config: Config) -> Result<(), Box<dyn std::error::Error>> {
    if config.run_migrations_on_boot {
        let admin_url = config
            .database_admin_url
            .as_deref()
            .unwrap_or(&config.database_url);
        let admin_pool = db::connect_pool(admin_url, 2).await?;
        tracing::info!("running PostgreSQL migrations");
        db::run_migrations(&admin_pool).await?;
        admin_pool.close().await;
    }

    let pool = db::connect_pool(&config.database_url, 16).await?;
    let bind_addr = config.bind_addr;

    let state = AppState::new(pool, Arc::new(config));
    state.start_event_listener();

    let (app, _) = build_app(state);
    let listener = TcpListener::bind(bind_addr).await?;
    tracing::info!(%bind_addr, "crewboard-api listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    tracing::info!("crewboard-api stopped cleanly");
    Ok(())
}

fn init_tracing(format: LogFormat) {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("crewboard_api=info,tower_http=info,sqlx=warn"));

    let registry = tracing_subscriber::registry().with(filter);
    match format {
        LogFormat::Json => registry.with(tracing_subscriber::fmt::layer().json()).init(),
        LogFormat::Pretty => registry.with(tracing_subscriber::fmt::layer()).init(),
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(err) = tokio::signal::ctrl_c().await {
            tracing::error!(error = %err, "failed to listen for Ctrl+C");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sig) => {
                sig.recv().await;
            }
            Err(err) => {
                tracing::error!(error = %err, "failed to listen for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
