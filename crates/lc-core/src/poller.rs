use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::RwLock;
use tracing::{info, warn};

use crate::config::{LabConfig, NodeConfig};
use crate::models::*;

pub type NodeMap = Arc<RwLock<HashMap<String, NodeStatus>>>;

pub fn build_poll_script(config: &NodeConfig) -> String {
    let mut script = String::new();

    if config.is_macos {
        script.push_str(
            r#"echo "===HOSTNAME==="; hostname;
echo "===UPTIME==="; sysctl -n kern.boottime 2>/dev/null || echo "unknown";
echo "===LOAD==="; sysctl -n vm.loadavg 2>/dev/null || echo "0 0 0";
echo "===NPROC==="; sysctl -n hw.ncpu 2>/dev/null || echo "1";
echo "===MEM==="; vm_stat 2>/dev/null || echo "nomem";
echo "===DISK==="; df -g 2>/dev/null || echo "nodisk";
echo "===KERNEL==="; uname -r;
echo "===OS==="; sw_vers -productName 2>/dev/null; echo " "; sw_vers -productVersion 2>/dev/null || echo "macOS";
echo "===CPU==="; top -l 1 -n 0 2>/dev/null | grep 'CPU usage' | awk '{print $3}' | tr -d '%' || echo "0";
echo "===NETCONN==="; netstat -anp tcp 2>/dev/null | grep -E 'ESTABLISHED|LISTEN' || echo "";
echo "===NETSTATS==="; netstat -ib 2>/dev/null || echo "";
echo "===PROCS==="; ps aux -r 2>/dev/null | head -11 || echo "";"#,
        );
        if config.has_battery {
            script.push_str(
                "\necho '===BATTERY==='; pmset -g batt 2>/dev/null || echo nobatt;",
            );
        }
    } else {
        script.push_str(
            r#"echo "===HOSTNAME==="; hostname;
echo "===UPTIME==="; cat /proc/uptime 2>/dev/null || echo "unknown";
echo "===LOAD==="; cat /proc/loadavg 2>/dev/null || echo "0 0 0";
echo "===NPROC==="; nproc 2>/dev/null || echo "1";
echo "===MEM==="; free -m 2>/dev/null || echo "nomem";
echo "===DISK==="; df -BG --output=target,fstype,size,used,pcent 2>/dev/null || echo "nodisk";
echo "===KERNEL==="; uname -r;
echo "===OS==="; . /etc/os-release 2>/dev/null && echo "$PRETTY_NAME" || echo "Linux";
echo "===CPU==="; top -bn1 2>/dev/null | grep '%Cpu' | head -1 | awk '{print $2}' || echo "0";
echo "===NETCONN==="; ss -tnp 2>/dev/null | tail -n +2 || echo "";
echo "===NETSTATS==="; cat /proc/net/dev 2>/dev/null || echo "";
echo "===PROCS==="; ps aux --sort=-%cpu 2>/dev/null | head -11 || echo "";"#,
        );
        if config.has_battery {
            script.push_str(
                r#"
echo '===BATTERY==='; echo 'capacity:'; cat /sys/class/power_supply/BAT*/capacity 2>/dev/null || echo '0'; echo 'status:'; cat /sys/class/power_supply/BAT*/status 2>/dev/null || echo 'Unknown';"#,
            );
        }
        if config.has_gpu {
            script.push_str(
                // GPU section uses raw string to avoid quote escaping issues
                r#"
echo '===GPU==='; if [ -x /opt/rocm/bin/rocm-smi ]; then _gu=$(/opt/rocm/bin/rocm-smi --showuse 2>/dev/null | grep 'GPU use (%)' | head -1 | rev | cut -d' ' -f1 | rev); _gm=$(/opt/rocm/bin/rocm-smi --showmemuse 2>/dev/null | grep 'VRAM' | head -1 | rev | cut -d' ' -f1 | rev); _gt=$(/opt/rocm/bin/rocm-smi --showtemp 2>/dev/null | grep 'edge' | head -1 | rev | cut -d' ' -f1 | rev); echo "ROCM:util=${_gu:-0},vram=${_gm:-0},temp=${_gt:-0}"; elif command -v nvidia-smi >/dev/null 2>&1; then nvidia-smi --query-gpu=name,utilization.gpu,memory.used,memory.total,temperature.gpu --format=csv,noheader,nounits 2>/dev/null || echo nogpu; else echo nogpu; fi;"#,
            );
        }
    }

    // Services (same for all platforms)
    for svc in &config.services {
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
            "\necho '===SVC:{svc}==='; {check} >/dev/null 2>&1 && echo RUNNING || echo STOPPED;"
        ));
    }

    // LLM detection
    script.push_str(
        "\necho '===LLM==='; pgrep -a llama-server 2>/dev/null | head -3 || true;",
    );
    if let Some(port) = config.ollama_port {
        script.push_str(&format!(
            " curl -s --max-time 2 http://localhost:{port}/api/tags 2>/dev/null || true;"
        ));
    }

    script
}

