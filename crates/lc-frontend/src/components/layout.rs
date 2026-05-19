use leptos::prelude::*;
use leptos_router::components::Outlet;
use leptos_router::hooks::use_navigate;
use wasm_bindgen::JsCast;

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

    let toggle_theme = move |_: web_sys::MouseEvent| {
        let window = web_sys::window().unwrap();
        let doc = window.document().unwrap();
        let root = doc.document_element().unwrap();
        let current = root.get_attribute("data-theme").unwrap_or_default();
        let next = if current == "eink" { "" } else { "eink" };
        if next.is_empty() {
            let _ = root.remove_attribute("data-theme");
        } else {
            let _ = root.set_attribute("data-theme", next);
        }
        // Persist to localStorage
        if let Ok(Some(storage)) = window.local_storage() {
            let _ = storage.set_item("lc-theme", next);
        }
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
                    <div class="theme-toggle" on:click=toggle_theme>
                        "Toggle E-Ink"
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
