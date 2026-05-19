#!/bin/bash
set -e
cd "$(dirname "$0")/.."
echo "=== Lab Control Dev Mode ==="
echo "Building frontend..."
cd crates/lc-frontend && trunk build && cd ../..
echo "Frontend built."
echo "Starting server on :7800..."
echo "  Open http://localhost:7800"
export RUST_LOG="${RUST_LOG:-lc_server=info,lc_core=info}"
cargo run -p lc-server
