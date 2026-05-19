use leptos::prelude::*;
use leptos_router::hooks::{use_navigate, use_params_map};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::WebSocket;

#[component]
pub fn TerminalPage() -> impl IntoView {
    let params = use_params_map();
    let navigate = use_navigate();

    let node_id = params.read().get("id").unwrap_or_default();
    let title = format!("Terminal: {}", node_id);

    let go_back = {
        let navigate = navigate.clone();
        let node_id = node_id.clone();
        move |_: web_sys::MouseEvent| {
            navigate(&format!("/node/{}", node_id), Default::default());
        }
    };

    let container_ref = NodeRef::<leptos::html::Div>::new();
    let node_id_for_effect = node_id.clone();

    Effect::new(move |_| {
        let Some(el) = container_ref.get() else { return; };
        let el: &web_sys::HtmlElement = &el;
        let node_id = node_id_for_effect.clone();

        let el_js: JsValue = el.clone().into();

        leptos::task::spawn_local(async move {
            gloo_timers::future::TimeoutFuture::new(100).await;

            let window = web_sys::window().unwrap();

            // Check xterm.js loaded
            let terminal_class = match js_sys::Reflect::get(&window, &"Terminal".into()) {
                Ok(tc) if !tc.is_undefined() => tc,
                _ => {
                    web_sys::console::error_1(&"xterm.js not loaded".into());
                    return;
                }
            };

            // Build theme object
            let theme = js_sys::Object::new();
            js_sys::Reflect::set(&theme, &"background".into(), &"#0a0a0a".into()).unwrap();
            js_sys::Reflect::set(&theme, &"foreground".into(), &"#ffb000".into()).unwrap();
            js_sys::Reflect::set(&theme, &"cursor".into(), &"#ffb000".into()).unwrap();
            js_sys::Reflect::set(&theme, &"cursorAccent".into(), &"#0a0a0a".into()).unwrap();
            js_sys::Reflect::set(&theme, &"selectionBackground".into(), &"#ffb00040".into()).unwrap();

            // Build options
            let opts = js_sys::Object::new();
            js_sys::Reflect::set(&opts, &"theme".into(), &theme).unwrap();
            js_sys::Reflect::set(&opts, &"fontFamily".into(), &"'JetBrains Mono', 'Fira Code', monospace".into()).unwrap();
            js_sys::Reflect::set(&opts, &"fontSize".into(), &JsValue::from(14)).unwrap();
            js_sys::Reflect::set(&opts, &"cursorBlink".into(), &JsValue::from(true)).unwrap();

            // Construct terminal: new Terminal(opts)
            let ctor: &js_sys::Function = terminal_class.unchecked_ref();
            let terminal = match ctor.call1(&JsValue::UNDEFINED, &opts) {
                Ok(t) => {
                    // call1 doesn't use `new`, we need Reflect::construct
                    // Actually use the new operator
                    let args = js_sys::Array::new();
                    args.push(&opts.into());
                    match js_sys::Reflect::construct(ctor, &args) {
                        Ok(t) => t,
                        Err(e) => { web_sys::console::error_1(&e); return; }
                    }
                }
                Err(e) => { web_sys::console::error_1(&e); return; }
            };

            // terminal.open(container)
            let open_fn: js_sys::Function = js_sys::Reflect::get(&terminal, &"open".into())
                .unwrap()
                .unchecked_into();
            let _ = open_fn.call1(&terminal, &el_js);

            // Try FitAddon
            if let Ok(fac) = js_sys::Reflect::get(&window, &"FitAddon".into()) {
                if !fac.is_undefined() {
                    let fac: &js_sys::Function = fac.unchecked_ref();
                    if let Ok(fit_addon) = js_sys::Reflect::construct(fac, &js_sys::Array::new()) {
                        let load_fn: js_sys::Function = js_sys::Reflect::get(&terminal, &"loadAddon".into())
                            .unwrap()
                            .unchecked_into();
                        let _ = load_fn.call1(&terminal, &fit_addon);
                        let fit_fn: js_sys::Function = js_sys::Reflect::get(&fit_addon, &"fit".into())
                            .unwrap()
                            .unchecked_into();
                        let _ = fit_fn.call0(&fit_addon);
                    }
                }
            }

            // Connect WebSocket
            let location = window.location();
            let protocol = if location.protocol().unwrap_or_default() == "https:" { "wss:" } else { "ws:" };
            let host = location.host().unwrap_or_else(|_| "localhost:7800".into());
            let ws_url = format!("{}//{}/api/terminal/{}", protocol, host, node_id);

            let ws = match WebSocket::new(&ws_url) {
                Ok(ws) => ws,
                Err(e) => { web_sys::console::error_1(&e); return; }
            };
            ws.set_binary_type(web_sys::BinaryType::Arraybuffer);

            // WS message -> terminal.write()
            let terminal_for_msg = terminal.clone();
            let onmessage = Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |event: web_sys::MessageEvent| {
                if let Some(text) = event.data().as_string() {
                    let write_fn: js_sys::Function = js_sys::Reflect::get(&terminal_for_msg, &"write".into())
                        .unwrap()
                        .unchecked_into();
                    let _ = write_fn.call1(&terminal_for_msg, &text.into());
                }
            });
            ws.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
            onmessage.forget();

            // terminal.onData -> WS send
            let ws_for_data = ws.clone();
            let on_data_cb = Closure::<dyn FnMut(JsValue)>::new(move |data: JsValue| {
                if let Some(text) = data.as_string() {
                    let _ = ws_for_data.send_with_str(&text);
                }
            });
            let on_data_fn: js_sys::Function = js_sys::Reflect::get(&terminal, &"onData".into())
                .unwrap()
                .unchecked_into();
            let _ = on_data_fn.call1(&terminal, on_data_cb.as_ref());
            on_data_cb.forget();

            // WS error handler
            let onerror = Closure::<dyn FnMut(web_sys::ErrorEvent)>::new(move |_: web_sys::ErrorEvent| {
                web_sys::console::error_1(&"WebSocket error".into());
            });
            ws.set_onerror(Some(onerror.as_ref().unchecked_ref()));
            onerror.forget();
        });
    });

    view! {
        <div class="terminal-page">
            <div class="terminal-header">
                <button class="btn btn-secondary" on:click=go_back>"Back"</button>
                <h2>{title}</h2>
            </div>
            <div class="terminal-container" node_ref=container_ref></div>
        </div>
    }
}
