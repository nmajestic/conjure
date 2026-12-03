use std::sync::OnceLock;
use std::time::Duration;

use serde::{Deserialize, Serialize};

static HTTP_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();

fn http_client() -> Result<&'static reqwest::Client, String> {
    HTTP_CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .timeout(Duration::from_secs(180))
                .build()
                .map_err(|err| format!("cannot build http client: {err}"))
        })
        .as_ref()
        .map_err(Clone::clone)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

impl Message {
    pub fn system(content: impl Into<String>) -> Self {
        Self::for_role("system", content)
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self::for_role("user", content)
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self::for_role("assistant", content)
    }

    fn for_role(role: &str, content: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: content.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseFormat {
    JsonObject,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChatOpts {
    pub response_format: Option<ResponseFormat>,
    pub temperature: Option<f32>,
    pub seed: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct Client {
    pub base_url: String,
    pub model: String,
}

#[derive(Serialize)]
struct ResponseFormatPayload {
    #[serde(rename = "type")]
    kind: &'static str,
}

impl From<ResponseFormat> for ResponseFormatPayload {
    fn from(fmt: ResponseFormat) -> Self {
        match fmt {
            ResponseFormat::JsonObject => Self {
                kind: "json_object",
            },
        }
    }
}

#[derive(Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: &'a [Message],
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    response_format: Option<ResponseFormatPayload>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    seed: Option<u64>,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: ChoiceMessage,
}

#[derive(Deserialize)]
struct ChoiceMessage {
    content: String,
}

impl Client {
    pub fn new(base_url: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            model: model.into(),
        }
    }

    pub async fn chat(&self, messages: &[Message]) -> Result<String, String> {
        self.chat_with_opts(messages, &ChatOpts::default()).await
    }

    pub async fn chat_with_opts(
        &self,
        messages: &[Message],
        opts: &ChatOpts,
    ) -> Result<String, String> {
        if let Some(temperature) = opts.temperature
            && !temperature.is_finite()
        {
            return Err("temperature must be a finite number".into());
        }

        let endpoint = format!("{}/chat/completions", self.base_url.trim_end_matches('/'));
        let http = http_client()?;

        let mut response = self.send_chat(http, &endpoint, messages, opts).await?;

        if opts.response_format.is_some()
            && matches!(
                response.status(),
                reqwest::StatusCode::BAD_REQUEST | reqwest::StatusCode::UNPROCESSABLE_ENTITY
            )
        {
            let fallback_opts = ChatOpts {
                response_format: None,
                temperature: opts.temperature,
                seed: opts.seed,
            };
            response = self
                .send_chat(http, &endpoint, messages, &fallback_opts)
                .await?;
        }

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(format!(
                "server at {endpoint} returned {status}: {}",
                snippet(&body)
            ));
        }

        let payload: ChatResponse = response
            .json()
            .await
            .map_err(|err| format!("server at {endpoint} returned a malformed response: {err}"))?;
        let Some(choice) = payload.choices.into_iter().next() else {
            return Err(format!("server at {endpoint} returned no choices"));
        };
        Ok(choice.message.content)
    }

    async fn send_chat(
        &self,
        http: &reqwest::Client,
        endpoint: &str,
        messages: &[Message],
        opts: &ChatOpts,
    ) -> Result<reqwest::Response, String> {
        let request = ChatRequest {
            model: &self.model,
            messages,
            stream: false,
            response_format: opts.response_format.map(ResponseFormatPayload::from),
            temperature: opts.temperature,
            seed: opts.seed,
        };
        http.post(endpoint)
            .json(&request)
            .send()
            .await
            .map_err(|err| format!("cannot reach model server at {}: {err}", self.base_url))
    }
}

fn snippet(body: &str) -> String {
    let mut text: String = body.chars().take(200).collect();
    if body.chars().count() > 200 {
        text.push_str("...");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use httpmock::prelude::*;

    #[tokio::test]
    async fn chat_returns_assistant_content() {
        let server = MockServer::start();
        let mock = server.mock(|when, then| {
            when.method(POST).path("/chat/completions");
            then.status(200).json_body(serde_json::json!({
                "choices": [{"message": {"role": "assistant", "content": "hello"}}]
            }));
        });
        let client = Client::new(server.base_url(), "test-model");

        let reply = client.chat(&[Message::user("hi")]).await;

        mock.assert();
        assert_eq!(reply.unwrap(), "hello");
    }

    #[tokio::test]
    async fn chat_sends_no_authorization_header() {
        let server = MockServer::start();
        let mock = server.mock(|when, then| {
            when.method(POST)
                .path("/chat/completions")
                .header_missing("authorization");
            then.status(200).json_body(serde_json::json!({
                "choices": [{"message": {"role": "assistant", "content": "hello"}}]
            }));
        });
        let client = Client::new(server.base_url(), "test-model");

        let reply = client.chat(&[Message::user("hi")]).await;

        mock.assert();
        assert_eq!(reply.unwrap(), "hello");
    }

    #[tokio::test]
    async fn chat_reports_non_2xx_status() {
        let server = MockServer::start();
        let mock = server.mock(|when, then| {
            when.method(POST).path("/chat/completions");
            then.status(500)
                .json_body(serde_json::json!({"error": "boom"}));
        });
        let client = Client::new(server.base_url(), "test-model");

        let reply = client.chat(&[Message::user("hi")]).await;

        mock.assert();
        let err = reply.unwrap_err();
        assert!(err.contains("500"), "unexpected error: {err}");
    }

    #[tokio::test]
    async fn chat_with_opts_rejects_non_finite_temperature() {
        let server = MockServer::start();
        let mock = server.mock(|when, then| {
            when.method(POST).path("/chat/completions");
            then.status(200);
        });
        let client = Client::new(server.base_url(), "test-model");

        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let opts = ChatOpts {
                temperature: Some(bad),
                ..ChatOpts::default()
            };
            let err = client
                .chat_with_opts(&[Message::user("hi")], &opts)
                .await
                .unwrap_err();
            assert_eq!(err, "temperature must be a finite number");
        }
        mock.assert_calls(0);
    }
}
