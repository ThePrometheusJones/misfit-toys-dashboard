use leptos::prelude::*;
use leptos_router::components::*;
use leptos_router::path;

use crate::pages::*;
use crate::components::layout::AppShell;

#[component]
pub fn App() -> impl IntoView {
    view! {
        <Router>
            <Routes fallback=|| view! { <p>"Page not found"</p> }>
                <ParentRoute path=path!("/") view=AppShell>
                    <Route path=path!("/") view=DashboardPage />
                    <Route path=path!("/node/:id") view=NodeDetailPage />
                    <Route path=path!("/terminal/:id") view=TerminalPage />
                </ParentRoute>
            </Routes>
        </Router>
    }
}
