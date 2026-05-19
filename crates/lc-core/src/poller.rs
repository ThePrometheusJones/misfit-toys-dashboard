use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::RwLock;
use tracing::{info, warn};

use crate::config::{LabConfig, NodeConfig};
use crate::models::{DiskInfo, NodeStatus, ServiceStatus, SystemInfo};

pub type NodeMap = Arc<RwLock<HashMap<String, NodeStatus>>>;

pub fn build_poll_script(services: &[String]) -> String {
    let mut script = String::from(
        r#"echo "===HOSTNAME==="; hostname;
echo "===UPTIME==="; cat /proc/uptime 2>/dev/null || sysctl -n kern.boottime 2>/dev/null || echo "unknown";
echo "===LOAD==="; cat /proc/loadavg 2>/dev/null || sysctl -n vm.loadavg 2>/dev/null || echo "0 0 0";
echo "===NPROC==="; nproc 2>/dev/null || sysctl -n hw.ncpu 2>/dev/null || echo "1";
echo "===MEM==="; free -m 2>/dev/null || echo "nomem";
echo "===DISK==="; df -BG --output=target,fstype,size,used,pcent 2>/dev/null || df -g 2>/dev/null || echo "nodisk";
echo "===KERNEL==="; uname -r;
echo "===OS==="; . /etc/os-release 2>/dev/null && echo "$PRETTY_NAME" || sw_vers -productName 2>/dev/null && sw_vers -productVersion 2>/dev/null || echo "Unknown";"#,
    );

    for svc in services {
        let check = match svc.as_str() {
            "guinevere" => "pgrep -f llama-server",
            "ollama" => "pgrep -f ollama",
            "fish-speech" => "pgrep -f fish_speech",
            "postgresql" => "pgrep -f postgres",
            "zfs" => "pgrep -f zfs",
            "mathis-watchdog" => "pgrep -f mathis",
            _ => "false",
        };
        script.push_str(&format!(
            "\necho \"===SVC:{svc}===\"; {check} >/dev/null 2>&1 && echo \"RUNNING\" || echo \"STOPPED\";"
        ));
    }

    script
}

pub async fn poll_node(config: &NodeConfig, timeout_secs: u64) -> NodeStatus {
    let now = chrono::Utc::now().to_rfc3339();
    let script = build_poll_script(&config.services);

    let result = tokio::time::timeout(
        Duration::from_secs(timeout_secs + 2),
        tokio::process::Command::new("ssh")
            .args([
                "-o", "ConnectTimeout=5",
                "-o", "StrictHostKeyChecking=accept-new",
                "-o", "BatchMode=yes",
                "-p", &config.port.to_string(),
                &format!("{}@{}", config.user, config.host),
                &script,
            ])
            .output(),
    )
    .await;

    match result {
        Ok(Ok(output)) if output.status.success() => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let (system, services) = parse_poll_output(&stdout, &config.services);
            NodeStatus {
                node_id: config.id.clone(),
                name: config.name.clone(),
                host: config.host.clone(),
                role: config.role.clone(),
                online: true,
                last_checked: now.clone(),
                last_seen: Some(now),
                system: Some(system),
                services,
            }
        }
        _ => NodeStatus {
            node_id: config.id.clone(),
            name: config.name.clone(),
            host: config.host.clone(),
            role: config.role.clone(),
            online: false,
            last_checked: now,
            last_seen: None,
            system: None,
            services: config
                .services
                .iter()
                .map(|s| ServiceStatus {
                    name: s.clone(),
                    running: false,
                    pid: None,
                    memory_mb: None,
                })
                .collect(),
        },
    }
}

fn extract_section<'a>(output: &'a str, name: &str) -> &'a str {
    let marker = format!("==={}===", name);
    let next_marker = "===";
    if let Some(start) = output.find(&marker) {
        let content_start = start + marker.len();
        let rest = &output[content_start..];
        let end = rest[1..].find(next_marker).map(|i| i + 1).unwrap_or(rest.len());
        rest[..end].trim()
    } else {
        ""
    }
}

fn parse_poll_output(output: &str, service_names: &[String]) -> (SystemInfo, Vec<ServiceStatus>) {
    let hostname = extract_section(output, "HOSTNAME").to_string();
    let kernel = extract_section(output, "KERNEL").to_string();
    let os_str = extract_section(output, "OS").to_string();

    // Parse uptime
    let uptime_raw = extract_section(output, "UPTIME");
    let (uptime_secs, uptime) = parse_uptime(uptime_raw);

    // Parse load
    let load_raw = extract_section(output, "LOAD");
    let (load_1, load_5, load_15) = parse_load(load_raw);

    // Parse nproc
    let nproc_raw = extract_section(output, "NPROC");
    let cpu_cores = nproc_raw.trim().parse::<u32>().unwrap_or(1);

    // Parse memory
    let mem_raw = extract_section(output, "MEM");
    let (mem_total_mb, mem_used_mb, swap_total_mb, swap_used_mb) = parse_memory(mem_raw);
    let mem_percent = if mem_total_mb > 0 {
        (mem_used_mb as f64 / mem_total_mb as f64) * 100.0
    } else {
        0.0
    };

    // Parse disks
    let disk_raw = extract_section(output, "DISK");
    let disks = parse_disks(disk_raw);

    // Parse services
    let services = service_names
        .iter()
        .map(|name| {
            let svc_output = extract_section(output, &format!("SVC:{name}"));
            ServiceStatus {
                name: name.clone(),
                running: svc_output.contains("RUNNING"),
                pid: None,
                memory_mb: None,
            }
        })
        .collect();

    let system = SystemInfo {
        hostname,
        uptime,
        uptime_secs,
        load_1,
        load_5,
        load_15,
        cpu_cores,
        mem_total_mb,
        mem_used_mb,
        mem_percent,
        swap_total_mb,
        swap_used_mb,
        disks,
        kernel,
        os: os_str,
    };

    (system, services)
}

