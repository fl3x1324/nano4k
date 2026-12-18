//! Orchestrates one generation: validate → load refs → call API → save → record.
//! Free of Tauri types so the whole flow is integration-testable.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use serde::Deserialize;

use crate::error::{AppError, AppResult};
use crate::gemini::{catalog, GeminiClient, GenerateParams};
use crate::history::{HistoryItem, HistoryRepo};
use crate::imageio;

pub const MAX_PROMPT_CHARS: usize = 30_000;

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GenerateRequest {
    pub model: String,
    pub prompt: String,
    #[serde(default)]
    pub aspect_ratio: Option<String>,
    #[serde(default)]
    pub image_size: Option<String>,
    #[serde(default)]
    pub reference_paths: Vec<String>,
    /// `png` | `jpeg`; anything else lets the API decide.
    #[serde(default)]
    pub output_format: Option<String>,
}

pub fn output_mime(format: Option<&str>) -> Option<String> {
    match format.map(|f| f.trim().to_ascii_lowercase()).as_deref() {
        Some("png") => Some("image/png".into()),
        Some("jpeg") | Some("jpg") => Some("image/jpeg".into()),
        _ => None,
    }
}

/// Normalize and validate. Returns the image size actually sent (if any).
pub fn validate(req: &GenerateRequest) -> AppResult<Option<String>> {
    if req.prompt.trim().is_empty() {
        return Err(AppError::InvalidRequest("Prompt is empty.".into()));
    }
    if req.prompt.chars().count() > MAX_PROMPT_CHARS {
        return Err(AppError::InvalidRequest("Prompt is too long.".into()));
    }
    if req.model.trim().is_empty() {
        return Err(AppError::InvalidRequest("No model selected.".into()));
    }
    if req.reference_paths.len() > 14 {
        return Err(AppError::InvalidRequest(
            "At most 14 reference images are supported.".into(),
        ));
    }
    let sizes = catalog::sizes_for(&req.model);
    if sizes.is_empty() {
        return Ok(None);
    }
    match req
        .image_size
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        None => Ok(None),
        Some(s) => sizes
            .iter()
            .find(|x| x.eq_ignore_ascii_case(s))
            .map(|x| Some(x.clone()))
            .ok_or_else(|| {
                AppError::InvalidRequest(format!(
                    "{} doesn't support size {s} (supports {}).",
                    req.model,
                    sizes.join(", ")
                ))
            }),
    }
}

pub fn file_stem(now: chrono::DateTime<chrono::Utc>, id: &str) -> String {
    format!(
        "nano4k_{}_{}",
        now.format("%Y%m%d_%H%M%S"),
        &id[..8.min(id.len())]
    )
}

pub async fn generate_and_store(
    client: &GeminiClient,
    history: &Mutex<HistoryRepo>,
    out_dir: &Path,
    thumb_dir: &Path,
    req: GenerateRequest,
) -> AppResult<HistoryItem> {
    let image_size = validate(&req)?;
    let started = Instant::now();

    let paths = req.reference_paths.clone();
    let references = tokio::task::spawn_blocking(move || imageio::load_references(&paths))
        .await
        .map_err(|e| AppError::Other(e.to_string()))??;

    let params = GenerateParams {
        model: req.model.clone(),
        prompt: req.prompt.clone(),
        aspect_ratio: req
            .aspect_ratio
            .clone()
            .filter(|s| !s.is_empty() && s != "auto"),
        image_size: image_size.clone(),
        output_mime: output_mime(req.output_format.as_deref()),
        references,
    };
    let img = client.generate(&params).await?;

    let now = chrono::Utc::now();
    let id = uuid::Uuid::new_v4().to_string();
    let meta = serde_json::json!({
        "prompt": req.prompt,
        "model": req.model,
        "modelVersion": img.model_version,
        "aspectRatio": params.aspect_ratio,
        "imageSize": image_size,
        "createdAt": now.to_rfc3339(),
        "generator": concat!("nano4k ", env!("CARGO_PKG_VERSION")),
    })
    .to_string();

    let out_dir: PathBuf = out_dir.to_path_buf();
    let thumb_dir: PathBuf = thumb_dir.to_path_buf();
    let stem = file_stem(now, &id);
    let mime = img.mime_type.clone();
    let bytes = img.bytes;
    let saved = tokio::task::spawn_blocking(move || {
        imageio::save_generated(&out_dir, &thumb_dir, &stem, &mime, &bytes, Some(&meta))
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))??;

    let item = HistoryItem {
        id,
        created_at: now.to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        prompt: req.prompt,
        model: req.model.clone(),
        aspect_ratio: params.aspect_ratio,
        image_size: image_size.clone(),
        file_path: saved.path.to_string_lossy().into_owned(),
        thumb_path: saved.thumb_path.map(|p| p.to_string_lossy().into_owned()),
        width: saved.width,
        height: saved.height,
        mime_type: img.mime_type,
        bytes: saved.bytes,
        cost_usd: catalog::estimate_cost(&req.model, image_size.as_deref()),
        model_text: img.text,
        reference_paths: req.reference_paths,
        duration_ms: started.elapsed().as_millis() as u64,
    };
    history
        .lock()
        .map_err(|_| AppError::Storage("history lock poisoned".into()))?
        .insert(&item)?;
    Ok(item)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req() -> GenerateRequest {
        GenerateRequest {
            model: "gemini-3-pro-image".into(),
            prompt: "x".into(),
            aspect_ratio: None,
            image_size: Some("4k".into()),
            reference_paths: vec![],
            output_format: None,
        }
    }

    #[test]
    fn validate_normalizes_size_case() {
        assert_eq!(validate(&req()).unwrap(), Some("4K".into()));
    }

    #[test]
    fn validate_rejects() {
        let mut r = req();
        r.prompt = "   ".into();
        assert!(validate(&r).is_err());
        let mut r = req();
        r.image_size = Some("8K".into());
        assert!(validate(&r)
            .unwrap_err()
            .to_string()
            .contains("supports 1K, 2K, 4K"));
        let mut r = req();
        r.reference_paths = vec!["a.png".into(); 15];
        assert!(validate(&r).is_err());
    }

    #[test]
    fn legacy_model_drops_size() {
        let mut r = req();
        r.model = "gemini-2.5-flash-image".into();
        assert_eq!(validate(&r).unwrap(), None);
    }

    #[test]
    fn output_format_mapping() {
        assert_eq!(output_mime(Some("PNG")).as_deref(), Some("image/png"));
        assert_eq!(output_mime(Some("jpeg")).as_deref(), Some("image/jpeg"));
        assert_eq!(output_mime(Some("gif")), None);
        assert_eq!(output_mime(None), None);
    }

    #[test]
    fn eight_k_only_on_models_that_support_it() {
        let mut r = req();
        r.image_size = Some("8K".into());
        assert!(validate(&r).is_err());
        r.model = "gemini-nano-banana-3".into();
        assert_eq!(validate(&r).unwrap().as_deref(), Some("8K"));
    }

    #[test]
    fn stem_format() {
        let t = chrono::DateTime::parse_from_rfc3339("2026-12-18T09:08:07Z")
            .unwrap()
            .to_utc();
        assert_eq!(
            file_stem(t, "abcdef123456"),
            "nano4k_20261218_090807_abcdef12"
        );
    }
}
