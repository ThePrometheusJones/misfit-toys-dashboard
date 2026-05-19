use leptos::prelude::*;

#[component]
pub fn StatusDot(online: bool) -> impl IntoView {
    let class = if online {
        "status-dot online"
    } else {
        "status-dot offline"
    };

    view! {
        <span class=class></span>
    }
}
