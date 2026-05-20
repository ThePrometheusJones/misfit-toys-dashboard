use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use tracing::{info, warn};

use lc_core::models::TsharkCapture;

use crate::state::AppState;

#[derive(Deserialize)]
pub struct CaptureParams {
    #[serde(default = "default_duration")]
    pub duration: u32,
}

fn default_duration() -> u32 {
    10
}

pub async fn capture_traffic(
    State(state): State<AppState>,
    Path(node_id): Path<String>,
    Query(params): Query<CaptureParams>,
) -> Result<Json<TsharkCapture>, StatusCode> {
    let node = state
        .config
        .nodes
        .iter()
        .find(|n| n.id == node_id)
        .ok_or(StatusCode::NOT_FOUND)?;

    let duration = params.duration.min(30);
    info!("Capture requested for {} ({}s)", node.name, duration);

    let result = tokio::time::timeout(
        std::time::Duration::from_secs((duration + 10) as u64),
        tokio::process::Command::new("ssh")
            .args([
                "-o", "ConnectTimeout=5",
                "-o", "BatchMode=yes",
                "-p", &node.port.to_string(),
                &format!("{}@{}", node.user, node.host),
                &format!(
                    "sudo tshark -i any -a duration:{} -q -z conv,ip 2>/dev/null || echo 'tshark not available'",
                    duration
                ),
            ])
            .output(),
    )
    .await;

    match result {
        Ok(Ok(output)) => {
            let summary = String::from_utf8_lossy(&output.stdout).to_string();
            let now = chrono::Utc::now().to_rfc3339();
            info!("Capture complete for {} ({} bytes)", node.name, summary.len());
            Ok(Json(TsharkCapture {
                node_id,
                duration_secs: duration,
                summary,
                captured_at: now,
            }))
        }
        _ => {
            warn!("Capture failed for {}", node.name);
            Err(StatusCode::GATEWAY_TIMEOUT)
        }
    }
}
