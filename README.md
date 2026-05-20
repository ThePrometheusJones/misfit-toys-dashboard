# Lab Control

A real-time home lab dashboard built with Tauri 2, Leptos, and Axum. Monitor every node in your lab from one screen — CPU, GPU, memory, disk, network connections, battery, running processes, LLM models, and SSH terminal access.

![Rust](https://img.shields.io/badge/Rust-2024-orange) ![Tauri](https://img.shields.io/badge/Tauri-2-blue) ![License](https://img.shields.io/badge/License-MIT-green)

## Features

- **Dashboard** — Grid of node cards with live status, CPU/memory bars, activity badges (Active/Idle/Offline)
- **Dual GPU monitoring** — AMD (rocm-smi) and NVIDIA (nvidia-smi) detected automatically, shown side by side
- **Packet ticker** — 3-line scrolling network feed on each card, color-coded: green (internal), blue (external), red (unknown). Expands to 15 lines on the detail page
- **LLM detection** — Finds running llama-server models and queries Ollama API for loaded models
- **Battery status** — For laptops, shows capacity and charging state
- **Top processes** — Top 10 by CPU usage per node
- **SSH terminal** — Click into any node for a full terminal session (amber on dark, xterm.js)
- **On-demand packet capture** — tshark integration for deep network analysis
- **Themes** — Electron blue (default) + e-ink mode for e-readers (Boox Palma, Kindle Scribe)
- **Cross-platform** — Desktop (Tauri), phone/tablet (web via Tailscale), e-ink (web + e-ink theme)

## Architecture

```
lab-control/
├── crates/
│   ├── lc-core/        # Config, data models, SSH polling, script generation
│   ├── lc-server/      # Axum web server on :7800, REST API, WebSocket terminal
│   └── lc-frontend/    # Leptos WASM SPA, xterm.js terminal
├── tauri/              # Desktop app shell
├── nodes.toml.example  # Node configuration template
└── scripts/            # Dev scripts
```

**How polling works**: On startup, the server generates a poll script (`lc-poll.sh`) tailored to each node's capabilities (GPU, battery, macOS) and deploys it via SCP. The poller then runs `ssh node ~/.local/bin/lc-poll.sh` every 30 seconds — clean, debuggable, zero quoting issues.

## Quick Start

### Prerequisites

- Rust 1.75+ with `wasm32-unknown-unknown` target
- [Trunk](https://trunkrs.dev/) (`cargo install trunk`)
- SSH key auth to your lab nodes

### Setup

```bash
git clone https://github.com/ThePrometheusJones/misfit-toys-dashboard.git
cd misfit-toys-dashboard

# Configure your nodes
cp nodes.toml.example nodes.toml
# Edit nodes.toml with your lab's IPs, users, and capabilities

# Build and run (web mode)
./scripts/dev.sh
# Open http://localhost:7800
```

### Desktop App (Tauri)

```bash
cd misfit-toys-dashboard
cargo install tauri-cli
./scripts/tauri-dev.sh
```

### Access from Phone

Connect via Tailscale and open `http://<your-server-tailscale-ip>:7800`

### E-ink Mode

Append `?theme=eink` to the URL, or click the theme toggle in the sidebar.

## Node Configuration

See `nodes.toml.example` for all options. Key fields:

| Field | Description |
|-------|-------------|
| `host` | IP or hostname (must be SSH-reachable) |
| `user` | SSH username |
| `services` | List of services to monitor via pgrep |
| `has_gpu` | Enable GPU monitoring (rocm-smi / nvidia-smi) |
| `has_battery` | Enable battery monitoring |
| `is_macos` | Use macOS commands |
| `ollama_port` | Query Ollama API for loaded models |

## API

| Endpoint | Description |
|----------|-------------|
| `GET /api/nodes` | All nodes with latest status |
| `GET /api/nodes/{id}` | Single node detail |
| `GET /api/config` | Current lab configuration |
| `WS /api/terminal/{id}` | SSH terminal WebSocket |
| `POST /api/capture/{id}?duration=10` | On-demand tshark capture |

## Stack

- **Backend**: Rust, Axum 0.8, Tokio
- **Frontend**: Leptos 0.7 (WASM CSR), xterm.js
- **Desktop**: Tauri 2
- **Monitoring**: SSH + deployed shell scripts (no agents to install)
- **Network**: Color-coded connection tracking via `ss`/`netstat`
- **GPU**: rocm-smi (AMD) + nvidia-smi (NVIDIA) + tegrastats (Jetson)

## License

MIT