pub async fn poll_node(config: &NodeConfig, timeout_secs: u64) -> NodeStatus {
    let now = chrono::Utc::now().to_rfc3339();
    let script = build_poll_script(config);

    let result = tokio::time::timeout(
        Duration::from_secs(timeout_secs + 15),
        tokio::process::Command::new("ssh")
            .args([
                "-o", "ConnectTimeout=5",
                "-o", "StrictHostKeyChecking=accept-new",
                "-o", "BatchMode=yes",
                "-T",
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
            if config.id == "camelot" {
                let _ = std::fs::write("/tmp/lc-camelot-raw.txt", stdout.as_ref());
            }
            let (system, services) = parse_poll_output(&stdout, config);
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
    if let Some(start) = output.find(&marker) {
        let content_start = start + marker.len();
        let rest = &output[content_start..];
        // Find the next section marker: ===WORD=== pattern (uppercase letters, colons, digits)
        // Skip decorative === lines from tools like rocm-smi
        let mut end = rest.len();
        let bytes = rest.as_bytes();
        let mut i = 1;
        while i < rest.len().saturating_sub(5) {
            if bytes[i] == b'=' && bytes[i + 1] == b'=' && bytes[i + 2] == b'=' {
                // Check if this looks like a section marker: ===WORD===
                let after = &rest[i + 3..];
                if let Some(close) = after.find("===") {
                    let tag = &after[..close];
                    // Section markers are short uppercase words (possibly with colon like SVC:name)
                    if !tag.is_empty()
                        && tag.len() < 30
                        && tag.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == ':' || c == '-' || c == '_')
                    {
                        end = i;
                        break;
                    }
                }
            }
            i += 1;
        }
        rest[..end].trim()
    } else {
        ""
    }
}

fn parse_poll_output(output: &str, config: &NodeConfig) -> (SystemInfo, Vec<ServiceStatus>) {
    let hostname = extract_section(output, "HOSTNAME").to_string();
    let kernel = extract_section(output, "KERNEL").to_string();
    let os_str = extract_section(output, "OS").to_string();

    let uptime_raw = extract_section(output, "UPTIME");
    let (uptime_secs, uptime) = parse_uptime(uptime_raw);

    let load_raw = extract_section(output, "LOAD");
    let (load_1, load_5, load_15) = parse_load(load_raw);

    let nproc_raw = extract_section(output, "NPROC");
    let cpu_cores = nproc_raw.trim().parse::<u32>().unwrap_or(1);

    let mem_raw = extract_section(output, "MEM");
    let (mem_total_mb, mem_used_mb, mem_available_mb, mem_bufcache_mb, swap_total_mb, swap_used_mb) =
        parse_memory(mem_raw);
    let mem_percent = if mem_total_mb > 0 {
        (mem_used_mb as f64 / mem_total_mb as f64) * 100.0
    } else {
        0.0
    };

    let disk_raw = extract_section(output, "DISK");
    let disks = parse_disks(disk_raw);

    let cpu_raw = extract_section(output, "CPU");
    let cpu_percent = cpu_raw.trim().parse::<f64>().ok();

    let gpu_raw = extract_section(output, "GPU");
    let gpus = if config.has_gpu && !gpu_raw.is_empty() && gpu_raw != "nogpu" {
        parse_gpu(gpu_raw)
    } else {
        vec![]
    };

    let battery = if config.has_battery {
        let batt_raw = extract_section(output, "BATTERY");
        if config.is_macos {
            parse_battery_macos(batt_raw)
        } else {
            parse_battery_linux(batt_raw)
        }
    } else {
        None
    };

    let netconn_raw = extract_section(output, "NETCONN");
    let netstats_raw = extract_section(output, "NETSTATS");
    let network = Some(NetworkInfo {
        connections: parse_network_connections(netconn_raw),
        interfaces: parse_network_interfaces(netstats_raw),
    });

    let procs_raw = extract_section(output, "PROCS");
    let top_processes = parse_processes(procs_raw);

    let llm_raw = extract_section(output, "LLM");
    let llms = parse_llms(llm_raw);

    // Services
    let services = config
        .services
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

    // Compute activity status
    let activity = compute_activity(cpu_percent, &gpus, load_1);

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
        mem_available_mb,
        mem_bufcache_mb,
        swap_total_mb,
        swap_used_mb,
        disks,
        kernel,
        os: os_str,
        cpu_percent,
        gpus,
        battery,
        network,
        top_processes,
        llms,
        activity,
    };

    (system, services)
}

fn compute_activity(cpu_percent: Option<f64>, gpus: &[GpuInfo], load_1: f64) -> String {
    let cpu_busy = cpu_percent.unwrap_or(0.0) > 30.0;
    let gpu_busy = gpus.iter().any(|g| g.utilization_percent > 10.0);
    let load_busy = load_1 > 1.0;

    if cpu_busy || gpu_busy || load_busy {
        "active".to_string()
    } else {
        "idle".to_string()
    }
}

fn parse_uptime(raw: &str) -> (u64, String) {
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
    let cleaned = raw.replace(['{', '}'], "");
    let parts: Vec<&str> = cleaned.split_whitespace().collect();
    let l1 = parts.first().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let l5 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let l15 = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(0.0);
    (l1, l5, l15)
}

fn parse_memory(raw: &str) -> (u64, u64, u64, u64, u64, u64) {
    // free -m output:
    //               total        used        free      shared  buff/cache   available
    // Mem:          32000       12000        5000        1000       15000       18000
    // Swap:          8000        1000        7000
    let mut mem_total = 0u64;
    let mut mem_used = 0u64;
    let mut mem_available = 0u64;
    let mut mem_bufcache = 0u64;
    let mut swap_total = 0u64;
    let mut swap_used = 0u64;

    for line in raw.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if line.starts_with("Mem:") && parts.len() >= 6 {
            mem_total = parts[1].parse().unwrap_or(0);
            mem_used = parts[2].parse().unwrap_or(0);
            mem_bufcache = parts.get(5).and_then(|s| s.parse().ok()).unwrap_or(0);
            mem_available = parts.get(6).and_then(|s| s.parse().ok()).unwrap_or(0);
        } else if line.starts_with("Swap:") && parts.len() >= 3 {
            swap_total = parts[1].parse().unwrap_or(0);
            swap_used = parts[2].parse().unwrap_or(0);
        }
    }

    (mem_total, mem_used, mem_available, mem_bufcache, swap_total, swap_used)
}