fn parse_uptime(raw: &str) -> (u64, String) {
    // Linux /proc/uptime: "12345.67 98765.43"
    if let Some(secs_str) = raw.split_whitespace().next() {
        if let Ok(secs_f) = secs_str.parse::<f64>() {
            let secs = secs_f as u64;
            let days = secs / 86400;
            let hours = (secs % 86400) / 3600;
            let mins = (secs % 3600) / 60;
            let display = if days > 0 {
                format!("{days}d {hours}h {mins}m")
            } else if hours > 0 {
                format!("{hours}h {mins}m")
            } else {
                format!("{mins}m")
            };
            return (secs, display);
        }
    }
    (0, "unknown".to_string())
}

fn parse_load(raw: &str) -> (f64, f64, f64) {
    // Linux /proc/loadavg: "0.52 0.58 0.59 1/234 5678"
    // macOS vm.loadavg: "{ 0.52 0.58 0.59 }"
    let cleaned = raw.replace(['{', '}'], "");
    let parts: Vec<&str> = cleaned.split_whitespace().collect();
    let l1 = parts.first().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let l5 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let l15 = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(0.0);
    (l1, l5, l15)
}

fn parse_memory(raw: &str) -> (u64, u64, u64, u64) {
    // free -m output:
    //               total        used        free      shared  buff/cache   available
    // Mem:          32000       12000        5000        1000       15000       18000
    // Swap:          8000        1000        7000
    let mut mem_total = 0u64;
    let mut mem_used = 0u64;
    let mut swap_total = 0u64;
    let mut swap_used = 0u64;

    for line in raw.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if line.starts_with("Mem:") && parts.len() >= 3 {
            mem_total = parts[1].parse().unwrap_or(0);
            mem_used = parts[2].parse().unwrap_or(0);
        } else if line.starts_with("Swap:") && parts.len() >= 3 {
            swap_total = parts[1].parse().unwrap_or(0);
            swap_used = parts[2].parse().unwrap_or(0);
        }
    }

    (mem_total, mem_used, swap_total, swap_used)
}

fn parse_disks(raw: &str) -> Vec<DiskInfo> {
    // df -BG --output=target,fstype,size,used,pcent
    // Mounted on     Type      Size  Used Use%
    // /              ext4      937G  241G  28%
    let mut disks = Vec::new();

    for line in raw.lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 5 {
            let mount = parts[0].to_string();
            // Skip pseudo-filesystems
            if mount.starts_with("/dev")
                || mount == "/"
                || mount.starts_with("/home")
                || mount.starts_with("/tank")
                || mount.starts_with("/mnt")
                || mount.starts_with("/Volumes")
            {
                let filesystem = parts[1].to_string();
                let size_gb = parts[2]
                    .trim_end_matches('G')
                    .parse::<f64>()
                    .unwrap_or(0.0);
                let used_gb = parts[3]
                    .trim_end_matches('G')
                    .parse::<f64>()
                    .unwrap_or(0.0);
                let percent = parts[4]
                    .trim_end_matches('%')
                    .parse::<f64>()
                    .unwrap_or(0.0);

                disks.push(DiskInfo {
                    mount,
                    filesystem,
                    size_gb,
                    used_gb,
                    percent,
                });
            }
        }
    }

    disks
}

pub async fn start_polling(config: Arc<LabConfig>, nodes: NodeMap) {
    let interval = Duration::from_secs(config.poll_interval_secs);
    let timeout = config.ssh_timeout_secs;

    info!(
        "Poller started: {} nodes, {}s interval",
        config.nodes.len(),
        config.poll_interval_secs
    );

    loop {
        let futures: Vec<_> = config
            .nodes
            .iter()
            .map(|node| poll_node(node, timeout))
            .collect();

        let results = futures::future::join_all(futures).await;

        {
            let mut map = nodes.write().await;
            for status in results {
                let was_online = map.get(&status.node_id).map(|s| s.online);
                let is_online = status.online;

                // Preserve last_seen from previous poll if node went offline
                let last_seen = if is_online {
                    status.last_seen.clone()
                } else {
                    map.get(&status.node_id)
                        .and_then(|s| s.last_seen.clone())
                };

                match (was_online, is_online) {
                    (Some(true), false) => warn!("{} went OFFLINE", status.name),
                    (Some(false), true) => info!("{} came ONLINE", status.name),
                    (None, true) => info!("{} is ONLINE", status.name),
                    (None, false) => warn!("{} is OFFLINE", status.name),
                    _ => {}
                }

                let mut updated = status;
                updated.last_seen = last_seen;
                map.insert(updated.node_id.clone(), updated);
            }
        }

        tokio::time::sleep(interval).await;
    }
}
