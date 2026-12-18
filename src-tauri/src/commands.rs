//! Thin Tauri command layer over the plain-Rust services.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_opener::OpenerExt;

use crate::error::{AppError, AppResult};
use crate::gemini::{catalog, ClientConfig, GeminiClient};
use crate::history::{HistoryItem, HistoryRepo};
use crate::secrets::{self, KeySource, SecretStore};
use crate::service::{self, GenerateRequest};
use crate::settings::Settings;

pub struct AppState {
    pub secrets: Box<dyn SecretStore>,
    pub history: Mutex<HistoryRepo>,
    pub settings: Mutex<Settings>,
    pub settings_path: PathBuf,
    pub thumb_dir: PathBuf,
    pub client_config: ClientConfig,
}

impl AppState {
    fn client_with_key(&self, key: &str) -> AppResult<GeminiClient> {
        GeminiClient::new(key, self.client_config.clone())
    }

    fn client(&self) -> AppResult<GeminiClient> {
        let (key, _) =
            secrets::resolve_key(self.secrets.as_ref(), std::env::var(secrets::ENV_VAR).ok())?;
        self.client_with_key(&key)
    }

    fn settings(&self) -> Settings {
        self.settings.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyStatus {
    configured: bool,
    source: Option<KeySource>,
    error: Option<String>,
}

#[tauri::command]
pub fn get_key_status(state: State<'_, AppState>) -> KeyStatus {
    match secrets::resolve_key(state.secrets.as_ref(), std::env::var(secrets::ENV_VAR).ok()) {
        Ok((_, src)) => KeyStatus {
            configured: true,
            source: Some(src),
            error: None,
        },
        Err(AppError::MissingApiKey) => KeyStatus {
            configured: false,
            source: None,
            error: None,
        },
        Err(e) => KeyStatus {
            configured: false,
            source: None,
            error: Some(e.to_string()),
        },
    }
}

/// Validates the key against the live API before saving it.
#[tauri::command]
pub async fn set_api_key(state: State<'_, AppState>, key: String) -> AppResult<()> {
    let key = secrets::normalize_key(&key)?;
    state.client_with_key(&key)?.list_models().await?;
    state.secrets.set(&key)
}

#[tauri::command]
pub fn clear_api_key(state: State<'_, AppState>) -> AppResult<()> {
    state.secrets.clear()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelList {
    models: Vec<catalog::ModelInfo>,
    live: bool,
    error: Option<String>,
}

#[tauri::command]
pub async fn list_models(state: State<'_, AppState>) -> AppResult<ModelList> {
    let fallback = |e: AppError| ModelList {
        models: catalog::fallback_models(),
        live: false,
        error: Some(e.to_string()),
    };
    let client = match state.client() {
        Ok(c) => c,
        Err(e) => return Ok(fallback(e)),
    };
    match client.list_models().await {
        Ok(raw) => {
            let models = catalog::models_from_api(&raw);
            if models.is_empty() {
                Ok(fallback(AppError::Other(
                    "No image models returned by the API.".into(),
                )))
            } else {
                Ok(ModelList {
                    models,
                    live: true,
                    error: None,
                })
            }
        }
        Err(e) => Ok(fallback(e)),
    }
}

#[tauri::command]
pub async fn generate(
    state: State<'_, AppState>,
    mut request: GenerateRequest,
) -> AppResult<HistoryItem> {
    let client = state.client()?;
    let settings = state.settings();
    if request.output_format.is_none() {
        request.output_format = Some(settings.output_format.clone());
    }
    let out_dir = settings.resolved_output_dir();
    service::generate_and_store(&client, &state.history, &out_dir, &state.thumb_dir, request).await
}

/// Save a copy of an image elsewhere (format follows the destination extension).
#[tauri::command]
pub async fn export_image(src: String, dest: String) -> AppResult<()> {
    tokio::task::spawn_blocking(move || {
        crate::imageio::export_image(std::path::Path::new(&src), std::path::Path::new(&dest))
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?
}

/// Put the full-resolution image on the system clipboard.
#[tauri::command]
pub async fn copy_image(app: AppHandle, path: String) -> AppResult<()> {
    let (rgba, w, h) =
        tokio::task::spawn_blocking(move || crate::imageio::load_rgba(std::path::Path::new(&path)))
            .await
            .map_err(|e| AppError::Other(e.to_string()))??;
    app.clipboard()
        .write_image(&tauri::image::Image::new_owned(rgba, w, h))
        .map_err(|e| AppError::Other(format!("Clipboard: {e}")))
}

fn history<'a>(
    state: &'a State<'_, AppState>,
) -> AppResult<std::sync::MutexGuard<'a, HistoryRepo>> {
    state
        .history
        .lock()
        .map_err(|_| AppError::Storage("history lock poisoned".into()))
}

#[tauri::command]
pub fn list_history(
    state: State<'_, AppState>,
    limit: Option<u32>,
    offset: Option<u32>,
    query: Option<String>,
) -> AppResult<Vec<HistoryItem>> {
    history(&state)?.list(
        limit.unwrap_or(100).min(1000),
        offset.unwrap_or(0),
        query.as_deref(),
    )
}

#[tauri::command]
pub fn delete_history(state: State<'_, AppState>, id: String, delete_file: bool) -> AppResult<()> {
    let repo = history(&state)?;
    if let Some(item) = repo.get(&id)? {
        if delete_file {
            let _ = std::fs::remove_file(&item.file_path);
            if let Some(t) = &item.thumb_path {
                let _ = std::fs::remove_file(t);
            }
        }
        repo.delete(&id)?;
    }
    Ok(())
}

#[tauri::command]
pub fn total_cost(state: State<'_, AppState>) -> AppResult<f64> {
    history(&state)?.total_cost()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    #[serde(flatten)]
    settings: Settings,
    resolved_output_dir: String,
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> SettingsView {
    let settings = state.settings();
    SettingsView {
        resolved_output_dir: settings
            .resolved_output_dir()
            .to_string_lossy()
            .into_owned(),
        settings,
    }
}

#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, settings: Settings) -> AppResult<SettingsView> {
    settings.save(&state.settings_path)?;
    *state
        .settings
        .lock()
        .map_err(|_| AppError::Storage("settings lock poisoned".into()))? = settings;
    Ok(get_settings(state))
}

/// Native decorations off → the frontend draws its own bar. On macOS keep the
/// native traffic lights and let content flow under a transparent title bar.
pub fn apply_title_bar(window: &tauri::WebviewWindow, custom: bool) -> tauri::Result<()> {
    if cfg!(target_os = "macos") {
        window.set_title_bar_style(if custom {
            tauri::TitleBarStyle::Overlay
        } else {
            tauri::TitleBarStyle::Visible
        })
    } else {
        window.set_decorations(!custom)
    }
}

#[tauri::command]
pub fn set_title_bar(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
    style: String,
) -> AppResult<SettingsView> {
    if style != "custom" && style != "system" {
        return Err(AppError::InvalidRequest(format!(
            "Unknown title bar style: {style}"
        )));
    }
    let mut settings = state.settings();
    settings.title_bar = style;
    apply_title_bar(&window, settings.custom_title_bar())
        .map_err(|e| AppError::Other(e.to_string()))?;
    save_settings(state, settings)
}

#[tauri::command]
pub fn reveal_in_folder(app: AppHandle, path: String) -> AppResult<()> {
    app.opener()
        .reveal_item_in_dir(&path)
        .map_err(|e| AppError::Other(e.to_string()))
}

#[tauri::command]
pub fn open_path(app: AppHandle, path: String) -> AppResult<()> {
    app.opener()
        .open_path(&path, None::<&str>)
        .map_err(|e| AppError::Other(e.to_string()))
}

#[tauri::command]
pub fn open_output_dir(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    let dir = state.settings().resolved_output_dir();
    std::fs::create_dir_all(&dir)?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| AppError::Other(e.to_string()))
}
