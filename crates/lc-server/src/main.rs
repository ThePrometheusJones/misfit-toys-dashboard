use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use tower_http::compression::CompressionLayer;
use tower_http::trace::TraceLayer;
use tracing::info;
use tracing_subscriber::EnvFilter;

mod routes;
mod state;

use state::AppState;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| {
            EnvFilter::new("lc_server=info,lc_core=info,tower_http=info")
        }))
        .init();

    info!("Lab Control v{}", env!("CARGO_PKG_VERSION"));

    // Load node config
    let config_path = std::env::var("LC_CONFIG")
        .unwrap_or_else(|_| {
            let manifest = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
            manifest
                .parent()
                .unwrap()
                .parent()
                .unwrap()
                .join("nodes.toml")
                .to_string_lossy()
                .into_owned()
        });

    let config = lc_core::config::load_config(&config_path)?;
    info!("Loaded {} nodes from {}", config.nodes.len(), config_path);

    let config = Arc::new(config);
    let nodes = Arc::new(tokio::sync::RwLock::new(HashMap::new()));

    // Resolve frontend dist directory
    let dist_dir = std::env::var("LC_DIST_DIR").unwrap_or_else(|_| {
        let manifest_relative = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("lc-frontend")
            .join("dist");
        if manifest_relative.exists() {
            return manifest_relative.to_string_lossy().into_owned();
        }
        format!(
            "{}/.local/share/lab-control/dist",
            std::env::var("HOME").unwrap_or_else(|_| "/home/ken".into())
        )
    });
    info!("Frontend: {dist_dir}");

    let state = AppState {
        nodes: nodes.clone(),
        config: config.clone(),
    };

    // Deploy poll scripts to all reachable nodes
    lc_core::poller::deploy_scripts(&config).await;

    // Spawn background poller
    tokio::spawn(lc_core::poller::start_polling(config, nodes));

    let app = Router::new()
        .merge(routes::api_router())
        .merge(routes::static_router(&dist_dir))
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let bind = std::env::var("LC_BIND").unwrap_or_else(|_| "0.0.0.0:7800".into());
    let addr: SocketAddr = bind.parse()?;
    info!("Listening on {addr}");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .await?;

    Ok(())
}
