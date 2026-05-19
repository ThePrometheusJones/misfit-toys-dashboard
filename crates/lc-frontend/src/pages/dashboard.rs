use leptos::prelude::*;
use crate::api::api_get;
use crate::components::node_card::{NodeCard, NodeStatusData};

#[component]
pub fn DashboardPage() -> impl IntoView {
    let nodes = RwSignal::new(Vec::<NodeStatusData>::new());
    let error = RwSignal::new(Option::<String>::None);

    let fetch_nodes = move || {
        leptos::task::spawn_local(async move {
            match api_get::<Vec<NodeStatusData>>("/api/nodes").await {
                Ok(data) => {
                    nodes.set(data);
                    error.set(None);
                }
                Err(e) => error.set(Some(e)),
            }
        });
    };

    // Initial fetch
    fetch_nodes();

    // Auto-refresh every 10 seconds
    let fetch_for_interval = fetch_nodes.clone();
    leptos::task::spawn_local(async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(10_000).await;
            fetch_for_interval();
        }
    });

    view! {
        <div class="dashboard">
            <div class="page-header">
                <h2>"Nodes"</h2>
                <span class="node-count">{move || format!("{} nodes", nodes.get().len())}</span>
            </div>

            {move || error.get().map(|e| view! {
                <div class="error-banner">{e}</div>
            })}

            <div class="node-grid">
                {move || nodes.get().into_iter().map(|node| {
                    view! { <NodeCard node=node /> }
                }).collect::<Vec<_>>()}
            </div>
        </div>
    }
}
