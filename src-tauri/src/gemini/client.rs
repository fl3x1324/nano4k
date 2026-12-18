//! HTTP client for the Gemini Interactions API. No Tauri types here so it can be
//! tested in isolation against a wiremock server.

use std::time::{Duration, Instant};

use base64::Engine;
use reqwest::StatusCode;

use super::types::*;
use crate::error::{AppError, AppResult};

pub const DEFAULT_BASE_URL: &str = "https://generativelanguage.googleapis.com";
/// Revision used by the official image-generation REST examples.
pub const API_REVISION: &str = "2026-05-20";

#[derive(Debug, Clone)]
pub struct RetryPolicy {
    /// Total attempts including the first one.
    pub max_attempts: u32,
    pub base_delay: Duration,
    pub max_delay: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_attempts: 3,
            base_delay: Duration::from_secs(2),
            max_delay: Duration::from_secs(20),
        }
    }
}

impl RetryPolicy {
    fn delay_for(&self, attempt: u32, retry_after: Option<Duration>) -> Duration {
        let exp = self.base_delay.saturating_mul(2u32.saturating_pow(attempt));
        retry_after.unwrap_or(exp).min(self.max_delay)
    }
}

#[derive(Debug, Clone)]
pub struct ClientConfig {
    pub base_url: String,
    /// Per-HTTP-request timeout, and the overall deadline when polling.
    /// Google recommends ≥300 s for 4K/8K; 8K can take several minutes.
    pub timeout: Duration,
    pub retry: RetryPolicy,
    /// How often to poll an interaction that comes back `in_progress`.
    pub poll_interval: Duration,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.to_string(),
            timeout: Duration::from_secs(600),
            retry: RetryPolicy::default(),
            poll_interval: Duration::from_secs(3),
        }
    }
}

