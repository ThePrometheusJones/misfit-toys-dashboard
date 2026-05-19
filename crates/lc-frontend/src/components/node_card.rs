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
    pub swap_total_mb: u64,
    pub swap_used_mb: u64,
    pub disks: Vec<DiskInfoData>,
    pub kernel: String,
    pub os: String,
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

#[component]
pub fn NodeCard(node: NodeStatusData) -> impl IntoView {
    let navigate = use_navigate();
    let node_id = node.node_id.clone();
    let online = node.online;
    let name = node.name.clone();
    let role = node.role.clone();

    let (mem_percent, load_str, uptime_str) = if let Some(ref sys) = node.system {
        (
            sys.mem_percent,
            format!("{:.1} / {:.1} / {:.1}", sys.load_1, sys.load_5, sys.load_15),
            sys.uptime.clone(),
        )
    } else {
        (0.0, "-- / -- / --".to_string(), "--".to_string())
    };

    let card_class = if online {
        "node-card online"
    } else {
        "node-card offline"
    };

    let mem_bar_width = format!("{}%", mem_percent.min(100.0));
    let mem_bar_class = if mem_percent > 80.0 {
        "bar-fill bar-danger"
    } else if mem_percent > 60.0 {
        "bar-fill bar-warning"
    } else {
        "bar-fill bar-ok"
    };

    view! {
        <div class=card_class on:click=move |_| {
            let navigate = navigate.clone();
            navigate(&format!("/node/{}", node_id), Default::default());
        }>
            <div class="card-header">
                <StatusDot online=online />
                <span class="node-name">{name}</span>
            </div>
            <div class="card-role">{role}</div>
            <div class="card-stats">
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
            </div>
        </div>
    }
}
