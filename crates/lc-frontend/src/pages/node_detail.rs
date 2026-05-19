use leptos::prelude::*;
use leptos_router::hooks::{use_navigate, use_params_map};
use crate::api::api_get;
use crate::components::node_card::NodeStatusData;
use crate::components::status_dot::StatusDot;

#[component]
pub fn NodeDetailPage() -> impl IntoView {
    let params = use_params_map();
    let navigate = use_navigate();
    let node = RwSignal::new(Option::<NodeStatusData>::None);

    let node_id = move || {
        params.read().get("id").unwrap_or_default()
    };

    // Fetch node data
    {
        let id = node_id();
        leptos::task::spawn_local(async move {
            if let Ok(data) = api_get::<NodeStatusData>(&format!("/api/nodes/{id}")).await {
                node.set(Some(data));
            }
        });
    }

    let nav = navigate.clone();
    let go_terminal = move |id: String| {
        let nav = nav.clone();
        move |_: web_sys::MouseEvent| {
            nav(&format!("/terminal/{}", id), Default::default());
        }
    };

    let go_back = move |_: web_sys::MouseEvent| {
        navigate("/", Default::default());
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
                    let mem_str = format!("{} / {} MB ({:.0}%)", sys.mem_used_mb, sys.mem_total_mb, sys.mem_percent);
                    let swap_str = format!("{} / {} MB", sys.swap_used_mb, sys.swap_total_mb);
                    let load_str = format!("{:.2} / {:.2} / {:.2}", sys.load_1, sys.load_5, sys.load_15);

                    let disk_rows = sys.disks.iter().map(|d| {
                        let mount = d.mount.clone();
                        let fs = d.filesystem.clone();
                        let size = format!("{:.0}G", d.size_gb);
                        let used = format!("{:.0}G", d.used_gb);
                        let pct = format!("{:.0}%", d.percent);
                        view! {
                            <tr>
                                <td class="mono">{mount}</td>
                                <td>{fs}</td>
                                <td>{size}</td>
                                <td>{used}</td>
                                <td>{pct}</td>
                            </tr>
                        }
                    }).collect::<Vec<_>>();

                    view! {
                        <div class="detail-grid">
                            <div class="info-card">
                                <h3>"System"</h3>
                                <div class="info-row">
                                    <span class="info-label">"Hostname"</span>
                                    <span class="info-value">{hostname}</span>
                                </div>
                                <div class="info-row">
                                    <span class="info-label">"OS"</span>
                                    <span class="info-value">{os}</span>
                                </div>
                                <div class="info-row">
                                    <span class="info-label">"Kernel"</span>
                                    <span class="info-value">{kernel}</span>
                                </div>
                                <div class="info-row">
                                    <span class="info-label">"Uptime"</span>
                                    <span class="info-value">{uptime}</span>
                                </div>
                                <div class="info-row">
                                    <span class="info-label">"CPU Cores"</span>
                                    <span class="info-value">{cpu_cores}</span>
                                </div>
                            </div>

                            <div class="info-card">
                                <h3>"Resources"</h3>
                                <div class="info-row">
                                    <span class="info-label">"Memory"</span>
                                    <span class="info-value">{mem_str}</span>
                                </div>
                                <div class="info-row">
                                    <span class="info-label">"Swap"</span>
                                    <span class="info-value">{swap_str}</span>
                                </div>
                                <div class="info-row">
                                    <span class="info-label">"Load (1/5/15)"</span>
                                    <span class="info-value">{load_str}</span>
                                </div>
                            </div>
                        </div>

                        <div class="info-card wide">
                            <h3>"Disks"</h3>
                            <table class="data-table">
                                <thead>
                                    <tr>
                                        <th>"Mount"</th>
                                        <th>"Type"</th>
                                        <th>"Size"</th>
                                        <th>"Used"</th>
                                        <th>"Use%"</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {disk_rows}
                                </tbody>
                            </table>
                        </div>
                    }
                });

                let svc_badges = n.services.iter().map(|s| {
                    let class = if s.running { "service-badge running" } else { "service-badge stopped" };
                    let name = s.name.clone();
                    view! {
                        <span class=class>{name}</span>
                    }
                }).collect::<Vec<_>>();

                view! {
                    <div class="detail-header">
                        <StatusDot online=n.online />
                        <h2>{name}</h2>
                        <span class="detail-host">{host}</span>
                        <button class="btn btn-primary" on:click=go_terminal(id_for_terminal)>
                            "Open Terminal"
                        </button>
                    </div>

                    <div class="detail-role">{role}</div>

                    {sys_view}

                    <div class="info-card wide">
                        <h3>"Services"</h3>
                        <div class="services-list">
                            {svc_badges}
                        </div>
                    </div>
                }
            })}
        </div>
    }
}
