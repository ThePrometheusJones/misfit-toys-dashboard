use gloo_net::http::Request;
use serde::de::DeserializeOwned;

pub async fn api_get<T: DeserializeOwned>(path: &str) -> Result<T, String> {
    let resp = Request::get(path)
        .send()
        .await
        .map_err(|e| format!("Network error: {e}"))?;

    if !resp.ok() {
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("HTTP {}: {text}", resp.status()));
    }

    resp.json().await.map_err(|e| format!("Parse error: {e}"))
}

pub async fn api_post<T: DeserializeOwned>(path: &str) -> Result<T, String> {
    let resp = Request::post(path)
        .send()
        .await
        .map_err(|e| format!("Network error: {e}"))?;

    if !resp.ok() {
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("HTTP {}: {text}", resp.status()));
    }

    resp.json().await.map_err(|e| format!("Parse error: {e}"))
}
