use leptos::prelude::*;
use leptos_router::hooks::{use_navigate, use_params_map};
use crate::api::{api_get, api_post};
use crate::components::node_card::{NodeStatusData, TsharkCaptureData};
use crate::components::status_dot::StatusDot;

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
pub fn NodeDetailPage() -> impl IntoView {
    let params = use_params_map();
    let navigate = use_navigate();
    let node = RwSignal::new(Option::<NodeStatusData>::None);
    let capture_result = RwSignal::new(Option::<String>::None);
    let capturing = RwSignal::new(false);

    let node_id = params.read().get("id").unwrap_or_default();

    // Fetch node data
    {
        let id = node_id.clone();
        leptos::task::spawn_local(async move {
            if let Ok(data) = api_get::<NodeStatusData>(&format!("/api/nodes/{id}")).await {
                node.set(Some(data));
            }
        });
    }

    let nav = navigate.clone();
    let go_terminal = move |id: String| {
        let nav = nav.clone();
        move |_: web_sys::MouseEvent| { nav(&format!("/terminal/{}", id), Default::default()); }
    };

    let go_back = move |_: web_sys::MouseEvent| { navigate("/", Default::default()); };

    let node_id_for_capture = node_id.clone();
    let do_capture = move |_: web_sys::MouseEvent| {
        let id = node_id_for_capture.clone();
        capturing.set(true);
        capture_result.set(None);
        leptos::task::spawn_local(async move {
            match api_post::<TsharkCaptureData>(&format!("/api/capture/{id}?duration=10")).await {
                Ok(cap) => capture_result.set(Some(cap.summary)),
                Err(e) => capture_result.set(Some(format!("Error: {e}"))),
            }
            capturing.set(false);
        });
    };

    view! {
        <div class="node-detail">
            <div class="detail-nav">
                <button class="btn btn-secondary" on:click=go_back>"Back"</button>
            </div>

            {move || node.get().map(|n| {
                let id_for_terminal = n.node_id.clone();
                let name = n.name.clone();
                let host = n.host.clone();
                let role = n.role.clone();

                let sys_view = n.system.as_ref().map(|sys| {
                    let hostname = sys.hostname.clone();
                    let os = sys.os.clone();
                    let kernel = sys.kernel.clone();
                    let uptime = sys.uptime.clone();
                    let cpu_cores = sys.cpu_cores;
                    let cpu_pct = sys.cpu_percent.unwrap_or(0.0);
                    let mem_str = format!("{} / {} MB ({:.0}%)", sys.mem_used_mb, sys.mem_total_mb, sys.mem_percent);
                    let avail_str = format!("Available: {} MB | Buff/Cache: {} MB", sys.mem_available_mb, sys.mem_bufcache_mb);
                    let swap_str = format!("{} / {} MB", sys.swap_used_mb, sys.swap_total_mb);
                    let load_str = format!("{:.2} / {:.2} / {:.2}", sys.load_1, sys.load_5, sys.load_15);
                    let activity = sys.activity.clone().to_uppercase();

                    let disk_rows = sys.disks.iter().map(|d| {
                        let mount = d.mount.clone();
                        let fs = d.filesystem.clone();
                        let size = format!("{:.0}G", d.size_gb);
                        let used = format!("{:.0}G", d.used_gb);
                        let pct = format!("{:.0}%", d.percent);
                        view! { <tr><td class="mono">{mount}</td><td>{fs}</td><td>{size}</td><td>{used}</td><td>{pct}</td></tr> }
                    }).collect::<Vec<_>>();

                    // GPU section
                    let gpu_rows = sys.gpus.iter().map(|g| {
                        let name = g.name.clone();
                        let util = format!("{:.0}%", g.utilization_percent);
                        let vram = format!("{} / {} MB", g.memory_used_mb, g.memory_total_mb);
                        let temp = g.temperature_c.map(|t| format!("{}C", t)).unwrap_or_else(|| "--".into());
                        let engine = g.engine.clone();
                        view! { <tr><td>{name}</td><td>{util}</td><td>{vram}</td><td>{temp}</td><td class="mono">{engine}</td></tr> }
                    }).collect::<Vec<_>>();

                    // Battery section
                    let battery_view = sys.battery.as_ref().map(|b| {
                        let pct = b.capacity_percent;
                        let status = b.status.clone();
                        let bar_class = if pct > 50 { "battery-fill high" }
                            else if pct > 20 { "battery-fill mid" }
                            else { "battery-fill low" };
                        let bar_width = format!("{}%", pct);
                        view! {
                            <div class="info-card">
                                <h3>"Battery"</h3>
                                <div class="battery-indicator">
                                    <div class="battery-bar">
                                        <div class=bar_class style=format!("width: {bar_width}")></div>
                                    </div>
                                    <span class="battery-text">{format!("{}% — {}", pct, status)}</span>
                                </div>
                            </div>
                        }
                    });

                    // Packet ticker — 15 lines, expanded view
                    let packet_lines_expanded = sys.network.as_ref().map(|net| {
                        net.connections.iter().rev().take(15).map(|c| {
                            let css = format!("packet-line {}", c.traffic_class);
                            let label = format!("\u{2192} {} {} {}", c.remote_addr, c.state, c.process.chars().take(20).collect::<String>());
                            view! { <div class=css>{label}</div> }
                        }).collect::<Vec<_>>()
                    });

                    // Full connection table
                    let conn_rows = sys.network.as_ref().map(|net| {
                        net.connections.iter().take(30).map(|c| {
                            let class = format!("traffic-{}", c.traffic_class);
                            let state = c.state.clone();
                            let local = c.local_addr.clone();
                            let remote = c.remote_addr.clone();
                            let proc_name = c.process.clone();
                            view! { <tr class=class><td>{state}</td><td class="mono">{local}</td><td class="mono">{remote}</td><td>{proc_name}</td></tr> }
                        }).collect::<Vec<_>>()
                    });

                    // Interface stats
                    let iface_rows = sys.network.as_ref().map(|net| {
                        net.interfaces.iter().map(|i| {
                            let name = i.name.clone();
                            let rx = format_bytes(i.rx_bytes);
                            let tx = format_bytes(i.tx_bytes);
                            view! { <tr><td class="mono">{name}</td><td>{rx}</td><td>{tx}</td></tr> }
                        }).collect::<Vec<_>>()
                    });

                    // Processes
                    let proc_rows = sys.top_processes.iter().map(|p| {
                        let pid = p.pid;
                        let name = p.name.clone();
                        let cpu = format!("{:.1}%", p.cpu_percent);
                        let mem = format!("{:.1}%", p.mem_percent);
                        view! { <tr><td>{pid}</td><td class="mono">{name}</td><td>{cpu}</td><td>{mem}</td></tr> }
                    }).collect::<Vec<_>>();

                    // LLMs
                    let llm_badges = sys.llms.iter().map(|l| {
                        let label = format!("{} ({})", l.model_name, l.engine);
                        let status = l.status.clone();
                        view! { <div class="llm-badge"><span class="llm-name">{label}</span><span class="llm-status">{status}</span></div> }
                    }).collect::<Vec<_>>();

                    view! {
                        <div class="detail-grid">
                            <div class="info-card">
                                <h3>"System"</h3>
                                <div class="info-row"><span class="info-label">"Hostname"</span><span class="info-value">{hostname}</span></div>
                                <div class="info-row"><span class="info-label">"OS"</span><span class="info-value">{os}</span></div>
                                <div class="info-row"><span class="info-label">"Kernel"</span><span class="info-value">{kernel}</span></div>
                                <div class="info-row"><span class="info-label">"Uptime"</span><span class="info-value">{uptime}</span></div>
                                <div class="info-row"><span class="info-label">"CPU Cores"</span><span class="info-value">{cpu_cores}</span></div>
                                <div class="info-row"><span class="info-label">"Status"</span><span class="info-value">{activity}</span></div>
                            </div>

                            <div class="info-card">
                                <h3>"Resources"</h3>
                                <div class="info-row"><span class="info-label">"CPU"</span><span class="info-value">{format!("{:.1}%", cpu_pct)}</span></div>
                                <div class="info-row"><span class="info-label">"Memory"</span><span class="info-value">{mem_str}</span></div>
                                <div class="info-row"><span class="info-label">""</span><span class="info-value detail-sub">{avail_str}</span></div>
                                <div class="info-row"><span class="info-label">"Swap"</span><span class="info-value">{swap_str}</span></div>
                                <div class="info-row"><span class="info-label">"Load (1/5/15)"</span><span class="info-value">{load_str}</span></div>
                            </div>
                        </div>

                        {battery_view}

                        {(!gpu_rows.is_empty()).then(|| view! {
                            <div class="info-card wide">
                                <h3>"GPUs"</h3>
                                <table class="data-table">
                                    <thead><tr><th>"Name"</th><th>"Util"</th><th>"VRAM"</th><th>"Temp"</th><th>"Engine"</th></tr></thead>
                                    <tbody>{gpu_rows}</tbody>
                                </table>
                            </div>
                        })}

                        {(!llm_badges.is_empty()).then(|| view! {
                            <div class="info-card wide">
                                <h3>"LLMs"</h3>
                                <div class="llm-list">{llm_badges}</div>
                            </div>
                        })}

                        <div class="info-card wide">
                            <h3>"Disks"</h3>
                            <table class="data-table">
                                <thead><tr><th>"Mount"</th><th>"Type"</th><th>"Size"</th><th>"Used"</th><th>"Use%"</th></tr></thead>
                                <tbody>{disk_rows}</tbody>
                            </table>
                        </div>

                        {packet_lines_expanded.map(|lines| view! {
                            <div class="info-card wide">
                                <h3>"Live Packets"</h3>
                                <div class="packet-ticker-expanded">{lines}</div>
                            </div>
                        })}

                        {conn_rows.map(|rows| view! {
                            <div class="info-card wide">
                                <div class="card-header-row">
                                    <h3>"Network Connections"</h3>
                                    <button class="btn btn-capture" on:click=do_capture.clone() disabled=move || capturing.get()>
                                        {move || if capturing.get() { "Capturing..." } else { "Capture 10s" }}
                                    </button>
                                </div>
                                {move || capture_result.get().map(|r| view! {
                                    <pre class="capture-result">{r}</pre>
                                })}
                                <table class="data-table">
                                    <thead><tr><th>"State"</th><th>"Local"</th><th>"Remote"</th><th>"Process"</th></tr></thead>
                                    <tbody>{rows}</tbody>
                                </table>
                            </div>
                        })}

                        {iface_rows.map(|rows| view! {
                            <div class="info-card wide">
                                <h3>"Interfaces"</h3>
                                <table class="data-table">
                                    <thead><tr><th>"Interface"</th><th>"RX"</th><th>"TX"</th></tr></thead>
                                    <tbody>{rows}</tbody>
                                </table>
                            </div>
                        })}

                        {(!proc_rows.is_empty()).then(|| view! {
                            <div class="info-card wide">
                                <h3>"Top Processes"</h3>
                                <table class="data-table process-table">
                                    <thead><tr><th>"PID"</th><th>"Name"</th><th>"CPU%"</th><th>"MEM%"</th></tr></thead>
                                    <tbody>{proc_rows}</tbody>
                                </table>
                            </div>
                        })}
                    }
                });

                let svc_badges = n.services.iter().map(|s| {
                    let class = if s.running { "service-badge running" } else { "service-badge stopped" };
                    let name = s.name.clone();
                    view! { <span class=class>{name}</span> }
                }).collect::<Vec<_>>();

                view! {
                    <div class="detail-header">
                        <StatusDot online=n.online />
                        <h2>{name}</h2>
                        <span class="detail-host">{host}</span>
                        <button class="btn btn-primary" on:click=go_terminal(id_for_terminal)>"Open Terminal"</button>
                    </div>
                    <div class="detail-role">{role}</div>
                    {sys_view}
                    <div class="info-card wide">
                        <h3>"Services"</h3>
                        <div class="services-list">{svc_badges}</div>
                    </div>
                }
            })}
        </div>
    }
}