fn parse_disks(raw: &str) -> Vec<DiskInfo> {
    let mut disks = Vec::new();
    for line in raw.lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 5 {
            let mount = parts[0].to_string();
            if mount == "/"
                || mount.starts_with("/home")
                || mount.starts_with("/tank")
                || mount.starts_with("/mnt")
                || mount.starts_with("/Volumes")
                || mount.starts_with("/dev")
            {
                let filesystem = parts[1].to_string();
                let size_gb = parts[2].trim_end_matches('G').parse::<f64>().unwrap_or(0.0);
                let used_gb = parts[3].trim_end_matches('G').parse::<f64>().unwrap_or(0.0);
                let percent = parts[4].trim_end_matches('%').parse::<f64>().unwrap_or(0.0);
                disks.push(DiskInfo { mount, filesystem, size_gb, used_gb, percent });
            }
        }
    }
    disks
}

fn parse_gpu(raw: &str) -> Vec<GpuInfo> {
    let mut gpus = Vec::new();

    // ROCM simplified format: "ROCM:util=3,vram=45,temp=44"
    if raw.contains("ROCM:") {
        for line in raw.lines() {
            if let Some(data) = line.strip_prefix("ROCM:") {
                let mut util = 0.0f64;
                let mut vram = 0u64;
                let mut temp = None;
                for pair in data.split(',') {
                    if let Some((k, v)) = pair.split_once('=') {
                        match k {
                            "util" => util = v.parse().unwrap_or(0.0),
                            "vram" => vram = v.parse().unwrap_or(0),
                            "temp" => temp = v.parse().ok(),
                            _ => {}
                        }
                    }
                }
                gpus.push(GpuInfo {
                    name: "AMD GPU".to_string(),
                    utilization_percent: util,
                    memory_used_mb: vram,
                    memory_total_mb: 100, // percentage-based for VRAM%
                    temperature_c: temp,
                    engine: "amd".to_string(),
                });
            }
        }
    }
    // nvidia-smi CSV format: "name, util%, mem_used, mem_total, temp"
    else {
        for line in raw.lines() {
            let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
            if parts.len() >= 5 {
                gpus.push(GpuInfo {
                    name: parts[0].to_string(),
                    utilization_percent: parts[1].parse().unwrap_or(0.0),
                    memory_used_mb: parts[2].parse().unwrap_or(0),
                    memory_total_mb: parts[3].parse().unwrap_or(0),
                    temperature_c: parts[4].parse().ok(),
                    engine: "nvidia".to_string(),
                });
            }
        }
    }

    gpus
}

