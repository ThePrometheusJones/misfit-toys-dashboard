use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;

use lc_core::config::LabConfig;
use lc_core::models::NodeStatus;

use crate::state::AppState;

pub async fn list_nodes(State(state): State<AppState>) -> Json<Vec<NodeStatus>> {
    let map = state.nodes.read().await;
    let mut nodes: Vec<NodeStatus> = map.values().cloned().collect();
    nodes.sort_by(|a, b| a.node_id.cmp(&b.node_id));
    Json(nodes)
}

pub async fn get_node(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<NodeStatus>, StatusCode> {
    let map = state.nodes.read().await;
    map.get(&id)
        .cloned()
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

pub async fn get_config(State(state): State<AppState>) -> Json<LabConfig> {
    Json((*state.config).clone())
}
