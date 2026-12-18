//! Wire types for the Gemini Interactions API (`POST /v1beta/interactions`) and
//! `GET /v1beta/models`. Requests are snake_case per the Interactions reference;
//! responses are parsed leniently (unknown fields ignored, camelCase accepted).

use serde::{Deserialize, Serialize};

// ---------- request ----------

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct InteractionRequest {
    pub model: String,
    pub input: Vec<InputItem>,
    pub response_format: ResponseFormat,
    /// Don't keep prompts/images server-side; we never read them back.
    pub store: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InputItem {
    Text { text: String },
    Image { mime_type: String, data: String },
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ResponseFormat {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aspect_ratio: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_size: Option<String>,
}

// ---------- response ----------

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Interaction {
    pub id: Option<String>,
    pub status: Option<String>,
    pub model: Option<String>,
    pub steps: Vec<Step>,
    /// Older/alternate shape: flat list of output content items.
    pub outputs: Vec<ContentItem>,
    /// SDK-style convenience field, if the server includes it.
    #[serde(alias = "outputImage")]
    pub output_image: Option<ContentItem>,
    pub usage: Option<Usage>,
    pub errors: Vec<InteractionError>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Step {
    #[serde(rename = "type")]
    pub kind: String,
    pub content: Vec<ContentItem>,
}

#[derive(Debug, Clone, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct ContentItem {
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub text: Option<String>,
    /// Base64-encoded bytes.
    pub data: Option<String>,
    #[serde(alias = "mimeType")]
    pub mime_type: Option<String>,
    pub uri: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
#[serde(default)]
pub struct Usage {
    pub total_input_tokens: Option<u64>,
    pub total_output_tokens: Option<u64>,
    pub total_thought_tokens: Option<u64>,
    pub total_tokens: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct InteractionError {
    pub code: Option<String>,
    pub message: Option<String>,
}

/// Google API error envelope: `{ "error": { "code", "message", "status" } }`.
#[derive(Debug, Clone, Deserialize)]
pub struct ApiErrorEnvelope {
    pub error: ApiErrorBody,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ApiErrorBody {
    #[serde(default)]
    pub code: Option<serde_json::Value>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
}

// ---------- models.list ----------

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ListModelsResponse {
    #[serde(default)]
    pub models: Vec<ApiModel>,
    #[serde(default, alias = "next_page_token")]
    pub next_page_token: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ApiModel {
    pub name: String,
    #[serde(default, alias = "display_name")]
    pub display_name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default, alias = "supported_generation_methods")]
    pub supported_generation_methods: Vec<String>,
}
