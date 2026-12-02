use std::sync::OnceLock;
use std::time::Duration;

use serde::Deserialize;

static DISCOVER_CLIENT: OnceLock<Option<reqwest::Client>> = OnceLock::new();

fn discover_client() -> Option<&'static reqwest::Client> {
    DISCOVER_CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .timeout(Duration::from_secs(2))
                .build()
                .ok()
        })
        .as_ref()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    pub base_url: String,
    pub models: Vec<String>,
}

#[derive(Deserialize)]
struct ModelsResponse {
    data: Vec<ModelEntry>,
}

#[derive(Deserialize)]
struct ModelEntry {
    id: String,
}

pub fn local_urls() -> Vec<String> {
    vec![
        "http://localhost:11434/v1".into(),
        "http://localhost:1234/v1".into(),
        "http://localhost:8080/v1".into(),
        "http://localhost:8000/v1".into(),
    ]
}

pub async fn discover(urls: &[String]) -> Vec<Server> {
    let Some(http) = discover_client() else {
        return Vec::new();
    };
    let handles: Vec<_> = urls
        .iter()
        .map(|url| {
            let http = http.clone();
            let url = url.clone();
            tokio::spawn(async move { probe_server(&http, url).await })
        })
        .collect();
    let mut servers = Vec::new();
    for handle in handles {
        if let Ok(Some(server)) = handle.await {
            servers.push(server);
        }
    }
    servers
}

async fn probe_server(http: &reqwest::Client, url: String) -> Option<Server> {
    let response = http
        .get(format!("{}/models", url.trim_end_matches('/')))
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let payload = response.json::<ModelsResponse>().await.ok()?;
    let models = payload.data.into_iter().map(|entry| entry.id).collect();
    Some(Server {
        base_url: url,
        models,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use httpmock::prelude::*;

    #[test]
    fn local_urls_lists_all_default_servers() {
        assert_eq!(
            local_urls(),
            vec![
                "http://localhost:11434/v1".to_string(),
                "http://localhost:1234/v1".to_string(),
                "http://localhost:8080/v1".to_string(),
                "http://localhost:8000/v1".to_string(),
            ]
        );
    }

    #[tokio::test]
    async fn discover_finds_models_on_responsive_server() {
        let server = MockServer::start();
        let mock = server.mock(|when, then| {
            when.method(GET).path("/v1/models");
            then.status(200).json_body(serde_json::json!({
                "data": [{"id": "m1"}, {"id": "m2"}]
            }));
        });
        let urls = vec![format!("{}/v1", server.base_url())];

        let servers = discover(&urls).await;

        mock.assert();
        assert_eq!(
            servers,
            vec![Server {
                base_url: urls[0].clone(),
                models: vec!["m1".to_string(), "m2".to_string()],
            }]
        );
    }

    #[tokio::test]
    async fn discover_skips_unreachable_servers() {
        let urls = vec!["http://127.0.0.1:9/unlikely".to_string()];

        let servers = discover(&urls).await;

        assert!(servers.is_empty());
    }
}