/// An input image to send alongside the prompt.
#[derive(Debug, Clone, PartialEq)]
pub struct InputImage {
    pub mime_type: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GenerateParams {
    pub model: String,
    pub prompt: String,
    pub aspect_ratio: Option<String>,
    pub image_size: Option<String>,
    /// `image/png` or `image/jpeg`; `None` lets the API choose.
    pub output_mime: Option<String>,
    pub references: Vec<InputImage>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GeneratedImage {
    pub mime_type: String,
    pub bytes: Vec<u8>,
    /// Any text the model returned alongside the image.
    pub text: Option<String>,
    pub usage: Option<Usage>,
    pub model_version: Option<String>,
}

pub struct GeminiClient {
    http: reqwest::Client,
    cfg: ClientConfig,
    api_key: String,
}

const TERMINAL: &[&str] = &[
    "completed",
    "failed",
    "cancelled",
    "incomplete",
    "requires_action",
    "requires_continuation",
];

impl GeminiClient {
    pub fn new(api_key: impl Into<String>, cfg: ClientConfig) -> AppResult<Self> {
        let http = reqwest::Client::builder()
            .timeout(cfg.timeout)
            .connect_timeout(Duration::from_secs(15))
            .user_agent(concat!("nano4k/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| AppError::Network(e.to_string()))?;
        Ok(Self {
            http,
            cfg,
            api_key: api_key.into(),
        })
    }

    fn url(&self, path: &str) -> String {
        format!("{}/{}", self.cfg.base_url.trim_end_matches('/'), path)
    }

    /// Build the JSON body for `interactions.create`. Public for unit tests.
    pub fn build_request(p: &GenerateParams) -> InteractionRequest {
        let b64 = base64::engine::general_purpose::STANDARD;
        let mut input = vec![InputItem::Text {
            text: p.prompt.clone(),
        }];
        input.extend(p.references.iter().map(|r| InputItem::Image {
            mime_type: r.mime_type.clone(),
            data: b64.encode(&r.bytes),
        }));
        let nonempty = |o: &Option<String>| o.clone().filter(|s| !s.trim().is_empty());
        InteractionRequest {
            model: p.model.trim_start_matches("models/").to_string(),
            input,
            response_format: ResponseFormat {
                kind: "image".into(),
                mime_type: nonempty(&p.output_mime),
                aspect_ratio: nonempty(&p.aspect_ratio),
                image_size: nonempty(&p.image_size),
            },
            store: false,
        }
    }

    /// Pull the final image out of a finished interaction.
    pub fn extract_image(it: Interaction) -> AppResult<GeneratedImage> {
        let status = it.status.clone().unwrap_or_else(|| "completed".into());
        let err_text = it
            .errors
            .iter()
            .map(|e| match (&e.code, &e.message) {
                (Some(c), Some(m)) => format!("{m} ({c})"),
                (None, Some(m)) => m.clone(),
                (Some(c), None) => c.clone(),
                (None, None) => String::new(),
            })
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("; ");

        let outputs: Vec<&ContentItem> = it
            .steps
            .iter()
            .filter(|s| s.kind == "model_output")
            .flat_map(|s| s.content.iter())
            .chain(it.outputs.iter())
            .collect();

        let text = outputs
            .iter()
            .filter(|c| c.kind.as_deref().unwrap_or("text") == "text")
            .filter_map(|c| c.text.as_deref())
            .collect::<Vec<_>>()
            .join("\n");
        let text = (!text.trim().is_empty()).then(|| text.trim().to_string());

        let is_image = |c: &&ContentItem| {
            c.data.is_some()
                && (c.kind.as_deref() == Some("image")
                    || c.mime_type
                        .as_deref()
                        .is_some_and(|m| m.starts_with("image/")))
        };
        // The last image is the final render.
        let image = outputs
            .iter()
            .rev()
            .copied()
            .find(is_image)
            .or(it.output_image.as_ref().filter(is_image));

        let Some(image) = image else {
            let detail = [
                Some(format!("Status: {status}.")),
                (!err_text.is_empty()).then(|| err_text.clone()),
                text.clone().map(|t| format!("Model said: {t}")),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ");
            let haystack = format!("{err_text} {}", text.clone().unwrap_or_default());
            return Err(if is_safety(&haystack) {
                AppError::Blocked(detail)
            } else {
                AppError::NoImage(detail)
            });
        };

        let bytes = base64::engine::general_purpose::STANDARD
            .decode(image.data.as_deref().unwrap_or_default().trim())
            .map_err(|e| AppError::BadResponse(format!("invalid base64 image data: {e}")))?;
        if bytes.is_empty() {
            return Err(AppError::BadResponse("empty image data".into()));
        }
        let mime_type = image
            .mime_type
            .clone()
            .or_else(|| sniff_mime(&bytes).map(String::from))
            .unwrap_or_else(|| "image/png".into());

        Ok(GeneratedImage {
            mime_type,
            bytes,
            text,
            usage: it.usage.clone(),
            model_version: it.model.clone(),
        })
    }

    pub async fn generate(&self, p: &GenerateParams) -> AppResult<GeneratedImage> {
        let started = Instant::now();
        let body = Self::build_request(p);
        let url = self.url("v1beta/interactions");
        let mut it: Interaction = self
            .send_with_retry(|| self.http.post(&url).json(&body))
            .await?;

        // Normally synchronous; poll if the server hands back an unfinished one.
        while !is_terminal(it.status.as_deref()) {
            let Some(id) = it.id.clone() else {
                return Err(AppError::BadResponse(format!(
                    "interaction is {} but has no id",
                    it.status.unwrap_or_default()
                )));
            };
            if started.elapsed() >= self.cfg.timeout {
                return Err(AppError::Timeout);
            }
            tokio::time::sleep(self.cfg.poll_interval).await;
            let poll_url = self.url(&format!("v1beta/interactions/{id}"));
            it = self.send_with_retry(|| self.http.get(&poll_url)).await?;
        }
        Self::extract_image(it)
    }

    /// List every model (follows pagination).
    pub async fn list_models(&self) -> AppResult<Vec<ApiModel>> {
        let mut out = Vec::new();
        let mut page_token: Option<String> = None;
        for _ in 0..20 {
            let url = self.url("v1beta/models");
            let token = page_token.clone();
            let page: ListModelsResponse = self
                .send_with_retry(|| {
                    let mut q: Vec<(&str, String)> = vec![("pageSize", "1000".into())];
                    if let Some(t) = &token {
                        q.push(("pageToken", t.clone()));
                    }
                    self.http.get(&url).query(&q)
                })
                .await?;
            out.extend(page.models);
            match page.next_page_token.filter(|t| !t.is_empty()) {
                Some(t) => page_token = Some(t),
                None => break,
            }
        }
        Ok(out)
    }

    async fn send_with_retry<T, F>(&self, make: F) -> AppResult<T>
    where
        T: serde::de::DeserializeOwned,
        F: Fn() -> reqwest::RequestBuilder,
    {
        let attempts = self.cfg.retry.max_attempts.max(1);
        let mut last_err = AppError::Other("no attempts made".into());
        for attempt in 0..attempts {
            let res = make()
                .header("x-goog-api-key", &self.api_key)
                .header("Api-Revision", API_REVISION)
                .send()
                .await;
            let resp = match res {
                Ok(r) => r,
                Err(e) if e.is_timeout() => return Err(AppError::Timeout),
                Err(e) => {
                    last_err = AppError::Network(e.to_string());
                    if attempt + 1 < attempts && e.is_connect() {
                        tokio::time::sleep(self.cfg.retry.delay_for(attempt, None)).await;
                        continue;
                    }
                    return Err(last_err);
                }
            };

            let status = resp.status();
            if status.is_success() {
                let bytes = resp.bytes().await.map_err(|e| {
                    if e.is_timeout() {
                        AppError::Timeout
                    } else {
                        AppError::Network(e.to_string())
                    }
                })?;
                return serde_json::from_slice(&bytes)
                    .map_err(|e| AppError::BadResponse(e.to_string()));
            }

            let retry_after = resp
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.trim().parse::<u64>().ok())
                .map(Duration::from_secs);
            let body = resp.text().await.unwrap_or_default();
            let err = map_status(status, &body);
            if is_retryable(status) && attempt + 1 < attempts {
                last_err = err;
                tokio::time::sleep(self.cfg.retry.delay_for(attempt, retry_after)).await;
                continue;
            }
            return Err(err);
        }
        Err(last_err)
    }
}

fn is_terminal(status: Option<&str>) -> bool {
    // A missing status means the server returned the finished object.
    status.is_none_or(|s| TERMINAL.contains(&s))
}

fn is_retryable(s: StatusCode) -> bool {
    matches!(s.as_u16(), 429 | 500 | 502 | 503 | 504)
}

fn is_safety(text: &str) -> bool {
    let t = text.to_ascii_lowercase();
    [
        "safety",
        "prohibited",
        "blocked",
        "blocklist",
        "policy",
        "recitation",
    ]
    .iter()
    .any(|k| t.contains(k))
}

fn sniff_mime(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(b"\x89PNG") {
        Some("image/png")
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

fn map_status(status: StatusCode, body: &str) -> AppError {
    let parsed = serde_json::from_str::<ApiErrorEnvelope>(body).ok();
    let msg = parsed
        .as_ref()
        .and_then(|e| e.error.message.clone())
        .unwrap_or_else(|| {
            let b = body.trim();
            if b.is_empty() {
                status.to_string()
            } else {
                b.chars().take(500).collect()
            }
        });
    match status.as_u16() {
        401 | 403 => AppError::Auth(msg),
        // Google returns 400 INVALID_ARGUMENT for a bad key, too.
        400 if msg.to_ascii_lowercase().contains("api key") => AppError::Auth(msg),
        400 if is_safety(&msg) => AppError::Blocked(msg),
        400 | 404 | 413 | 422 => AppError::InvalidRequest(msg),
        429 => AppError::RateLimited(msg),
        500..=599 => AppError::Server(msg),
        _ => AppError::Other(format!("HTTP {status}: {msg}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn params() -> GenerateParams {
        GenerateParams {
            model: "gemini-nano-banana-3".into(),
            prompt: "a lighthouse at dusk".into(),
            aspect_ratio: Some("16:9".into()),
            image_size: Some("8K".into()),
            output_mime: Some("image/png".into()),
            references: vec![],
        }
    }

    #[test]
    fn request_json_shape() {
        let v = serde_json::to_value(GeminiClient::build_request(&params())).unwrap();
        assert_eq!(
            v,
            json!({
                "model": "gemini-nano-banana-3",
                "input": [{"type": "text", "text": "a lighthouse at dusk"}],
                "response_format": {
                    "type": "image",
                    "mime_type": "image/png",
                    "aspect_ratio": "16:9",
                    "image_size": "8K"
                },
                "store": false
            })
        );
    }

    #[test]
    fn request_omits_empty_format_fields_and_strips_prefix() {
        let mut p = params();
        p.model = "models/gemini-3-pro-image".into();
        p.aspect_ratio = None;
        p.image_size = Some(String::new());
        p.output_mime = None;
        let v = serde_json::to_value(GeminiClient::build_request(&p)).unwrap();
        assert_eq!(v["model"], "gemini-3-pro-image");
        assert_eq!(v["response_format"], json!({"type": "image"}));
    }

    #[test]
    fn request_includes_references_as_image_items() {
        let mut p = params();
        p.references = vec![InputImage {
            mime_type: "image/png".into(),
            bytes: vec![1, 2, 3],
        }];
        let v = serde_json::to_value(GeminiClient::build_request(&p)).unwrap();
        assert_eq!(
            v["input"][1],
            json!({"type": "image", "mime_type": "image/png", "data": "AQID"})
        );
    }

    fn it(v: serde_json::Value) -> Interaction {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn extracts_last_model_output_image_and_ignores_thoughts() {
        let r = it(json!({
            "id": "abc",
            "status": "completed",
            "model": "gemini-nano-banana-3",
            "steps": [
                {"type": "thought", "summary": [{"type": "text", "text": "planning"}]},
                {"type": "model_output", "content": [
                    {"type": "text", "text": "Here you go"},
                    {"type": "image", "mime_type": "image/png", "data": "AAAA"},
                    {"type": "image", "mime_type": "image/png", "data": "AQID"}
                ]}
            ],
            "usage": {"total_output_tokens": 2000, "total_tokens": 2400}
        }));
        let img = GeminiClient::extract_image(r).unwrap();
        assert_eq!(img.bytes, vec![1, 2, 3]);
        assert_eq!(img.text.as_deref(), Some("Here you go"));
        assert_eq!(img.usage.unwrap().total_output_tokens, Some(2000));
        assert_eq!(img.model_version.as_deref(), Some("gemini-nano-banana-3"));
    }

    #[test]
    fn accepts_outputs_and_output_image_shapes() {
        let r =
            it(json!({"outputs": [{"type": "image", "mimeType": "image/jpeg", "data": "AQID"}]}));
        assert_eq!(
            GeminiClient::extract_image(r).unwrap().mime_type,
            "image/jpeg"
        );
        let r = it(
            json!({"status": "completed", "output_image": {"data": "AQID", "mime_type": "image/png"}}),
        );
        assert_eq!(GeminiClient::extract_image(r).unwrap().bytes, vec![1, 2, 3]);
    }

    #[test]
    fn sniffs_mime_when_missing() {
        let png = base64::engine::general_purpose::STANDARD.encode(b"\x89PNG\r\n\x1a\nrest");
        let r = it(
            json!({"steps": [{"type": "model_output", "content": [{"type": "image", "data": png}]}]}),
        );
        assert_eq!(
            GeminiClient::extract_image(r).unwrap().mime_type,
            "image/png"
        );
    }

    #[test]
    fn failed_with_safety_error_is_blocked() {
        let r = it(json!({
            "status": "failed",
            "errors": [{"code": "image_safety", "message": "Output blocked by safety filters"}]
        }));
        let e = GeminiClient::extract_image(r).unwrap_err();
        assert_eq!(e.kind(), "blocked");
        assert!(e.to_string().contains("safety filters"));
    }

    #[test]
    fn failed_other_is_no_image_with_reason() {
        let r = it(json!({"status": "failed", "errors": [{"message": "internal hiccup"}]}));
        let e = GeminiClient::extract_image(r).unwrap_err();
        assert_eq!(e.kind(), "no_image");
        assert!(e.to_string().contains("internal hiccup"));
        assert!(e.to_string().contains("failed"));
    }

    #[test]
    fn text_only_reply_is_no_image_with_text() {
        let r = it(
            json!({"status": "completed", "steps": [{"type": "model_output", "content": [
                {"type": "text", "text": "Could you describe the scene in more detail?"}
            ]}]}),
        );
        let e = GeminiClient::extract_image(r).unwrap_err();
        assert_eq!(e.kind(), "no_image");
        assert!(e.to_string().contains("more detail"));
    }

    #[test]
    fn bad_base64_is_bad_response() {
        let r = it(json!({"steps": [{"type": "model_output", "content": [
            {"type": "image", "mime_type": "image/png", "data": "!!!not base64"}
        ]}]}));
        assert_eq!(
            GeminiClient::extract_image(r).unwrap_err().kind(),
            "bad_response"
        );
    }

    #[test]
    fn terminal_statuses() {
        assert!(is_terminal(None));
        assert!(is_terminal(Some("completed")));
        assert!(is_terminal(Some("failed")));
        assert!(!is_terminal(Some("in_progress")));
    }

    #[test]
    fn status_mapping() {
        let body = r#"{"error":{"code":400,"message":"API key not valid. Please pass a valid API key.","status":"INVALID_ARGUMENT"}}"#;
        assert_eq!(map_status(StatusCode::BAD_REQUEST, body).kind(), "auth");
        assert_eq!(map_status(StatusCode::FORBIDDEN, "").kind(), "auth");
        let body = r#"{"error":{"code":400,"message":"image_size 8K not supported for this model","status":"INVALID_ARGUMENT"}}"#;
        let e = map_status(StatusCode::BAD_REQUEST, body);
        assert_eq!(e.kind(), "invalid_request");
        assert!(e.to_string().contains("8K not supported"));
        let body =
            r#"{"error":{"code":"invalid_request","message":"Prompt blocked by safety policy"}}"#;
        assert_eq!(map_status(StatusCode::BAD_REQUEST, body).kind(), "blocked");
        assert_eq!(
            map_status(StatusCode::TOO_MANY_REQUESTS, "").kind(),
            "rate_limited"
        );
        assert_eq!(
            map_status(StatusCode::SERVICE_UNAVAILABLE, "oops").kind(),
            "server"
        );
    }

    #[test]
    fn backoff_is_capped_and_honours_retry_after() {
        let p = RetryPolicy {
            max_attempts: 5,
            base_delay: Duration::from_secs(1),
            max_delay: Duration::from_secs(5),
        };
        assert_eq!(p.delay_for(0, None), Duration::from_secs(1));
        assert_eq!(p.delay_for(1, None), Duration::from_secs(2));
        assert_eq!(p.delay_for(10, None), Duration::from_secs(5));
        assert_eq!(
            p.delay_for(0, Some(Duration::from_secs(3))),
            Duration::from_secs(3)
        );
    }
}
