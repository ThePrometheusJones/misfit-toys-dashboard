use leptos::prelude::*;
use leptos_router::hooks::use_navigate;

use crate::components::status_dot::StatusDot;

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct NodeStatusData {
    pub node_id: String,
    pub name: String,
    pub host: String,
    pub role: String,
    pub online: bool,
    pub last_checked: String,
    pub last_seen: Option<String>,
    pub system: Option<SystemInfoData>,
    pub services: Vec<ServiceStatusData>,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct SystemInfoData {
    pub hostname: String,
    pub uptime: String,
    pub uptime_secs: u64,
    pub load_1: f64,
    pub load_5: f64,
    pub load_15: f64,
    pub cpu_cores: u32,
    pub mem_total_mb: u64,
    pub mem_used_mb: u64,
    pub mem_percent: f64,
    #[serde(default)]
    pub mem_available_mb: u64,
    #[serde(default)]
    pub mem_bufcache_mb: u64,
    pub swap_total_mb: u64,
    pub swap_used_mb: u64,
    pub disks: Vec<DiskInfoData>,
    pub kernel: String,
    pub os: String,
    #[serde(default)]
    pub cpu_percent: Option<f64>,
    #[serde(default)]
    pub gpus: Vec<GpuInfoData>,
    #[serde(default)]
    pub battery: Option<BatteryInfoData>,
    #[serde(default)]
    pub network: Option<NetworkInfoData>,
    #[serde(default)]
    pub top_processes: Vec<ProcessInfoData>,
    #[serde(default)]
    pub llms: Vec<LlmInfoData>,
    #[serde(default)]
    pub activity: String,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct DiskInfoData {
    pub mount: String,
    pub filesystem: String,
    pub size_gb: f64,
    pub used_gb: f64,
    pub percent: f64,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct ServiceStatusData {
    pub name: String,
    pub running: bool,
    pub pid: Option<u32>,
    pub memory_mb: Option<u64>,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct GpuInfoData {
    pub name: String,
    pub utilization_percent: f64,
    pub memory_used_mb: u64,
    pub memory_total_mb: u64,
    pub temperature_c: Option<u32>,
    pub engine: String,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct BatteryInfoData {
    pub capacity_percent: u8,
    pub status: String,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct NetworkInfoData {
    pub connections: Vec<NetworkConnectionData>,
    pub interfaces: Vec<NetworkInterfaceData>,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct NetworkConnectionData {
    pub state: String,
    pub local_addr: String,
    pub remote_addr: String,
    pub process: String,
    pub traffic_class: String,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct NetworkInterfaceData {
    pub name: String,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct ProcessInfoData {
    pub pid: u32,
    pub name: String,
    pub cpu_percent: f64,
    pub mem_percent: f64,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct LlmInfoData {
    pub model_name: String,
    pub engine: String,
    pub status: String,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct TsharkCaptureData {
    pub node_id: String,
    pub duration_secs: u32,
    pub summary: String,
    pub captured_at: String,
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1_073_741_824 {
        format!("{:.1} GB", bytes as f64 / 1_073_741_824.0)
    } else if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{} B", bytes)
    }
}

#[component]
pub fn NodeCard(node: NodeStatusData) -> impl IntoView {
    let navigate = use_navigate();
    let node_id = node.node_id.clone();
    let online = node.online;
    let name = node.name.clone();
    let role = node.role.clone();

    // Extract packet ticker lines (3 most recent connections)
    let packet_lines: Vec<(String, String)> = node.system.as_ref()
        .and_then(|s| s.network.as_ref())
        .map(|net| {
            net.connections.iter().rev().take(3).map(|c| {
                let label = format!("{} {}", c.remote_addr, c.process.chars().take(15).collect::<String>());
                (c.traffic_class.clone(), label)
            }).collect()
        })
        .unwrap_or_default();

    let (cpu_pct, mem_percent, load_str, uptime_str, activity, gpu_line, battery_line) =
        if let Some(ref sys) = node.system {
            let cpu = sys.cpu_percent.unwrap_or(0.0);
            let gpu = if !sys.gpus.is_empty() {
                let parts: Vec<String> = sys.gpus.iter().map(|g| {
                    let short_name = if g.name.contains("3090") { "3090Ti" }
                        else if g.name.contains("890") { "890M" }
                        else if g.name.contains("Orin") { "Orin" }
                        else { &g.name };
                    format!("{}:{:.0}%", short_name, g.utilization_percent)
                }).collect();
                Some(parts.join(" | "))
            } else {
                None
            };
            let batt = sys.battery.as_ref().map(|b| {
                format!("{}% {}", b.capacity_percent, b.status)
            });
            (
                cpu,
                sys.mem_percent,
                format!("{:.1} / {:.1} / {:.1}", sys.load_1, sys.load_5, sys.load_15),
                sys.uptime.clone(),
                sys.activity.clone(),
                gpu,
                batt,
            )
        } else {
            (0.0, 0.0, "-- / -- / --".to_string(), "--".to_string(), "offline".to_string(), None, None)
        };

    let card_class = if online { "node-card online" } else { "node-card offline" };

    let activity_class = match activity.as_str() {
        "active" => "activity-badge active",
        "idle" => "activity-badge idle",
        _ => "activity-badge offline",
    };
    let activity_label = activity.to_uppercase();

    let mem_bar_width = format!("{}%", mem_percent.min(100.0));
    let mem_bar_class = if mem_percent > 80.0 { "bar-fill bar-danger" }
        else if mem_percent > 60.0 { "bar-fill bar-warning" }
        else { "bar-fill bar-ok" };

    let cpu_bar_width = format!("{}%", cpu_pct.min(100.0));
    let cpu_bar_class = if cpu_pct > 80.0 { "bar-fill bar-danger" }
        else if cpu_pct > 60.0 { "bar-fill bar-warning" }
        else { "bar-fill bar-ok" };

    view! {
        <div class=card_class on:click=move |_| {
            let navigate = navigate.clone();
            navigate(&format!("/node/{}", node_id), Default::default());
        }>
            <div class="card-header">
                <StatusDot online=online />
                <span class="node-name">{name}</span>
                <span class=activity_class>{activity_label}</span>
            </div>
            <div class="card-role">{role}</div>
            <div class="card-stats">
                <div class="stat-row">
                    <span class="stat-label">"CPU"</span>
                    <div class="bar-container">
                        <div class=cpu_bar_class style=format!("width: {cpu_bar_width}")></div>
                    </div>
                    <span class="stat-value">{format!("{:.0}%", cpu_pct)}</span>
                </div>
                <div class="stat-row">
                    <span class="stat-label">"Memory"</span>
                    <div class="bar-container">
                        <div class=mem_bar_class style=format!("width: {mem_bar_width}")></div>
                    </div>
                    <span class="stat-value">{format!("{:.0}%", mem_percent)}</span>
                </div>
                <div class="stat-row">
                    <span class="stat-label">"Load"</span>
                    <span class="stat-value mono">{load_str}</span>
                </div>
                <div class="stat-row">
                    <span class="stat-label">"Uptime"</span>
                    <span class="stat-value">{uptime_str}</span>
                </div>
                {gpu_line.map(|g| view! {
                    <div class="stat-row">
                        <span class="stat-label">"GPU"</span>
                        <span class="stat-value mono">{g}</span>
                    </div>
                })}
                {battery_line.map(|b| view! {
                    <div class="stat-row">
                        <span class="stat-label">"Power"</span>
                        <span class="stat-value">{b}</span>
                    </div>
                })}
            </div>
            {(!packet_lines.is_empty()).then(|| {
                let lines = packet_lines.into_iter().map(|(class, label)| {
                    let css = format!("packet-line {class}");
                    view! { <div class=css>{format!("\u{2192} {label}")}</div> }
                }).collect::<Vec<_>>();
                view! { <div class="packet-ticker">{lines}</div> }
            })}
        </div>
    }
}
