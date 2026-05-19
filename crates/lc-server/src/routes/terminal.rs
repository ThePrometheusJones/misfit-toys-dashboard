use axum::extract::{Path, State, WebSocketUpgrade};
use axum::extract::ws::{Message, WebSocket};
use axum::response::IntoResponse;
use futures::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tracing::{info, warn};

use crate::state::AppState;

pub async fn terminal_ws(
    ws: WebSocketUpgrade,
    Path(node_id): Path<String>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    let config = state.config.clone();
    ws.on_upgrade(move |socket| handle_terminal(socket, node_id, config))
}

async fn handle_terminal(
    socket: WebSocket,
    node_id: String,
    config: std::sync::Arc<lc_core::config::LabConfig>,
) {
    let node = match config.nodes.iter().find(|n| n.id == node_id) {
        Some(n) => n.clone(),
        None => {
            warn!("Terminal requested for unknown node: {node_id}");
            return;
        }
    };

    info!("Terminal session opened: {} ({}@{})", node.name, node.user, node.host);

    let mut child = match tokio::process::Command::new("ssh")
        .args([
            "-tt",
            "-o", "ConnectTimeout=5",
            "-o", "StrictHostKeyChecking=accept-new",
            "-p", &node.port.to_string(),
            &format!("{}@{}", node.user, node.host),
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            warn!("Failed to spawn SSH for {}: {e}", node.name);
            return;
        }
    };

    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();

    let (mut ws_tx, mut ws_rx) = socket.split();

    // SSH stdout -> WebSocket
    let stdout_task = tokio::spawn(async move {
        let mut buf = [0u8; 4096];
        loop {
            match stdout.read(&mut buf).await {
                Ok(0) => break,
                Ok(n) => {
                    let text = String::from_utf8_lossy(&buf[..n]).to_string();
                    if ws_tx.send(Message::Text(text.into())).await.is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });

    // WebSocket -> SSH stdin
    let stdin_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = ws_rx.next().await {
            match msg {
                Message::Text(text) => {
                    if stdin.write_all(text.as_bytes()).await.is_err() {
                        break;
                    }
                }
                Message::Binary(data) => {
                    if stdin.write_all(&data).await.is_err() {
                        break;
                    }
                }
                Message::Close(_) => break,
                _ => {}
            }
        }
    });

    tokio::select! {
        _ = stdout_task => {},
        _ = stdin_task => {},
        _ = child.wait() => {},
    }

    info!("Terminal session closed: {}", node.name);
}
