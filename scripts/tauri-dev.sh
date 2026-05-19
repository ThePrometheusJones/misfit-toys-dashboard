#!/bin/bash
set -e
cd "$(dirname "$0")/.."
echo "=== Lab Control (Tauri Desktop) ==="
echo "Building frontend..."
cd crates/lc-frontend && trunk build && cd ../..
echo "Starting server..."
cargo run -p lc-server &
SERVER_PID=$!
sleep 2
trap "echo 'Stopping server...'; kill $SERVER_PID 2>/dev/null" EXIT
echo "Launching Tauri window..."
cargo run -p lab-control
echo "Tauri window closed."