fn parse_battery_linux(raw: &str) -> Option<BatteryInfo> {
    // Format: "capacity:\n97\nstatus:\nFull"
    let mut capacity = 0u8;
    let mut status = String::from("Unknown");
    let mut in_capacity = false;
    let mut in_status = false;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed == "capacity:" {
            in_capacity = true;
            in_status = false;
        } else if trimmed == "status:" {
            in_status = true;
            in_capacity = false;
        } else if in_capacity {
            capacity = trimmed.parse().unwrap_or(0);
            in_capacity = false;
        } else if in_status {
            status = trimmed.to_string();
            in_status = false;
        }
    }

    if capacity > 0 || status != "Unknown" {
        Some(BatteryInfo { capacity_percent: capacity, status })
    } else {
        None
    }
}

fn parse_battery_macos(raw: &str) -> Option<BatteryInfo> {
    // Format: "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=...)  95%; discharging; 4:30 remaining"
    for line in raw.lines() {
        if line.contains("InternalBattery") || line.contains('%') {
            let pct = line
                .split_whitespace()
                .find(|s| s.ends_with("%;") || s.ends_with('%'))
                .and_then(|s| s.trim_end_matches("%;").trim_end_matches('%').parse().ok())
                .unwrap_or(0u8);

            let status = if line.contains("charging") && !line.contains("discharging") {
                "Charging"
            } else if line.contains("discharging") {
                "Discharging"
            } else if line.contains("charged") {
                "Full"
            } else {
                "Unknown"
            };

            if pct > 0 {
                return Some(BatteryInfo {
                    capacity_percent: pct,
                    status: status.to_string(),
                });
            }
        }
    }
    None
}

fn classify_traffic(remote_addr: &str) -> &'static str {
    let ip_part = remote_addr.split(':').next().unwrap_or("");
    if ip_part.starts_with("192.168.0.") || ip_part.starts_with("100.") || ip_part == "127.0.0.1" {
        "internal"
    } else if ip_part.is_empty() || ip_part == "*" || ip_part == "0.0.0.0" {
        "internal"
    } else {
        // Any established external connection is "known", truly unknown would be flagged by Mathis
        "known"
    }
}

