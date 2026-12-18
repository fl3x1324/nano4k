pub mod error;
pub mod gemini;
pub mod history;
pub mod imageio;
pub mod secrets;
pub mod service;
pub mod settings;

mod commands;

use std::sync::Mutex;

use tauri::Manager;

use commands::AppState;
use gemini::ClientConfig;

fn build_main_window(app: &tauri::AppHandle, custom_title_bar: bool) -> tauri::Result<()> {
    let builder = tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::default())
        .title("nano4k")
        .inner_size(1440.0, 900.0)
        .min_inner_size(1000.0, 640.0);
    // macOS keeps native traffic lights over our bar; elsewhere we draw it all.
    #[cfg(target_os = "macos")]
    let builder = if custom_title_bar {
        builder
            .title_bar_style(tauri::TitleBarStyle::Overlay)
            .hidden_title(true)
    } else {
        builder
    };
    #[cfg(not(target_os = "macos"))]
    let builder = builder.decorations(!custom_title_bar);
    builder.build()?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let config_dir = app.path().app_config_dir()?;
            let settings_path = config_dir.join("settings.json");
            let thumb_dir = app.path().app_cache_dir()?.join("thumbs");
            let history = history::HistoryRepo::open(&data_dir.join("history.sqlite"))?;

            let mut client_config = ClientConfig::default();
            // Point at a mock server for manual testing without spending money.
            if let Ok(base) = std::env::var("NANO4K_API_BASE") {
                client_config.base_url = base;
            }

            let settings = settings::Settings::load(&settings_path);
            // Built here rather than in tauri.conf.json: some compositors (KDE
            // Wayland) only honour "no decorations" when the window is created.
            build_main_window(app.handle(), settings.custom_title_bar())?;

            app.manage(AppState {
                secrets: Box::new(secrets::KeyringStore::new("nano4k", "gemini-api-key")),
                history: Mutex::new(history),
                settings: Mutex::new(settings),
                settings_path,
                thumb_dir,
                client_config,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_key_status,
            commands::set_api_key,
            commands::clear_api_key,
            commands::list_models,
            commands::generate,
            commands::list_history,
            commands::delete_history,
            commands::total_cost,
            commands::get_settings,
            commands::save_settings,
            commands::reveal_in_folder,
            commands::open_path,
            commands::open_output_dir,
            commands::export_image,
            commands::copy_image,
            commands::set_title_bar,
        ])
        .run(tauri::generate_context!())
        .expect("error while running nano4k");
}
