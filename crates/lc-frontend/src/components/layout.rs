use leptos::prelude::*;
use leptos_router::components::Outlet;
use leptos_router::hooks::use_navigate;

#[component]
pub fn AppShell() -> impl IntoView {
    let navigate = use_navigate();
    let current_path = RwSignal::new(String::from("/"));

    let nav_to = move |path: &'static str| {
        let navigate = navigate.clone();
        move |_| {
            current_path.set(path.to_string());
            navigate(path, Default::default());
        }
    };

    let is_active = move |path: &str| {
        if current_path.get() == path { "nav-item active" } else { "nav-item" }
    };

    view! {
        <div class="app-shell">
            <nav class="sidebar">
                <div class="sidebar-header">
                    <h1 class="logo-text">"LAB CONTROL"</h1>
                    <div class="subtitle">"Misfit Toys"</div>
                </div>

                <div class="nav-section">
                    <div class={move || is_active("/")} on:click=nav_to("/")>
                        "Dashboard"
                    </div>
                </div>

                <div class="nav-section" style="margin-top: auto;">
                    <div class="theme-toggle" id="theme-toggle">
                        "Theme"
                    </div>
                </div>
            </nav>

            <div class="topbar">
                <h2>"LAB CONTROL"</h2>
                <div class="sync-status">"Monitoring Active"</div>
            </div>

            <main class="main-content">
                <Outlet />
            </main>
        </div>
    }
}