fn parse_network_connections(raw: &str) -> Vec<NetworkConnection> {
    let mut conns = Vec::new();
    for line in raw.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 4 {
            // ss format: STATE  RECV-Q SEND-Q  LOCAL   REMOTE   PROCESS
            // or netstat: tcp  0  0  local  remote  ESTABLISHED
            let (state, local, remote, process) = if parts[0] == "tcp" || parts[0] == "tcp4" || parts[0] == "tcp6" {
                // netstat format
                let state = parts.last().unwrap_or(&"").to_string();
                let local = parts.get(3).unwrap_or(&"").to_string();
                let remote = parts.get(4).unwrap_or(&"").to_string();
                (state, local, remote, String::new())
            } else {
                // ss format: state recv-q send-q local remote [process]
                let state = parts[0].to_string();
                let local = parts.get(3).unwrap_or(&"").to_string();
                let remote = parts.get(4).unwrap_or(&"").to_string();
                let process = parts.get(5).unwrap_or(&"").to_string();
                (state, local, remote, process)
            };

            let traffic_class = classify_traffic(&remote).to_string();
            conns.push(NetworkConnection { state, local_addr: local, remote_addr: remote, process, traffic_class });
        }
    }
    // Limit to 50 connections for sanity
    conns.truncate(50);
    conns
}

fn parse_network_interfaces(raw: &str) -> Vec<NetworkInterface> {
    let mut interfaces = Vec::new();

    // /proc/net/dev format:
    // Inter-|   Receive ...
    //  face |bytes    packets ...
    //   eth0: 12345  678 ...  98765  432 ...
    for line in raw.lines() {
        if let Some((name, rest)) = line.split_once(':') {
            let name = name.trim().to_string();
            if name == "lo" || name.starts_with("Inter") || name.starts_with("face") {
                continue;
            }
            let nums: Vec<u64> = rest.split_whitespace()
                .filter_map(|s| s.parse().ok())
                .collect();
            if nums.len() >= 9 {
                interfaces.push(NetworkInterface {
                    name,
                    rx_bytes: nums[0],
                    tx_bytes: nums[8],
                });
            }
        }
    }
    interfaces
}

fn parse_processes(raw: &str) -> Vec<ProcessInfo> {
    let mut procs = Vec::new();
    for line in raw.lines() {
        // ps aux format: USER PID %CPU %MEM VSZ RSS TTY STAT START TIME COMMAND
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 11 {
            let pid = match parts[1].parse::<u32>() {
                Ok(p) => p,
                Err(_) => continue, // skip header
            };
            let cpu_percent = parts[2].parse().unwrap_or(0.0);
            let mem_percent = parts[3].parse().unwrap_or(0.0);
            let name = parts[10..].join(" ");
            // Skip kernel threads and very low usage
            if !name.starts_with('[') && (cpu_percent > 0.1 || mem_percent > 0.5) {
                procs.push(ProcessInfo {
                    pid,
                    name: name.chars().take(60).collect(),
                    cpu_percent,
                    mem_percent,
                });
            }
        }
    }
    procs.truncate(10);
    procs
}

fn parse_llms(raw: &str) -> Vec<LlmInfo> {
    let mut llms = Vec::new();

    // Parse pgrep -a llama-server output
    for line in raw.lines() {
        if line.contains("llama-server") && !line.starts_with('{') {
            let model_name = line
                .split_whitespace()
                .skip_while(|s| *s != "-m" && *s != "--model")
                .nth(1)
                .map(|p| {
                    p.rsplit('/').next().unwrap_or(p).to_string()
                })
                .unwrap_or_else(|| "unknown model".to_string());

            llms.push(LlmInfo {
                model_name,
                engine: "llama-server".to_string(),
                status: "running".to_string(),
            });
        }
    }

    // Parse ollama API response (JSON in the output)
    if let Some(json_start) = raw.find('{') {
        let json_str = &raw[json_start..];
        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(json_str) {
            if let Some(models) = parsed.get("models").and_then(|m| m.as_array()) {
                for model in models {
                    if let Some(name) = model.get("name").and_then(|n| n.as_str()) {
                        llms.push(LlmInfo {
                            model_name: name.to_string(),
                            engine: "ollama".to_string(),
                            status: "loaded".to_string(),
                        });
                    }
                }
            }
        }
    }

    llms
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

                let last_seen = if is_online {
                    status.last_seen.clone()
                } else {
                    map.get(&status.node_id).and_then(|s| s.last_seen.clone())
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
