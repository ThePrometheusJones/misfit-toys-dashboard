pub mod capture;
pub mod nodes;
pub mod terminal;

use axum::Router;
use axum::routing::{get, post};
use tower_http::services::{ServeDir, ServeFile};

use crate::state::AppState;

pub fn api_router() -> Router<AppState> {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/nodes", get(nodes::list_nodes))
        .route("/api/nodes/{id}", get(nodes::get_node))
        .route("/api/config", get(nodes::get_config))
        .route("/api/terminal/{node_id}", get(terminal::terminal_ws))
        .route("/api/capture/{node_id}", post(capture::capture_traffic))
}

pub fn static_router(dist_dir: &str) -> Router<AppState> {
    let serve_dir = ServeDir::new(dist_dir)
        .not_found_service(ServeFile::new(format!("{}/index.html", dist_dir)));
    Router::new().fallback_service(serve_dir)
}

async fn health() -> &'static str {
    "ok"
}
